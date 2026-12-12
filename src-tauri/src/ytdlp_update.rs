//! yt-dlp'nin kendini güncellemesi.
//!
//! YouTube sık değiştiği için uygulamayla gelen yt-dlp birkaç hafta içinde eskiyip arama, indirme ve
//! çalmayı bozabilir. Bu modül yt-dlp'nin GitHub yayınlarındaki en yeni `yt-dlp.exe` dosyasını
//! indirir, aynı yayının `SHA2-256SUMS` listesindeki karmayla doğrular, `--version` çıktısını yayın
//! adıyla karşılaştırır ve ancak bundan sonra kullanır. İndirilen dosya kullanıcı verisindeki
//! `tools/yt-dlp/<sürüm>/` klasöründe durur. Uygulamayla gelen dosyaya hiç dokunulmaz; indirme
//! bozulursa, kapatılırsa ya da uygulama daha yeni bir yt-dlp ile güncellenirse o kullanılır.
use crate::events;
use crate::util::{atomic_write, now_ms, J};
use futures_util::future::BoxFuture;
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

pub const DEFAULT_RELEASES: &str = "https://github.com/yt-dlp/yt-dlp/releases";
pub const ASSET: &str = "yt-dlp.exe";
pub const SUMS: &str = "SHA2-256SUMS";
pub const SETTING_KEY: &str = "ytDlpAutoUpdate";
/// Otomatik denetim en fazla günde bir kez yapılır.
pub const CHECK_INTERVAL_MS: i64 = 24 * 60 * 60 * 1000;
/// yt-dlp.exe yaklaşık 20-25 MB'tır; bundan çok daha büyük bir yanıt indirilmez.
pub const MAX_ASSET_BYTES: u64 = 96 * 1024 * 1024;
const MAX_SUMS_BYTES: usize = 256 * 1024;
const STARTUP_DELAY: Duration = Duration::from_secs(90);
const LOOP_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);

/// İndirilen dosyanın `--version` çıktısını okuyan işlev; sınamalarda yerine sahtesi verilir.
pub type Probe = fn(PathBuf) -> BoxFuture<'static, anyhow::Result<String>>;

/// Başarısız denetimin nedeni. `code` arayüzde dört dile çevrilir, `detail` günlüğe ve tanılamaya gider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub code: &'static str,
    pub detail: String,
}

impl Failure {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self { code, detail: detail.into() }
    }
}

impl std::fmt::Display for Failure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl From<std::io::Error> for Failure {
    fn from(e: std::io::Error) -> Self {
        Self::new("disk", e.to_string())
    }
}

fn network(e: reqwest::Error) -> Failure {
    Failure::new("network", e.to_string())
}

fn http(status: reqwest::StatusCode, url: &str) -> Failure {
    Failure::new("http", format!("HTTP {} ({url})", status.as_u16()))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    UpToDate { latest: String },
    Updated { version: String, path: PathBuf, sha256: String },
}

// ---- Saf yardımcılar ------------------------------------------------------------------

fn version_parts(v: &str) -> Vec<u64> {
    v.trim().split('.').map(|p| p.parse::<u64>().unwrap_or(0)).collect()
}

/// yt-dlp sürümleri tarihtir (2026.10.26; gece derlemelerinde 2026.10.26.233015) ve sayısal karşılaştırılır.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let (a, b) = (version_parts(a), version_parts(b));
    for i in 0..a.len().max(b.len()) {
        match a.get(i).copied().unwrap_or(0).cmp(&b.get(i).copied().unwrap_or(0)) {
            Ordering::Equal => continue,
            other => return other,
        }
    }
    Ordering::Equal
}

/// Yalnızca rakam ve noktadan oluşan 3-4 parçalı sürüm adı. Klasör adı olarak kullanıldığı için
/// `..`, bölü işareti ya da başka bir karakter içeren hiçbir değer kabul edilmez.
pub fn is_version_tag(tag: &str) -> bool {
    let parts: Vec<&str> = tag.split('.').collect();
    (3..=4).contains(&parts.len()) && parts[0].len() == 4 && parts.iter().all(|p| !p.is_empty() && p.len() <= 6 && p.bytes().all(|b| b.is_ascii_digit()))
}

/// `/releases/latest` yönlendirmesinin hedefinden (…/releases/tag/2026.10.26) sürüm adını çıkarır.
pub fn tag_from_location(location: &str) -> Option<String> {
    let rest = location.rsplit_once("/tag/")?.1;
    let tag = rest.split(['?', '#', '/']).next().unwrap_or("");
    is_version_tag(tag).then(|| tag.to_string())
}

pub fn is_sha256_hex(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

/// `SHA2-256SUMS` listesinde (`<karma>  <dosya>` ya da `<karma> *<dosya>`) istenen dosyanın karması.
pub fn sha256_for(sums: &str, asset: &str) -> Option<String> {
    sums.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        let hash = parts.next()?;
        let name = parts.next()?.trim_start_matches('*');
        (name == asset && parts.next().is_none() && is_sha256_hex(hash)).then(|| hash.to_ascii_lowercase())
    })
}

pub fn is_due(last_check: Option<i64>, now: i64) -> bool {
    match last_check {
        None => true,
        // Saat geri alındıysa kayıt gelecekte kalır; o durumda da denetlenir.
        Some(last) => last > now || now - last >= CHECK_INTERVAL_MS,
    }
}

/// İndirilen sürüm yalnızca uygulamayla gelenden yeniyse kullanılır. Uygulamayla gelen çalışmıyorsa
/// (sürümü okunamadıysa) doğrulanmış indirme tercih edilir.
pub fn prefer_downloaded(downloaded: &str, bundled: Option<&str>) -> bool {
    bundled.is_none_or(|b| compare_versions(downloaded, b) == Ordering::Greater)
}

/// Sınama sunucusu için adres değiştirilebilir; şifresiz bağlantıya yalnızca bu bilgisayarın kendisinde izin verilir.
pub fn is_allowed_base(value: &str) -> bool {
    let Ok(url) = url::Url::parse(value) else { return false };
    match url.scheme() {
        "https" => url.host_str().is_some(),
        "http" => matches!(url.host_str(), Some("127.0.0.1" | "localhost")),
        _ => false,
    }
}

// ---- Diskteki kayıt -------------------------------------------------------------------

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Meta {
    pub version: Option<String>,
    pub sha256: Option<String>,
    pub installed_at: Option<i64>,
    pub last_check: Option<i64>,
}

fn meta_path(dir: &Path) -> PathBuf {
    dir.join("state.json")
}

pub fn read_meta(dir: &Path) -> Meta {
    std::fs::read(meta_path(dir)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

pub fn write_meta(dir: &Path, meta: &Meta) -> std::io::Result<()> {
    let bytes = serde_json::to_vec_pretty(meta).map_err(std::io::Error::other)?;
    atomic_write(&meta_path(dir), &bytes)
}

pub fn exe_path(dir: &Path, version: &str) -> PathBuf {
    dir.join(version).join(ASSET)
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Kayıtlı indirmeyi diskteki dosyanın karmasıyla yeniden doğrular. Yol kayıttaki bir metinden değil
/// sürüm adından türetilir; böylece değiştirilmiş bir kayıt başka bir dosyayı çalıştıramaz.
pub fn installed(dir: &Path) -> Option<(String, PathBuf)> {
    let meta = read_meta(dir);
    let version = meta.version.filter(|v| is_version_tag(v))?;
    let expected = meta.sha256.filter(|h| is_sha256_hex(h))?;
    let path = exe_path(dir, &version);
    let actual = sha256_file(&path).ok()?;
    actual.eq_ignore_ascii_case(&expected).then_some((version, path))
}

/// Tutulacak sürüm dışındaki sürüm klasörlerini siler; adı sürüm biçiminde olmayan hiçbir şeye dokunmaz.
pub fn cleanup_old(dir: &Path, keep: Option<&str>) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut removed = 0;
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let is_dir = entry.file_type().map(|k| k.is_dir()).unwrap_or(false);
        if !is_dir || !is_version_tag(&name) || keep == Some(name.as_str()) {
            continue;
        }
        match std::fs::remove_dir_all(entry.path()) {
            Ok(()) => removed += 1,
            // Çalışmakta olan bir yt-dlp dosyayı kilitliyorsa bir sonraki açılışta yeniden denenir.
            Err(e) => log::warn!("[yt-dlp] eski sürüm silinemedi ({name}): {e}"),
        }
    }
    removed
}

/// Açılışta kayıtlı indirmeyi doğrular. Bozulmuş ya da değiştirilmiş olanı siler ve hemen yeniden
/// denetlenmesini sağlar; uygulamayla gelenden eski olanı da siler. Kullanılacak indirmeyi ve son
/// denetim zamanını döndürür.
pub fn prepare(dir: &Path, bundled: Option<&str>) -> (Option<(String, PathBuf)>, Option<i64>) {
    let mut meta = read_meta(dir);
    let found = installed(dir);
    let keep = found.clone().filter(|(version, _)| prefer_downloaded(version, bundled));
    if keep.is_none() && meta.version.is_some() {
        if found.is_none() {
            log::warn!("[yt-dlp] indirilen sürüm doğrulanamadı; siliniyor ve yeniden indirilecek");
            meta.last_check = None;
        } else {
            log::info!("[yt-dlp] uygulamayla gelen sürüm daha yeni; indirilen sürüm kaldırılıyor");
        }
        meta.version = None;
        meta.sha256 = None;
        meta.installed_at = None;
        if let Err(e) = write_meta(dir, &meta) {
            log::warn!("[yt-dlp] kayıt yazılamadı: {e}");
        }
    }
    cleanup_old(dir, keep.as_ref().map(|(version, _)| version.as_str()));
    (keep, meta.last_check)
}

// ---- Ağ -------------------------------------------------------------------------------

/// `/latest` yönlendirmesini izlemeden okumak için; ortak istemci yönlendirmeleri izler.
static NO_REDIRECT: LazyLock<reqwest::Client> = LazyLock::new(|| {
    reqwest::Client::builder()
        .user_agent("NeptuneMusic/27")
        .connect_timeout(Duration::from_secs(15))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .expect("HTTP istemcisi oluşturulamadı")
});

/// En yeni sürüm, GitHub API'sinin saatlik sınırına takılmamak için `/latest` sayfasının yönlendirdiği adresten okunur.
pub async fn latest_tag(base: &str) -> Result<String, Failure> {
    let url = format!("{base}/latest");
    let resp = NO_REDIRECT.get(&url).timeout(Duration::from_secs(30)).send().await.map_err(network)?;
    if !resp.status().is_redirection() {
        return Err(http(resp.status(), &url));
    }
    let location = resp.headers().get(reqwest::header::LOCATION).and_then(|v| v.to_str().ok()).unwrap_or_default();
    tag_from_location(location).ok_or_else(|| Failure::new("tag", format!("yönlendirme hedefi okunamadı: {location:?}")))
}

async fn fetch_sums(url: &str) -> Result<String, Failure> {
    let resp = crate::net::client().get(url).timeout(Duration::from_secs(30)).send().await.map_err(network)?;
    if !resp.status().is_success() {
        return Err(http(resp.status(), url));
    }
    let mut body = Vec::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(network)?;
        if body.len() + chunk.len() > MAX_SUMS_BYTES {
            return Err(Failure::new("sums", format!("{SUMS} beklenenden büyük")));
        }
        body.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

async fn stream_to(resp: reqwest::Response, out: &mut tokio::fs::File, hasher: &mut Sha256) -> Result<(), Failure> {
    use tokio::io::AsyncWriteExt;
    let mut total = 0u64;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(network)?;
        total += chunk.len() as u64;
        if total > MAX_ASSET_BYTES {
            return Err(Failure::new("size", format!("dosya {MAX_ASSET_BYTES} bayttan büyük")));
        }
        hasher.update(&chunk);
        out.write_all(&chunk).await?;
    }
    Ok(())
}

/// Dosyayı karmasını hesaplayarak `part` yoluna indirir; karma tutmazsa hata döner.
async fn download_verified(url: &str, part: &Path, expected: &str) -> Result<(), Failure> {
    use tokio::io::AsyncWriteExt;
    let resp = crate::net::client().get(url).timeout(Duration::from_secs(600)).send().await.map_err(network)?;
    if !resp.status().is_success() {
        return Err(http(resp.status(), url));
    }
    if resp.content_length().is_some_and(|n| n > MAX_ASSET_BYTES) {
        return Err(Failure::new("size", format!("dosya {MAX_ASSET_BYTES} bayttan büyük")));
    }
    let mut out = tokio::fs::File::create(part).await?;
    let mut hasher = Sha256::new();
    let streamed = stream_to(resp, &mut out, &mut hasher).await;
    // Arka planda süren yazmalar bitmeden dosya kapatılmaz; hata olsa da silinebilmesi için beklenir.
    let flushed = out.flush().await;
    let synced = out.sync_all().await;
    drop(out);
    streamed?;
    flushed?;
    synced?;
    let actual = hex::encode(hasher.finalize());
    if !actual.eq_ignore_ascii_case(expected) {
        return Err(Failure::new("hash", format!("beklenen {expected}, inen {actual}")));
    }
    Ok(())
}

async fn install(base: &str, tag: &str, version_dir: &Path, expected: &str, probe: Probe) -> Result<PathBuf, Failure> {
    if version_dir.exists() {
        // Yarım kalmış eski bir denemeden kalan klasör.
        std::fs::remove_dir_all(version_dir)?;
    }
    std::fs::create_dir_all(version_dir)?;
    let part = version_dir.join(format!("{ASSET}.part"));
    download_verified(&format!("{base}/download/{tag}/{ASSET}"), &part, expected).await?;
    let target = version_dir.join(ASSET);
    std::fs::rename(&part, &target)?;
    let reported = probe(target.clone()).await.map_err(|e| Failure::new("probe", e.to_string()))?;
    let reported = reported.trim();
    if !is_version_tag(reported) || compare_versions(reported, tag) != Ordering::Equal {
        return Err(Failure::new("probe", format!("dosya {reported:?} sürümünü bildirdi, beklenen {tag}")));
    }
    Ok(target)
}

/// Asıl güncelleme akışı. `current` kullanılan sürümdür; en yeni yayın ondan yeni değilse hiçbir şey
/// indirilmez. Her başarısızlıkta yarım kalan sürüm klasörü silinir, kullanılan dosyaya dokunulmaz.
pub async fn update_from(base: &str, dir: &Path, current: Option<&str>, probe: Probe, on_download: fn(&str)) -> Result<Outcome, Failure> {
    let base = base.trim_end_matches('/');
    let tag = latest_tag(base).await?;
    if current.is_some_and(|c| compare_versions(&tag, c) != Ordering::Greater) {
        let mut meta = read_meta(dir);
        meta.last_check = Some(now_ms());
        write_meta(dir, &meta)?;
        return Ok(Outcome::UpToDate { latest: tag });
    }
    let sums = fetch_sums(&format!("{base}/download/{tag}/{SUMS}")).await?;
    let expected = sha256_for(&sums, ASSET).ok_or_else(|| Failure::new("sums", format!("{SUMS} içinde {ASSET} karması yok")))?;
    on_download(&tag);
    let version_dir = dir.join(&tag);
    let path = match install(base, &tag, &version_dir, &expected, probe).await {
        Ok(path) => path,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&version_dir);
            return Err(e);
        }
    };
    let now = now_ms();
    let mut meta = read_meta(dir);
    meta.version = Some(tag.clone());
    meta.sha256 = Some(expected.clone());
    meta.installed_at = Some(now);
    meta.last_check = Some(now);
    if let Err(e) = write_meta(dir, &meta) {
        let _ = std::fs::remove_dir_all(&version_dir);
        return Err(e.into());
    }
    Ok(Outcome::Updated { version: tag, path, sha256: expected })
}

// ---- Uygulama durumu ------------------------------------------------------------------

#[derive(Default)]
struct State {
    started: bool,
    busy: bool,
    status: &'static str,
    bundled: Option<String>,
    active: Option<(String, PathBuf)>,
    latest: Option<String>,
    target: Option<String>,
    last_check: Option<i64>,
    error: Option<Failure>,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State { status: "idle", ..State::default() }));

pub fn root_dir() -> PathBuf {
    crate::paths::user_data().join("tools").join("yt-dlp")
}

fn releases_base() -> String {
    match std::env::var("NEPTUNE_YTDLP_RELEASES") {
        Ok(value) if is_allowed_base(&value) => value,
        _ => DEFAULT_RELEASES.to_string(),
    }
}

pub fn enabled() -> bool {
    crate::settings::raw_get(SETTING_KEY) != json!(false)
}

/// Kullanılacak indirilmiş yt-dlp; ayar kapalıysa ya da dosya yoksa `None` (uygulamayla gelen kullanılır).
pub fn active_path() -> Option<PathBuf> {
    let path = STATE.lock().active.as_ref().map(|(_, path)| path.clone())?;
    (enabled() && path.is_file()).then_some(path)
}

pub fn status_payload() -> J {
    let enabled = enabled();
    let s = STATE.lock();
    let downloaded = s.active.as_ref().map(|(version, _)| version.clone());
    let using_downloaded = enabled && downloaded.is_some();
    let in_use = if using_downloaded { downloaded.clone() } else { s.bundled.clone() };
    json!({
        "enabled": enabled,
        "status": s.status,
        "busy": s.busy,
        "activeVersion": in_use,
        "usingDownloaded": using_downloaded,
        "downloadedVersion": downloaded,
        "bundledVersion": s.bundled,
        "latestVersion": s.latest,
        "targetVersion": s.target,
        "lastCheck": s.last_check,
        "lastError": s.error.as_ref().map(|f| f.code),
        "lastErrorDetail": s.error.as_ref().map(|f| f.detail.clone()),
    })
}

fn notify() -> J {
    let payload = status_payload();
    events::main("ytdlp:status", payload.clone());
    payload
}

fn on_download(tag: &str) {
    {
        let mut s = STATE.lock();
        s.status = "downloading";
        s.target = Some(tag.to_string());
    }
    notify();
}

fn probe_version(path: PathBuf) -> BoxFuture<'static, anyhow::Result<String>> {
    Box::pin(async move {
        let mut cmd = tokio::process::Command::new(&path);
        cmd.arg("--version").kill_on_drop(true);
        crate::util::hide_console(&mut cmd);
        let out = tokio::time::timeout(Duration::from_secs(60), cmd.output()).await.map_err(|_| anyhow::anyhow!("--version 60 saniyede yanıt vermedi"))??;
        if !out.status.success() {
            anyhow::bail!("--version çıkış kodu {:?}", out.status.code());
        }
        Ok(String::from_utf8_lossy(&out.stdout).lines().next().unwrap_or("").trim().to_string())
    })
}

/// Açılışta bir kez çağrılır: kayıtlı indirmeyi doğrular ve gerekiyorsa kullanmaya başlar, ardından
/// arka planda günde en fazla bir kez yeni sürüm denetler. Kullanılan indirilmiş sürümü döndürür.
pub async fn start(bundled: Option<String>) -> Option<String> {
    {
        let mut s = STATE.lock();
        if s.started {
            return None;
        }
        s.started = true;
        s.busy = true;
        s.bundled = bundled.clone();
    }
    let dir = root_dir();
    let (active, last_check) = {
        let dir = dir.clone();
        tokio::task::spawn_blocking(move || prepare(&dir, bundled.as_deref())).await.unwrap_or_default()
    };
    if let Some((version, _)) = &active {
        log::info!("[yt-dlp] indirilmiş {version} sürümü kullanılıyor");
    }
    {
        let mut s = STATE.lock();
        s.active = active;
        s.last_check = last_check;
        s.busy = false;
    }
    notify();
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(STARTUP_DELAY).await;
        loop {
            let last = STATE.lock().last_check;
            if enabled() && is_due(last, now_ms()) {
                check().await;
            }
            tokio::time::sleep(LOOP_INTERVAL).await;
        }
    });
    let in_use = STATE.lock().active.as_ref().map(|(version, _)| version.clone());
    in_use.filter(|_| enabled())
}

/// Yeni sürümü hemen denetler (Ayarlar'daki düğme ve günlük denetim). Ayar kapalıysa ya da başka bir
/// denetim sürüyorsa yalnızca durumu döndürür.
pub async fn check() -> J {
    if !enabled() {
        return status_payload();
    }
    let current = {
        let mut s = STATE.lock();
        if s.busy {
            drop(s);
            return status_payload();
        }
        s.busy = true;
        s.status = "checking";
        s.error = None;
        s.target = None;
        s.active.as_ref().map(|(version, _)| version.clone()).or_else(|| s.bundled.clone())
    };
    notify();
    let dir = root_dir();
    let result = update_from(&releases_base(), &dir, current.as_deref(), probe_version, on_download).await;
    let now = now_ms();
    {
        let mut s = STATE.lock();
        s.busy = false;
        s.target = None;
        match &result {
            Ok(Outcome::UpToDate { latest }) => {
                s.status = "up-to-date";
                s.latest = Some(latest.clone());
                s.last_check = Some(now);
            }
            Ok(Outcome::Updated { version, path, .. }) => {
                s.status = "updated";
                s.latest = Some(version.clone());
                s.active = Some((version.clone(), path.clone()));
                s.last_check = Some(now);
            }
            Err(failure) => {
                s.status = "error";
                s.error = Some(failure.clone());
            }
        }
    }
    match result {
        Ok(Outcome::Updated { version, .. }) => {
            log::info!("[yt-dlp] {version} sürümüne güncellendi");
            let _ = tokio::task::spawn_blocking(move || cleanup_old(&dir, Some(&version))).await;
        }
        Ok(Outcome::UpToDate { latest }) => log::info!("[yt-dlp] güncel (en yeni yayın {latest})"),
        Err(failure) => log::warn!("[yt-dlp] güncelleme denetimi başarısız: {failure}"),
    }
    notify()
}

/// YouTube araması yt-dlp ile de başarısız olduğunda çağrılır: YouTube değişmiş olabilir, bu yüzden
/// yeni yt-dlp sürümü günlük denetimi beklemeden aranır. Sık hatada GitHub'ı yormamak için saatte bir.
const FAILURE_CHECK_GAP_MS: i64 = 60 * 60 * 1000;
static LAST_FAILURE_CHECK: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

pub fn failure_check_due(last: i64, now: i64) -> bool {
    last == 0 || now - last >= FAILURE_CHECK_GAP_MS || now < last
}

pub fn check_after_failure() {
    if !enabled() {
        return;
    }
    let now = now_ms();
    let last = LAST_FAILURE_CHECK.load(std::sync::atomic::Ordering::Relaxed);
    if !failure_check_due(last, now) || LAST_FAILURE_CHECK.compare_exchange(last, now, std::sync::atomic::Ordering::Relaxed, std::sync::atomic::Ordering::Relaxed).is_err() {
        return;
    }
    log::info!("[yt-dlp] arama başarısız; yeni sürüm denetleniyor");
    tauri::async_runtime::spawn(async {
        check().await;
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("neptune-ytdlp-unit-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sha(bytes: &[u8]) -> String {
        hex::encode(Sha256::digest(bytes))
    }

    fn put_version(dir: &Path, version: &str, body: &[u8]) {
        std::fs::create_dir_all(dir.join(version)).unwrap();
        std::fs::write(exe_path(dir, version), body).unwrap();
    }

    #[test]
    fn hata_sonrasi_denetim_saatte_bir() {
        let hour = 60 * 60 * 1000;
        assert!(failure_check_due(0, 5));
        assert!(!failure_check_due(1_000, 1_000 + hour - 1));
        assert!(failure_check_due(1_000, 1_000 + hour));
        assert!(failure_check_due(10 * hour, hour), "saat geri alınırsa beklenmez");
    }

    #[test]
    fn surumler_sayisal_karsilastirilir() {
        assert_eq!(compare_versions("2026.11.20", "2026.10.26"), Ordering::Greater);
        assert_eq!(compare_versions("2026.10.26.233015", "2026.10.26"), Ordering::Greater);
        assert_eq!(compare_versions("2026.9.5", "2026.09.05"), Ordering::Equal);
        assert_eq!(compare_versions("2025.12.31", "2026.01.01"), Ordering::Less);
    }

    #[test]
    fn surum_adi_klasor_adi_olarak_guvenlidir() {
        for ok in ["2026.10.26", "2026.10.26.233015", "2099.01.01"] {
            assert!(is_version_tag(ok), "{ok}");
        }
        for bad in ["", "..", "2026.10", "v2026.10.26", "2026..26", "2026.10.26/..", "20261.1.1", "2026.10.26.1.2", "2026.10.26 ", "2026.1a.26", "..\\x.1.1"] {
            assert!(!is_version_tag(bad), "{bad}");
        }
    }

    #[test]
    fn yonlendirme_hedefinden_surum_okunur() {
        assert_eq!(tag_from_location("https://github.com/yt-dlp/yt-dlp/releases/tag/2026.11.20").as_deref(), Some("2026.11.20"));
        assert_eq!(tag_from_location("/yt-dlp/yt-dlp/releases/tag/2026.11.20?x=1").as_deref(), Some("2026.11.20"));
        assert_eq!(tag_from_location("https://github.com/yt-dlp/yt-dlp/releases"), None);
        assert_eq!(tag_from_location("https://github.com/yt-dlp/yt-dlp/releases/tag/..%2F..%2Fx"), None);
        assert_eq!(tag_from_location(""), None);
    }

    #[test]
    fn karma_listesinden_dogru_dosya_secilir() {
        let exe = "A".repeat(64);
        let x86 = "b".repeat(64);
        let sums = format!("{x86}  yt-dlp_x86.exe\n{}  yt-dlp\n{exe} *yt-dlp.exe\nbozuk  yt-dlp.exe.zip\n", "c".repeat(64));
        assert_eq!(sha256_for(&sums, "yt-dlp.exe"), Some("a".repeat(64)));
        assert_eq!(sha256_for(&sums, "yt-dlp_x86.exe"), Some(x86));
        assert_eq!(sha256_for(&sums, "yt-dlp.exe.zip"), None, "geçersiz karma kabul edilmez");
        assert_eq!(sha256_for("", "yt-dlp.exe"), None);
        assert_eq!(sha256_for(&format!("{exe}  yt-dlp.exe ek"), "yt-dlp.exe"), None);
    }

    #[test]
    fn gunluk_denetim_zamani() {
        let now = 10 * CHECK_INTERVAL_MS;
        assert!(is_due(None, now));
        assert!(!is_due(Some(now - 1000), now));
        assert!(is_due(Some(now - CHECK_INTERVAL_MS), now));
        assert!(is_due(Some(now + 60_000), now), "gelecekte kalan kayıt denetimi engellemez");
    }

    #[test]
    fn indirilen_yalnizca_daha_yeniyse_kullanilir() {
        assert!(prefer_downloaded("2026.11.20", Some("2026.10.26")));
        assert!(!prefer_downloaded("2026.10.26", Some("2026.10.26")));
        assert!(!prefer_downloaded("2026.09.01", Some("2026.10.26")));
        assert!(prefer_downloaded("2026.09.01", None), "uygulamayla gelen çalışmıyorsa indirilen kullanılır");
    }

    #[test]
    fn sinama_adresi_yalnizca_https_ya_da_bu_bilgisayar() {
        assert!(is_allowed_base("https://github.com/yt-dlp/yt-dlp/releases"));
        assert!(is_allowed_base("http://127.0.0.1:4321/releases"));
        assert!(is_allowed_base("http://localhost:4321/releases"));
        assert!(!is_allowed_base("http://example.com/releases"));
        assert!(!is_allowed_base("http://127.0.0.1:80@example.com/releases"));
        assert!(!is_allowed_base("http://localhost.example.com/releases"));
        assert!(!is_allowed_base("file:///C:/x"));
        assert!(!is_allowed_base("bozuk"));
    }

    #[test]
    fn kayitli_indirme_karmasiyla_dogrulanir() {
        let dir = temp_dir();
        put_version(&dir, "2026.11.20", b"yeni");
        write_meta(&dir, &Meta { version: Some("2026.11.20".into()), sha256: Some(sha(b"yeni")), installed_at: Some(1), last_check: Some(2) }).unwrap();
        assert_eq!(installed(&dir), Some(("2026.11.20".to_string(), exe_path(&dir, "2026.11.20"))));
        // Dosya değiştirilirse kullanılmaz.
        std::fs::write(exe_path(&dir, "2026.11.20"), b"degistirilmis").unwrap();
        assert_eq!(installed(&dir), None);
        // Kayıttaki sürüm adı klasör dışına çıkamaz.
        write_meta(&dir, &Meta { version: Some("..".into()), sha256: Some(sha(b"yeni")), ..Meta::default() }).unwrap();
        assert_eq!(installed(&dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn eski_surum_klasorleri_temizlenir_baska_seye_dokunulmaz() {
        let dir = temp_dir();
        put_version(&dir, "2026.10.26", b"eski");
        put_version(&dir, "2026.11.20", b"yeni");
        std::fs::create_dir_all(dir.join("notlar")).unwrap();
        std::fs::write(dir.join("state.json"), b"{}").unwrap();
        assert_eq!(cleanup_old(&dir, Some("2026.11.20")), 1);
        assert!(!dir.join("2026.10.26").exists());
        assert!(dir.join("2026.11.20").exists());
        assert!(dir.join("notlar").exists());
        assert!(dir.join("state.json").exists());
        assert_eq!(cleanup_old(&dir.join("yok"), None), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn acilista_yeni_indirme_kullanilir() {
        let dir = temp_dir();
        put_version(&dir, "2026.11.20", b"yeni");
        put_version(&dir, "2026.11.01", b"yarim kalmis");
        write_meta(&dir, &Meta { version: Some("2026.11.20".into()), sha256: Some(sha(b"yeni")), installed_at: Some(1), last_check: Some(5) }).unwrap();
        let (active, last) = prepare(&dir, Some("2026.10.26"));
        assert_eq!(active.map(|(v, _)| v).as_deref(), Some("2026.11.20"));
        assert_eq!(last, Some(5));
        assert!(!dir.join("2026.11.01").exists(), "yarım kalan deneme silinir");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn uygulamayla_gelen_daha_yeniyse_indirme_kaldirilir() {
        let dir = temp_dir();
        put_version(&dir, "2026.11.20", b"yeni");
        write_meta(&dir, &Meta { version: Some("2026.11.20".into()), sha256: Some(sha(b"yeni")), installed_at: Some(1), last_check: Some(5) }).unwrap();
        let (active, last) = prepare(&dir, Some("2026.12.01"));
        assert_eq!(active, None);
        assert_eq!(last, Some(5), "son denetim zamanı korunur");
        assert!(!dir.join("2026.11.20").exists());
        assert_eq!(read_meta(&dir).version, None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn bozulmus_indirme_silinir_ve_yeniden_denetlenir() {
        let dir = temp_dir();
        put_version(&dir, "2026.11.20", b"bozuk");
        write_meta(&dir, &Meta { version: Some("2026.11.20".into()), sha256: Some(sha(b"yeni")), installed_at: Some(1), last_check: Some(5) }).unwrap();
        let (active, last) = prepare(&dir, Some("2026.10.26"));
        assert_eq!(active, None);
        assert_eq!(last, None, "hemen yeniden indirilebilsin diye son denetim unutulur");
        assert!(!dir.join("2026.11.20").exists());
        let meta = read_meta(&dir);
        assert_eq!((meta.version, meta.sha256, meta.last_check), (None, None, None));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn klasor_yoksa_hicbir_sey_yapilmaz() {
        let dir = std::env::temp_dir().join(format!("neptune-ytdlp-unit-yok-{}", uuid::Uuid::new_v4().simple()));
        assert_eq!(prepare(&dir, Some("2026.10.26")), (None, None));
        assert!(!dir.exists(), "denetim yapılmadan klasör oluşturulmaz");
    }
}
