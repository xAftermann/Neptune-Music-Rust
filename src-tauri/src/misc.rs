//! Küçük servisler: medya doğrulayıcı, arka plan videoları, güncelleyici, kayıt aracı koruması,
//! ölçümler, tanılama ve klasör izleme.
use crate::events;
use crate::maintenance::dir_size;
use crate::paths;
use crate::util::{atomic_write, now_ms, opt_text, path_string, text, J};
use anyhow::{anyhow, bail, Result};
use futures_util::StreamExt;
use parking_lot::Mutex;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::LazyLock;

// ---- Mini Medya Sandbox ---------------------------------------------------------------
const AUDIO_EXT: [&str; 9] = [".mp3", ".ogg", ".wav", ".flac", ".m4a", ".aac", ".opus", ".wma", ".webm"];
const VIDEO_EXT: [&str; 3] = [".mp4", ".webm", ".mkv"];
const ALLOWED_SCHEMES: [&str; 5] = ["file", "http", "https", "blob", "data"];
const BAD_TARGETS: [&str; 10] = ["powershell.exe", "cmd.exe", "wscript.exe", "cscript.exe", "regsvr32.exe", "mshta.exe", "certutil.exe", "rundll32.exe", "\\system32\\", "/system32/"];
const BAD_EXT: [&str; 15] = [".exe", ".bat", ".cmd", ".ps1", ".vbs", ".js", ".mjs", ".sh", ".scr", ".pif", ".hta", ".dll", ".sys", ".jar", ".com"];
static SANDBOX_TOTAL: AtomicU64 = AtomicU64::new(0);
static SANDBOX_ALLOWED: AtomicU64 = AtomicU64::new(0);
static SANDBOX_BLOCKED: AtomicU64 = AtomicU64::new(0);

fn ext_lower(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    match name.rfind('.') {
        Some(i) if i > 0 => name[i..].to_lowercase(),
        _ => String::new(),
    }
}

pub fn validate_media_url(input: &J) -> J {
    SANDBOX_TOTAL.fetch_add(1, Ordering::Relaxed);
    let result = validate_media_inner(input);
    let counter = if result["valid"] == json!(true) { &SANDBOX_ALLOWED } else { &SANDBOX_BLOCKED };
    counter.fetch_add(1, Ordering::Relaxed);
    result
}

fn blocked(reason: String) -> J {
    json!({"valid": false, "reason": reason})
}

fn validate_local(clean: &str, lower: &str, ext: &str, target_reason: &str, scheme: &str, strict: bool, unknown_reason: String) -> Option<J> {
    if BAD_TARGETS.iter().any(|t| lower.contains(t)) {
        return Some(blocked(target_reason.to_string()));
    }
    if BAD_EXT.contains(&ext) {
        return Some(blocked(format!("Çalıştırılabilir dosya türleri engellendi: {ext}")));
    }
    let (audio, video) = (AUDIO_EXT.contains(&ext), VIDEO_EXT.contains(&ext));
    if audio || video {
        return Some(json!({"valid": true, "sanitizedUrl": clean, "type": if video { "video" } else { "audio" }, "scheme": scheme}));
    }
    strict.then(|| blocked(unknown_reason))
}

fn validate_media_inner(input: &J) -> J {
    let clean = input.as_str().unwrap_or("").trim();
    if clean.is_empty() {
        return blocked("Boş veya geçersiz medya kaynağı".into());
    }
    let lower = clean.to_lowercase();
    if lower.starts_with("javascript:") || lower.starts_with("vbscript:") || lower.starts_with("data:text/") {
        return blocked("Güvenlik ihlali: Zararlı betik protokolü engellendi".into());
    }
    let bytes = clean.as_bytes();
    let is_windows = (bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && (bytes[2] == b'\\' || bytes[2] == b'/')) || clean.starts_with("\\\\");
    if is_windows {
        let ext = ext_lower(clean);
        let reason = format!("Desteklenmeyen medya uzantısı: {}", if ext.is_empty() { "uzantısız" } else { &ext });
        return validate_local(clean, &lower, &ext, "Sistem dosyalarına ve ikili çalıştırılabilir kaynaklara erişim engellendi", "file:", true, reason).unwrap();
    }
    if !clean.contains("://") && !clean.starts_with("data:") && !clean.starts_with("blob:") {
        let ext = ext_lower(clean);
        if let Some(out) = validate_local(clean, &lower, &ext, "Sistem dizinlerine göreceli erişim engellendi", "relative", false, String::new()) {
            return out;
        }
    }
    let Ok(parsed) = url::Url::parse(clean) else { return blocked("Geçersiz URL sözdizimi".into()) };
    let scheme = parsed.scheme();
    if !ALLOWED_SCHEMES.contains(&scheme) {
        return blocked(format!("İzin verilmeyen URL protokolü: {scheme}:"));
    }
    match scheme {
        "file" => {
            let file_path = percent_encoding::percent_decode_str(parsed.path()).decode_utf8_lossy().trim_start_matches('/').to_string();
            let ext = ext_lower(&file_path);
            let reason = format!("file:// için desteklenmeyen medya uzantısı: {}", if ext.is_empty() { "uzantısız" } else { &ext });
            validate_local(clean, &file_path.to_lowercase(), &ext, "Sistem dosyalarına file:// protokolü üzerinden erişim engellendi", "file:", true, reason).unwrap()
        }
        "http" | "https" => {
            if parsed.host_str().unwrap_or("").is_empty() {
                return blocked("Eksik veya geçersiz ana makine adı".into());
            }
            let ext = ext_lower(&parsed.path().to_lowercase());
            if BAD_EXT.contains(&ext.as_str()) {
                return blocked(format!("HTTP üzerinden çalıştırılabilir dosya uzantısı engellendi: {ext}"));
            }
            let kind = if VIDEO_EXT.contains(&ext.as_str()) { "video" } else if AUDIO_EXT.contains(&ext.as_str()) { "audio" } else { "stream" };
            json!({"valid": true, "sanitizedUrl": clean, "type": kind, "scheme": format!("{scheme}:")})
        }
        "blob" => json!({"valid": true, "sanitizedUrl": clean, "type": "stream", "scheme": "blob:"}),
        _ => {
            if lower.starts_with("data:audio/") || lower.starts_with("data:video/") || lower.starts_with("data:image/") {
                json!({"valid": true, "sanitizedUrl": clean, "type": if lower.starts_with("data:video/") { "video" } else { "audio" }, "scheme": "data:"})
            } else {
                blocked("Yalnızca ses, video ve görsel veri URI içeriklerine izin verilir".into())
            }
        }
    }
}

pub fn sandbox_metrics() -> J {
    json!({
        "enabled": true,
        "hardwareAcceleration": {"gpuRasterization": true, "zeroCopy": true, "hardwareOverlays": true, "ignoreGpuBlocklist": true, "backgroundThrottlingDisabled": true},
        "validations": {"total": SANDBOX_TOTAL.load(Ordering::Relaxed), "allowed": SANDBOX_ALLOWED.load(Ordering::Relaxed), "blocked": SANDBOX_BLOCKED.load(Ordering::Relaxed)},
        "supportedAudioExtensions": AUDIO_EXT, "supportedVideoExtensions": VIDEO_EXT, "timestamp": now_ms(),
    })
}

// ---- Arka plan videoları --------------------------------------------------------------
pub mod backgrounds {
    use super::*;
    const R2_BASE: &str = "https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/";
    const MIN_VALID_MP4: u64 = 100 * 1024;
    pub const VIDEOS: [(&str, &str, u64); 15] = [
        ("default", "background.mp4", 4472961), ("video2", "background2.mp4", 13886648), ("video3", "background3.mp4", 20258293), ("video4", "background4.mp4", 3393679), ("video5", "background5.mp4", 12067916), ("video6", "background6.mp4", 14227173), ("video7", "background7.mp4", 6573477),
        ("video8", "background8.mp4", 6029590), ("video9", "background9.mp4", 11104972), ("video10", "background10.mp4", 7410945), ("video11", "background11.mp4", 3409100), ("video12", "background12.mp4", 28271376), ("video13", "background13.mp4", 7045884), ("video14", "background14.mp4", 15631331), ("video15", "background15.mp4", 3316985),
    ];
    static ACTIVE: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);

    fn dir() -> PathBuf {
        let d = paths::user_data().join("backgrounds");
        let _ = std::fs::create_dir_all(&d);
        d
    }

    pub fn filename_for(id_or_name: &str) -> String {
        for (id, file, _) in VIDEOS {
            if id == id_or_name || file == id_or_name || file.trim_end_matches(".mp4") == id_or_name {
                return file.to_string();
            }
        }
        if ["video1", "background1.mp4", "background1"].contains(&id_or_name) {
            return "background.mp4".to_string();
        }
        if id_or_name.is_empty() { "background.mp4".to_string() } else { id_or_name.to_string() }
    }

    pub fn is_valid_mp4(path: &Path) -> bool {
        use std::io::Read;
        let Ok(meta) = std::fs::metadata(path) else { return false };
        if !meta.is_file() || meta.len() < MIN_VALID_MP4 {
            return false;
        }
        let mut buf = [0u8; 64];
        let Ok(mut file) = std::fs::File::open(path) else { return false };
        let Ok(read) = file.read(&mut buf) else { return false };
        read >= 16 && buf[..read].windows(4).position(|w| w == b"ftyp").map(|i| i <= 32).unwrap_or(false)
    }

    fn id_of(file: &str) -> String {
        VIDEOS.iter().find(|v| v.1 == file).map(|v| v.0.to_string()).unwrap_or_else(|| file.to_string())
    }

    fn check_health(file: &str) -> J {
        let path = dir().join(file);
        let _ = std::fs::remove_file(dir().join(format!("{file}.part")));
        if !path.exists() {
            return json!({"filename": file, "id": id_of(file), "exists": false, "valid": false, "corrupted": false, "path": path});
        }
        if !is_valid_mp4(&path) {
            log::warn!("[backgrounds] Bozuk veya yarım video siliniyor: {file}");
            let _ = std::fs::remove_file(&path);
            return json!({"filename": file, "id": id_of(file), "exists": false, "valid": false, "corrupted": true, "path": path});
        }
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        json!({"filename": file, "id": id_of(file), "exists": true, "valid": true, "corrupted": false, "size": size, "path": path})
    }

    async fn download(file: String) -> Result<J> {
        if !ACTIVE.lock().insert(file.clone()) {
            return Ok(json!({"filename": file, "success": false, "error": "zaten indiriliyor"}));
        }
        let result = download_inner(&file).await;
        ACTIVE.lock().remove(&file);
        result
    }

    async fn download_inner(file: &str) -> Result<J> {
        let final_path = dir().join(file);
        let part = dir().join(format!("{file}.part"));
        let _ = std::fs::remove_file(&part);
        let attempt: Result<()> = async {
            let response = crate::net::client().get(format!("{R2_BASE}{file}")).header("user-agent", "NeptuneMusic/27 (Windows Desktop Audio Player)").send().await?;
            if !response.status().is_success() {
                bail!("HTTP {} hatası alındı: {file}", response.status().as_u16());
            }
            let mut stream = response.bytes_stream();
            let mut out = tokio::fs::File::create(&part).await?;
            while let Some(chunk) = tokio::time::timeout(std::time::Duration::from_secs(60), stream.next()).await.map_err(|_| anyhow!("İndirme zaman aşımına uğradı: {file}"))? {
                tokio::io::AsyncWriteExt::write_all(&mut out, &chunk?).await?;
            }
            tokio::io::AsyncWriteExt::flush(&mut out).await?;
            drop(out);
            if !is_valid_mp4(&part) {
                bail!("İndirilen dosya bütünlük doğrulamasını geçemedi: {file}");
            }
            let _ = std::fs::remove_file(&final_path);
            std::fs::rename(&part, &final_path).map_err(|e| anyhow!("Dosya hedef konuma taşınamadı: {e}"))?;
            Ok(())
        }
        .await;
        if let Err(e) = attempt {
            let _ = std::fs::remove_file(&part);
            return Err(e);
        }
        let payload = json!({"id": id_of(file), "filename": file, "path": final_path, "url": crate::covers::file_url(&final_path), "size": std::fs::metadata(&final_path)?.len()});
        events::main("backgrounds:videoReady", payload.clone());
        Ok(payload)
    }

    pub async fn sync_all() -> J {
        let reports: Vec<J> = VIDEOS.iter().map(|v| check_health(v.1)).collect();
        let valid: Vec<J> = reports.iter().filter(|r| r["valid"] == json!(true)).cloned().collect();
        let missing: Vec<String> = reports.iter().filter(|r| r["valid"] != json!(true)).map(|r| text(r, "filename").to_string()).collect();
        if missing.is_empty() {
            return json!({"total": VIDEOS.len(), "validCount": valid.len(), "downloadedCount": 0, "alreadyValid": true, "items": valid});
        }
        let results: Vec<J> = futures_util::future::join_all(missing.into_iter().map(|file| async move {
            match download(file.clone()).await {
                Ok(v) => v,
                Err(e) => {
                    log::warn!("[backgrounds] Video indirilemedi ({file}): {e}");
                    json!({"filename": file, "success": false, "error": e.to_string()})
                }
            }
        }))
        .await;
        let success = results.iter().filter(|r| r.get("path").is_some()).count();
        json!({"total": VIDEOS.len(), "validCount": valid.len() + success, "downloadedCount": success, "alreadyValid": false, "results": results})
    }

    pub fn video_url(id_or_name: &str) -> String {
        let file = filename_for(id_or_name);
        let path = dir().join(&file);
        if is_valid_mp4(&path) {
            crate::covers::file_url(&path)
        } else {
            format!("{R2_BASE}{file}")
        }
    }

    pub fn all_urls() -> J {
        let mut out = serde_json::Map::new();
        for (id, _, _) in VIDEOS {
            out.insert(id.to_string(), json!(video_url(id)));
        }
        J::Object(out)
    }

    pub fn status_report() -> J {
        VIDEOS
            .iter()
            .map(|(id, file, expected)| {
                let h = check_health(file);
                json!({"id": id, "filename": file, "expectedSize": expected, "exists": h["exists"], "valid": h["valid"], "corrupted": h["corrupted"], "size": h.get("size").cloned().unwrap_or(json!(0)), "path": h["path"], "url": video_url(id), "isDownloading": ACTIVE.lock().contains(*file)})
            })
            .collect()
    }
}

// ---- Otomatik güncelleyici ------------------------------------------------------------
pub mod updater {
    use super::*;

    struct State {
        status: &'static str,
        update_info: J,
        downloaded: Option<PathBuf>,
        downloading: bool,
        last_check: J,
        last_error: Option<String>,
    }

    static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State { status: "idle", update_info: J::Null, downloaded: None, downloading: false, last_check: J::Null, last_error: None }));

    pub fn parse_semver(v: &str) -> [i64; 3] {
        let cleaned = v.trim().trim_start_matches(['v', 'V']);
        let mut out = [0; 3];
        for (i, part) in cleaned.split('.').take(3).enumerate() {
            let digits: String = part.chars().take_while(char::is_ascii_digit).collect();
            out[i] = digits.parse().unwrap_or(0);
        }
        out
    }

    pub fn compare_versions(a: &str, b: &str) -> std::cmp::Ordering {
        parse_semver(a).cmp(&parse_semver(b))
    }

    pub fn is_sha256_hex(value: &str) -> bool {
        value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
    }

    pub fn status_payload(extra: J) -> J {
        let s = STATE.lock();
        let mut payload = json!({"status": s.status, "currentVersion": crate::APP_VERSION, "updateInfo": s.update_info, "lastCheckTime": s.last_check, "lastError": s.last_error});
        crate::util::assign(&mut payload, &extra);
        payload
    }

    fn notify(extra: J) -> J {
        let payload = status_payload(extra);
        events::main("updater:status", payload.clone());
        payload
    }

    /// Ayarlardaki `updateChannelUrl` bilerek yok sayılır: yerel API ya da bir eklenti bu ayarı değiştirip
    /// güncellemeyi başka bir sunucuya yönlendirebilirdi.
    fn effective_url() -> &'static str {
        crate::settings::DEFAULT_UPDATE_URL
    }

    /// İmzalanan metin. Alanlar sabit sırada ve satır sonuyla ayrılır, böylece JSON biçimine bağımlı olmaz.
    pub fn signed_message(version: &str, url: &str, sha256: &str, size: u64, release_date: &str) -> String {
        format!("neptune-update-v1\n{version}\n{url}\n{}\n{size}\n{release_date}", sha256.to_ascii_lowercase())
    }

    const MAX_UPDATE_BYTES: u64 = 600 * 1024 * 1024;

    /// Bildirimin imzasını, sunucunun ele geçirilmiş olması durumunda bile kabul edilmeyecek şekilde denetler.
    pub fn verify_manifest_with(public_key_b64: &str, host: &str, m: &J) -> Result<()> {
        use base64::Engine;
        use ed25519_dalek::{Signature, Verifier, VerifyingKey};
        let b64 = base64::engine::general_purpose::STANDARD;
        let key_bytes: [u8; 32] = b64.decode(public_key_b64).ok().and_then(|b| b.try_into().ok()).ok_or_else(|| anyhow!("Güncelleme açık anahtarı geçersiz."))?;
        let key = VerifyingKey::from_bytes(&key_bytes).map_err(|_| anyhow!("Güncelleme açık anahtarı geçersiz."))?;
        let sig_bytes: [u8; 64] = opt_text(m, "signature").and_then(|s| b64.decode(s).ok()).and_then(|b| b.try_into().ok()).ok_or_else(|| anyhow!("Güncelleme bildiriminde geçerli bir imza yok; güvenlik için reddedildi."))?;
        let url = text(m, "url");
        let sha = text(m, "sha256");
        let size = m.get("size").and_then(J::as_u64).unwrap_or(0);
        if !is_sha256_hex(sha) || size == 0 || size > MAX_UPDATE_BYTES {
            bail!("Güncelleme bildirimindeki karma ya da boyut geçersiz.");
        }
        let message = signed_message(text(m, "version"), url, sha, size, text(m, "releaseDate"));
        key.verify(message.as_bytes(), &Signature::from_bytes(&sig_bytes)).map_err(|_| anyhow!("Güncelleme imzası doğrulanamadı; bildirim reddedildi."))?;
        // İmza geçerli olsa bile indirme yalnızca kendi sunucumuzdan ve şifreli bağlantıyla yapılır.
        let parsed = reqwest::Url::parse(url).map_err(|_| anyhow!("Güncelleme bağlantısı geçersiz."))?;
        if parsed.scheme() != "https" || parsed.host_str() != Some(host) || parsed.username() != "" || parsed.port().is_some() {
            bail!("Güncelleme bağlantısı güvenilen sunucuda değil; reddedildi.");
        }
        Ok(())
    }

    fn verify_manifest(m: &J) -> Result<()> {
        verify_manifest_with(crate::settings::UPDATE_PUBLIC_KEY, crate::settings::UPDATE_HOST, m)
    }

    fn update_client() -> Result<reqwest::Client> {
        // Yönlendirme kapalı: imzalı bağlantı başka bir adrese saptırılamaz.
        Ok(reqwest::Client::builder().redirect(reqwest::redirect::Policy::none()).user_agent(format!("NeptuneMusic/{}", crate::APP_VERSION)).build()?)
    }

    fn file_sha256(path: &std::path::Path) -> Result<String> {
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

    pub async fn check(force: bool) -> J {
        {
            let mut s = STATE.lock();
            if s.status == "downloading" && !force {
                drop(s);
                return notify(json!({}));
            }
            s.status = "checking";
            s.last_error = None;
        }
        notify(json!({}));
        let manifest: Result<J> = async {
            let resp = update_client()?.get(effective_url()).timeout(std::time::Duration::from_secs(12)).send().await.map_err(|e| anyhow!("Güncelleme sunucusuna bağlanılamadı: {e}"))?;
            if !resp.status().is_success() {
                bail!("HTTP {}: Güncelleme sunucusuna erişilemedi.", resp.status().as_u16());
            }
            let m = resp.json::<J>().await.map_err(|_| anyhow!("Güncelleme yanıtı geçerli bir JSON değil."))?;
            // Eski sürümde imzasız bildirim kabul edilirdi; artık yalnızca imzası doğrulanan bildirim işlenir.
            if !text(&m, "version").is_empty() && compare_versions(text(&m, "version"), crate::APP_VERSION) == std::cmp::Ordering::Greater {
                verify_manifest(&m)?;
            }
            Ok(m)
        }
        .await;
        match manifest {
            Ok(m) if !text(&m, "version").is_empty() => {
                let version = text(&m, "version");
                let newer = compare_versions(version, crate::APP_VERSION) == std::cmp::Ordering::Greater;
                {
                    let mut s = STATE.lock();
                    s.last_check = json!(now_ms());
                    if newer {
                        s.status = "available";
                        s.update_info = json!({
                            "version": version,
                            "name": opt_text(&m, "name").unwrap_or_else(|| format!("Neptune Music v{version}")),
                            "releaseDate": opt_text(&m, "releaseDate").unwrap_or_else(|| chrono::Local::now().format("%Y-%m-%d").to_string()),
                            "url": m.get("url"), "sha256": opt_text(&m, "sha256"), "size": m.get("size").filter(|v| crate::util::truthy(v)), "notes": opt_text(&m, "notes").unwrap_or_default(),
                        });
                    } else {
                        s.status = "not-available";
                        s.update_info = J::Null;
                    }
                }
                notify(json!({}));
                if newer && crate::settings::get("autoUpdateDownload") == json!(true) && STATE.lock().update_info.get("url").map(crate::util::truthy).unwrap_or(false) {
                    tauri::async_runtime::spawn(async {
                        let _ = download().await;
                    });
                }
                let info = STATE.lock().update_info.clone();
                json!({"hasUpdate": newer, "updateInfo": info, "currentVersion": crate::APP_VERSION})
            }
            other => {
                let message = match other {
                    Ok(_) => "Geçersiz güncelleme bildirimi alındı.".to_string(),
                    Err(e) => e.to_string(),
                };
                {
                    let mut s = STATE.lock();
                    s.status = "error";
                    s.last_error = Some(message.clone());
                }
                notify(json!({"error": message}));
                json!({"hasUpdate": false, "error": message, "currentVersion": crate::APP_VERSION})
            }
        }
    }

    pub async fn download() -> Result<J> {
        let (url, version, sha, expected_size) = {
            let mut s = STATE.lock();
            let url = opt_text(&s.update_info, "url").ok_or_else(|| anyhow!("İndirilecek güncelleme bulunamadı."))?;
            // Karması bilinmeyen ya da şifresiz bağlantıdan gelen kurulum dosyası çalıştırılmaz.
            if !url.starts_with("https://") {
                bail!("Güncelleme bağlantısı HTTPS değil; güvenlik için indirilmedi.");
            }
            if !is_sha256_hex(&text(&s.update_info, "sha256")) {
                bail!("Güncelleme bildiriminde geçerli bir SHA-256 karması yok; güvenlik için indirilmedi.");
            }
            if s.downloading {
                return Ok(s.downloaded.as_ref().map(|p| json!(p)).unwrap_or(J::Null));
            }
            s.downloading = true;
            s.status = "downloading";
            s.last_error = None;
            (url, text(&s.update_info, "version").to_string(), opt_text(&s.update_info, "sha256"), s.update_info.get("size").and_then(J::as_u64).unwrap_or(0))
        };
        notify(json!({}));
        let dir = std::env::temp_dir().join("neptune-update");
        std::fs::create_dir_all(&dir)?;
        let name = crate::util::basename(url.split('?').next().unwrap_or(""));
        let name = if name.is_empty() { format!("NeptuneMusicR{version}.exe") } else { name };
        let target = dir.join(&name);
        let part = dir.join(format!("{name}.part"));
        let result: Result<()> = async {
            let resp = update_client()?.get(&url).send().await?;
            if !resp.status().is_success() {
                bail!("HTTP {}: Kurulum dosyası indirilemedi.", resp.status().as_u16());
            }
            let total = resp.content_length().unwrap_or(0);
            if total > MAX_UPDATE_BYTES || (expected_size > 0 && total > 0 && total != expected_size) {
                bail!("Sunucunun bildirdiği dosya boyutu imzalı bildirimle uyuşmuyor; indirilmedi.");
            }
            let mut out = tokio::fs::File::create(&part).await?;
            let mut stream = resp.bytes_stream();
            let mut hasher = Sha256::new();
            let (mut transferred, mut last_at, mut last_bytes) = (0u64, now_ms(), 0u64);
            while let Some(chunk) = stream.next().await {
                let chunk = chunk?;
                hasher.update(&chunk);
                tokio::io::AsyncWriteExt::write_all(&mut out, &chunk).await?;
                transferred += chunk.len() as u64;
                let now = now_ms();
                if now - last_at > 250 && total > 0 {
                    let speed = (transferred - last_bytes) as f64 / ((now - last_at) as f64 / 1000.0);
                    let percent = (crate::util::js_round(transferred as f64 / total as f64 * 1000.0) / 10.0).min(100.0);
                    events::main("updater:progress", json!({"percent": percent, "transferred": transferred, "total": total, "speed": speed}));
                    last_at = now;
                    last_bytes = transferred;
                }
            }
            tokio::io::AsyncWriteExt::flush(&mut out).await?;
            drop(out);
            events::main("updater:progress", json!({"percent": 100, "transferred": transferred, "total": if total > 0 { total } else { transferred }, "speed": 0}));
            if expected_size > 0 && transferred != expected_size {
                bail!("İndirilen kurulum dosyasının boyutu bildirimle uyuşmuyor; dosya silindi.");
            }
            if let Some(expected) = sha {
                if !hex::encode(hasher.finalize()).eq_ignore_ascii_case(&expected) {
                    bail!("İndirilen kurulum dosyasının SHA-256 karması eşleşmedi; dosya silindi.");
                }
            }
            let _ = std::fs::remove_file(&target);
            std::fs::rename(&part, &target)?;
            Ok(())
        }
        .await;
        match result {
            Ok(()) => {
                {
                    let mut s = STATE.lock();
                    s.downloaded = Some(target.clone());
                    s.status = "downloaded";
                    s.downloading = false;
                }
                notify(json!({"filePath": target}));
                Ok(json!(target))
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                {
                    let mut s = STATE.lock();
                    s.downloading = false;
                    s.status = "error";
                    s.last_error = Some(e.to_string());
                }
                notify(json!({"error": e.to_string()}));
                Err(e)
            }
        }
    }

    pub fn quit_and_install() -> Result<J> {
        let (path, expected) = {
            let s = STATE.lock();
            (s.downloaded.clone().filter(|p| p.exists()), opt_text(&s.update_info, "sha256"))
        };
        let path = path.ok_or_else(|| anyhow!("Kurulacak güncelleme dosyası henüz indirilmedi."))?;
        // Geçici klasörde bekleyen dosya araya girilerek değiştirilmiş olabilir; çalıştırmadan hemen önce yeniden doğrulanır.
        let expected = expected.filter(|e| is_sha256_hex(e)).ok_or_else(|| anyhow!("Güncelleme karması bulunamadı; kurulum yapılmadı."))?;
        if !file_sha256(&path)?.eq_ignore_ascii_case(&expected) {
            let _ = std::fs::remove_file(&path);
            bail!("Kurulum dosyası indirildikten sonra değişmiş; silindi ve kurulmadı.");
        }
        // /R: sessiz kurulum bitince uygulamayı yeniden açar.
        std::process::Command::new(path).args(["/S", "/R"]).spawn()?;
        crate::windows::quit_app();
        Ok(json!(true))
    }

    pub fn start_timer() {
        tauri::async_runtime::spawn(async {
            tokio::time::sleep(std::time::Duration::from_secs(15)).await;
            loop {
                if crate::settings::get("autoUpdateCheck") != json!(false) {
                    check(false).await;
                }
                tokio::time::sleep(std::time::Duration::from_secs(4 * 60 * 60)).await;
            }
        });
    }
}

// ---- Kayıt aracı koruması --------------------------------------------------------------
pub mod capture_guard {
    use super::*;

    const RECORDERS: [(&str, &str); 27] = [
        ("obs64.exe", "OBS Studio"), ("obs32.exe", "OBS Studio"), ("obs.exe", "OBS Studio"), ("streamlabs obs.exe", "Streamlabs Desktop"), ("streamlabs.exe", "Streamlabs Desktop"), ("bdcam.exe", "Bandicam"), ("bdcam64.exe", "Bandicam"),
        ("xsplit.core.exe", "XSplit Broadcaster"), ("xsplit.xbcbp.exe", "XSplit Broadcaster"), ("camrecorder.exe", "Camtasia Recorder"), ("camtasia.exe", "Camtasia"), ("camtasiastudio.exe", "Camtasia Studio"), ("action.exe", "Mirillis Action!"), ("action_svc.exe", "Mirillis Action!"),
        ("fraps.exe", "Fraps"), ("medal.exe", "Medal.tv"), ("medalencoder.exe", "Medal.tv"), ("sharex.exe", "ShareX"), ("outplayed.exe", "Outplayed"), ("prismlivestudio.exe", "PRISM Live Studio"), ("prism live studio.exe", "PRISM Live Studio"), ("vmix64.exe", "vMix"), ("vmix.exe", "vMix"),
        ("dxtory.exe", "Dxtory"), ("flashbackrecorder.exe", "FlashBack Recorder"), ("screenrec.exe", "ScreenRec"), ("icecreamscreenrecorder.exe", "Icecream Screen Recorder"),
    ];

    #[derive(Default)]
    struct Guard {
        hidden: bool,
        active: Vec<String>,
        prompted: HashSet<String>,
        scanning: bool,
    }

    static GUARD: LazyLock<Mutex<Guard>> = LazyLock::new(Default::default);
    static STARTED: AtomicBool = AtomicBool::new(false);

    /// Süreç adlarından (ör. "obs64.exe") kayıt araçlarını çıkarır; her araç bir kez yazılır.
    pub fn detect_from_names<S: AsRef<str>>(names: impl IntoIterator<Item = S>) -> Vec<String> {
        let mut found: Vec<String> = Vec::new();
        for raw in names {
            let name = raw.as_ref().trim().to_lowercase();
            if let Some((_, label)) = RECORDERS.iter().find(|(p, _)| *p == name) {
                if !found.iter().any(|f| f == label) {
                    found.push(label.to_string());
                }
            }
        }
        found
    }

    /// tasklist /FO CSV /NH çıktısından kayıt araçlarını çıkarır.
    pub fn detect_from_tasklist(raw: &str) -> Vec<String> {
        detect_from_names(raw.lines().map(str::trim).filter(|l| !l.is_empty()).map(|line| match line.strip_prefix('"') {
            Some(rest) => rest.split('"').next().unwrap_or(""),
            None => line.split_whitespace().next().unwrap_or(""),
        }))
    }

    /// Çalışan süreçlerin dosya adları. Her taramada ayrı bir tasklist süreci başlatmak (yaklaşık
    /// 50 ms işlemci) uygulamanın kendi boştaki yükünden pahalıydı; anlık görüntü ~1 ms sürer.
    #[cfg(windows)]
    fn running_process_names() -> Vec<String> {
        use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
        use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS};
        let mut names = Vec::new();
        unsafe {
            let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snapshot == INVALID_HANDLE_VALUE || snapshot.is_null() {
                return names;
            }
            let mut entry: PROCESSENTRY32W = std::mem::zeroed();
            entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
            let mut ok = Process32FirstW(snapshot, &mut entry) != 0;
            while ok {
                let len = entry.szExeFile.iter().position(|&c| c == 0).unwrap_or(entry.szExeFile.len());
                names.push(String::from_utf16_lossy(&entry.szExeFile[..len]));
                ok = Process32NextW(snapshot, &mut entry) != 0;
            }
            CloseHandle(snapshot);
        }
        names
    }

    #[cfg(not(windows))]
    fn running_process_names() -> Vec<String> {
        Vec::new()
    }

    #[cfg(test)]
    pub fn running_names_for_test() -> Vec<String> {
        running_process_names()
    }

    fn state_of(g: &Guard) -> J {
        json!({"hidden": g.hidden, "activeRecorders": g.active, "primaryRecorder": g.active.first()})
    }

    pub fn get_state() -> J {
        state_of(&GUARD.lock())
    }

    pub fn is_hidden() -> bool {
        GUARD.lock().hidden
    }

    pub fn set_hidden(hidden: bool, force_notify: bool) -> J {
        let (state, changed) = {
            let mut g = GUARD.lock();
            let changed = g.hidden != hidden;
            g.hidden = hidden;
            let active = g.active.clone();
            g.prompted.extend(active);
            (state_of(&g), changed)
        };
        if changed || force_notify {
            crate::windows::apply_capture_protection(hidden);
            events::main("captureGuard:changed", state.clone());
        }
        state
    }

    pub async fn scan_now() -> J {
        {
            let mut g = GUARD.lock();
            if g.scanning {
                return state_of(&g);
            }
            g.scanning = true;
        }
        let detected = tokio::task::spawn_blocking(|| detect_from_names(running_process_names())).await.unwrap_or_default();
        let (state, notify) = {
            let mut g = GUARD.lock();
            g.scanning = false;
            let set: HashSet<&String> = detected.iter().collect();
            g.prompted.retain(|p| set.contains(p));
            g.active = detected.clone();
            let newly: Vec<String> = detected.iter().filter(|n| !g.prompted.contains(*n)).cloned().collect();
            let mut notify = None;
            if !newly.is_empty() {
                g.prompted.extend(newly.iter().cloned());
                if !g.hidden {
                    notify = Some(json!({"recorders": newly, "primaryRecorder": newly[0], "hidden": g.hidden}));
                }
            }
            (state_of(&g), notify)
        };
        if let Some(payload) = notify {
            events::main("captureGuard:recorderDetected", payload);
        }
        state
    }

    pub fn start() {
        if STARTED.swap(true, Ordering::SeqCst) {
            return;
        }
        tauri::async_runtime::spawn(async {
            tokio::time::sleep(std::time::Duration::from_millis(1800)).await;
            loop {
                scan_now().await;
                tokio::time::sleep(std::time::Duration::from_secs(4)).await;
            }
        });
    }
}

// ---- Ölçümler ve tanılama --------------------------------------------------------------
pub mod metrics {
    use super::*;

    #[derive(Default)]
    struct Data {
        counters: HashMap<String, f64>,
        timings: HashMap<String, (u64, f64, f64)>,
    }
    static DATA: LazyLock<Mutex<Data>> = LazyLock::new(Default::default);

    pub fn increment(name: &str) {
        *DATA.lock().counters.entry(name.to_string()).or_default() += 1.0;
    }

    pub fn observe(name: &str, ms: f64) {
        let mut d = DATA.lock();
        let e = d.timings.entry(name.to_string()).or_default();
        e.0 += 1;
        e.1 += ms.max(0.0);
        e.2 = e.2.max(ms);
    }

    pub fn snapshot() -> J {
        let d = DATA.lock();
        let timings: serde_json::Map<String, J> = d.timings.iter().map(|(k, (c, t, m))| (k.clone(), json!({"count": c, "totalMs": t, "maxMs": m, "averageMs": if *c > 0 { t / *c as f64 } else { 0.0 }}))).collect();
        json!({"counters": d.counters, "timings": timings})
    }
}

pub mod diagnostics {
    use super::*;
    static CACHE: LazyLock<Mutex<Option<(i64, J)>>> = LazyLock::new(|| Mutex::new(None));
    const DEFINITIONS: [(&str, &str); 6] = [("whisperBase", "whisper-models"), ("whisperMedium", "whisper-models-medium"), ("whisperLarge", "whisper-models-large-v3"), ("translate", "translate-models"), ("voiceIntent", "voice-intent-models"), ("rhythm", "rhythm-models")];

    pub fn invalidate() {
        *CACHE.lock() = None;
    }

    pub async fn model_status(force: bool) -> J {
        if !force {
            if let Some((time, value)) = CACHE.lock().as_ref() {
                if now_ms() - time < 60_000 {
                    return value.clone();
                }
            }
        }
        let value = tokio::task::spawn_blocking(|| {
            let mut out = serde_json::Map::new();
            for (key, folder) in DEFINITIONS {
                let location = paths::user_data().join(folder);
                let bytes = dir_size(&location);
                out.insert(key.to_string(), json!({"ready": bytes > 0, "bytes": bytes, "location": location}));
            }
            J::Object(out)
        })
        .await
        .unwrap_or(J::Null);
        *CACHE.lock() = Some((now_ms(), value.clone()));
        value
    }

    pub fn redact(value: &J) -> String {
        static HEX: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(r"(?i)[a-f0-9]{32,}").unwrap());
        let text = serde_json::to_string_pretty(value).unwrap_or_default();
        let home = dirs::home_dir().map(|h| path_string(&h)).unwrap_or_default();
        let text = if home.is_empty() { text } else { text.replace(&home.replace('\\', "\\\\"), "%USERPROFILE%").replace(&home, "%USERPROFILE%") };
        HEX.replace_all(&text, "[REDACTED]").into_owned()
    }
}

// ---- Klasör izleme ---------------------------------------------------------------------
pub mod watched_folder {
    use super::*;
    use notify::{RecursiveMode, Watcher};

    const AUDIO: [&str; 9] = [".mp3", ".ogg", ".flac", ".wav", ".m4a", ".opus", ".aac", ".wma", ".webm"];
    const SETTLE_MS: u64 = 1000;

    struct Folder {
        directory: Option<PathBuf>,
        watcher: Option<notify::RecommendedWatcher>,
        generation: u64,
        seen: HashSet<PathBuf>,
        scanning: bool,
        rescan: bool,
        timer: u64,
    }

    static FOLDER: LazyLock<Mutex<Folder>> = LazyLock::new(|| Mutex::new(Folder { directory: None, watcher: None, generation: 0, seen: HashSet::new(), scanning: false, rescan: false, timer: 0 }));

    pub fn get_directory() -> Option<String> {
        FOLDER.lock().directory.as_ref().map(|d| path_string(d))
    }

    pub fn stop() {
        let mut f = FOLDER.lock();
        f.generation += 1;
        f.watcher = None;
        f.directory = None;
        f.seen.clear();
        f.rescan = false;
    }

    pub fn is_audio_file(path: &Path) -> bool {
        AUDIO.contains(&crate::util::ext_of(&path_string(path)).to_lowercase().as_str())
    }

    fn scan() -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send>> {
        Box::pin(scan_inner())
    }

    async fn scan_inner() {
        let (directory, generation) = {
            let mut f = FOLDER.lock();
            let Some(dir) = f.directory.clone() else { return };
            if f.scanning {
                f.rescan = true;
                return;
            }
            f.scanning = true;
            (dir, f.generation)
        };
        let current = || FOLDER.lock().generation == generation;
        let mut pending = vec![directory];
        'walk: while let Some(folder) = pending.pop() {
            if !current() {
                break;
            }
            let entries = match std::fs::read_dir(&folder) {
                Ok(e) => e,
                Err(e) => {
                    crate::core::report_app_error("Klasör izleme", &e.to_string());
                    break;
                }
            };
            for entry in entries.flatten() {
                let file = entry.path();
                let Ok(kind) = entry.file_type() else { continue };
                if kind.is_dir() {
                    pending.push(file);
                    continue;
                }
                if !kind.is_file() || !is_audio_file(&file) || FOLDER.lock().seen.contains(&file) {
                    continue;
                }
                let Ok(before) = std::fs::metadata(&file) else { continue };
                if before.len() == 0 {
                    continue;
                }
                let age = before.modified().ok().and_then(|m| m.elapsed().ok()).map(|d| d.as_millis() as u64).unwrap_or(SETTLE_MS);
                if age < SETTLE_MS {
                    tokio::time::sleep(std::time::Duration::from_millis(SETTLE_MS - age)).await;
                }
                if !current() {
                    break 'walk;
                }
                let Ok(after) = std::fs::metadata(&file) else { continue };
                if before.len() != after.len() || before.modified().ok() != after.modified().ok() {
                    continue;
                }
                match crate::core::add_local_file(&path_string(&file)).await {
                    Ok(_) => {
                        FOLDER.lock().seen.insert(file);
                        events::main_empty("library:changed");
                    }
                    Err(e) => crate::core::report_app_error("Klasör izleme", &e.to_string()),
                }
            }
        }
        let again = {
            let mut f = FOLDER.lock();
            f.scanning = false;
            let again = f.rescan && f.directory.is_some();
            f.rescan = false;
            again
        };
        if again {
            tauri::async_runtime::spawn(scan());
        }
    }

    fn schedule_scan() {
        let token = {
            let mut f = FOLDER.lock();
            f.timer += 1;
            f.timer
        };
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(std::time::Duration::from_millis(SETTLE_MS)).await;
            if FOLDER.lock().timer == token {
                scan().await;
            }
        });
    }

    pub fn start(folder: &str) -> Result<()> {
        stop();
        if folder.is_empty() {
            return Ok(());
        }
        let path = PathBuf::from(folder);
        if !std::fs::metadata(&path)?.is_dir() {
            bail!("İzlenecek yol bir klasör değil.");
        }
        let mut watcher = notify::recommended_watcher(|event: notify::Result<notify::Event>| match event {
            Ok(_) => schedule_scan(),
            Err(e) => crate::core::report_app_error("Klasör izleme", &e.to_string()),
        })?;
        watcher.watch(&path, RecursiveMode::Recursive)?;
        {
            let mut f = FOLDER.lock();
            f.directory = Some(path);
            f.watcher = Some(watcher);
        }
        tauri::async_runtime::spawn(scan());
        Ok(())
    }

}

/// Eski sürüm kayıtlarını ilk açılışta yedekler.
pub fn backup_stores(version: &str) -> bool {
    let data = paths::user_data();
    let marker = data.join(format!(".migration-{version}.done"));
    if marker.exists() {
        return false;
    }
    let destination = data.join("migration-backups").join(format!("{version}-{}", now_ms()));
    let temp = destination.with_extension("tmp");
    if std::fs::create_dir_all(&temp).is_err() {
        return false;
    }
    for name in ["settings.json", "library.json", "playlists.json", "history.json", "stats.json", "live-lyrics-cache.json", "translation-cache.json", "lyric-edits.json", "lyrics-offsets.json", "smart-rules.json", "watched-folder.json", "recommendation-feedback.json", "offline-archive.json"] {
        let source = data.join(name);
        if source.exists() {
            let _ = std::fs::copy(&source, temp.join(name));
        }
    }
    if std::fs::rename(&temp, &destination).is_err() {
        return false;
    }
    let _ = atomic_write(&marker, path_string(&destination).as_bytes());
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn medya_dogrulama_kurallari() {
        let valid = |s: &str| validate_media_url(&json!(s));
        assert_eq!(valid("javascript:alert(1)")["valid"], false);
        assert_eq!(valid("data:text/html,x")["valid"], false);
        assert_eq!(valid("C:\\Windows\\System32\\cmd.exe")["valid"], false);
        assert_eq!(valid("C:\\Music\\kurulum.exe")["valid"], false);
        assert_eq!(valid("C:\\Music\\belge.txt")["valid"], false);
        assert_eq!(valid("C:\\Music\\a.mp3")["type"], "audio");
        assert_eq!(valid("C:\\Music\\a.mp4")["type"], "video");
        assert_eq!(valid("assets/background.mp4")["scheme"], "relative");
        assert_eq!(valid("file:///C:/Muzik/a.flac")["valid"], true);
        assert_eq!(valid("file:///C:/Windows/System32/x.mp3")["valid"], false);
        assert_eq!(valid("https://x.com/a.mp3")["type"], "audio");
        assert_eq!(valid("https://x.com/videoplayback")["type"], "stream");
        assert_eq!(valid("https://x.com/a.exe")["valid"], false);
        assert_eq!(valid("ftp://x.com/a.mp3")["valid"], false);
        assert_eq!(valid("data:audio/mp3;base64,xx")["valid"], true);
        assert_eq!(valid("")["valid"], false);
    }

    #[test]
    fn kayit_araci_tespiti() {
        let out = "\"obs64.exe\",\"123\",\"Console\",\"1\",\"100 K\"\n\"explorer.exe\",\"5\"\nMedal.exe 12\n\"OBS32.exe\",\"9\"";
        assert_eq!(capture_guard::detect_from_tasklist(out), vec!["OBS Studio".to_string(), "Medal.tv".to_string()]);
        assert!(capture_guard::detect_from_tasklist("").is_empty());
        assert_eq!(capture_guard::detect_from_names(["System", "OBS64.EXE", "sharex.exe", "obs32.exe"]), vec!["OBS Studio".to_string(), "ShareX".to_string()]);
    }

    #[cfg(windows)]
    #[test]
    fn surec_listesi_kendi_surecini_icerir() {
        let own = std::env::current_exe().unwrap().file_name().unwrap().to_string_lossy().to_lowercase();
        let names: Vec<String> = capture_guard::running_names_for_test().into_iter().map(|n| n.to_lowercase()).collect();
        assert!(names.len() > 5, "süreç listesi boş geldi");
        assert!(names.contains(&own), "{own} listede yok");
    }

    #[test]
    fn surum_karsilastirma() {
        use std::cmp::Ordering::*;
        assert_eq!(updater::compare_versions("27.0.0", "26.2.0"), Greater);
        assert_eq!(updater::compare_versions("v26.2", "26.2.0"), Equal);
        assert_eq!(updater::compare_versions("26.1.9", "26.2.0"), Less);
        assert!(updater::is_sha256_hex("2E7E6AA35E90D19E1347AED17A72B6D3FBF275E1EA33204EFBD9AB8FA8A25E5A"));
        assert!(!updater::is_sha256_hex(""));
        assert!(!updater::is_sha256_hex("zz7e6aa35e90d19e1347aed17a72b6d3fbf275e1ea33204efbd9ab8fa8a25e5a"));
        assert!(!updater::is_sha256_hex("2e7e6aa3"));
    }

    #[test]
    fn video_ad_eslemesi() {
        assert_eq!(backgrounds::filename_for("video3"), "background3.mp4");
        assert_eq!(backgrounds::filename_for("video1"), "background.mp4");
        assert_eq!(backgrounds::filename_for("background7"), "background7.mp4");
    }

    #[test]
    fn tanilama_gizli_degerleri_ortbas_eder() {
        let out = diagnostics::redact(&json!({"token": "0123456789abcdef0123456789abcdef", "x": 1}));
        assert!(out.contains("[REDACTED]"));
        assert!(!out.contains("0123456789abcdef0123456789abcdef"));
    }

    fn imzali_bildirim(seed: u8) -> (String, J) {
        use base64::Engine;
        use ed25519_dalek::{Signer, SigningKey};
        let b64 = base64::engine::general_purpose::STANDARD;
        let key = SigningKey::from_bytes(&[seed; 32]);
        let sha = "ab".repeat(32);
        let url = "https://guncelleme.ornek.test/NeptuneMusicR11.exe";
        let message = updater::signed_message("11.0.0", url, &sha, 1234, "2026-12-20");
        let signature = b64.encode(key.sign(message.as_bytes()).to_bytes());
        let public = b64.encode(key.verifying_key().to_bytes());
        (public, json!({"version": "11.0.0", "url": url, "sha256": sha, "size": 1234, "releaseDate": "2026-12-20", "signature": signature}))
    }

    #[test]
    fn guncelleme_bildirimi_gecerli_imzayla_kabul_edilir() {
        let (public, m) = imzali_bildirim(7);
        assert!(updater::verify_manifest_with(&public, "guncelleme.ornek.test", &m).is_ok());
    }

    #[test]
    fn guncelleme_bildirimi_degistirilirse_reddedilir() {
        let (public, m) = imzali_bildirim(7);
        for (alan, deger) in [("url", json!("https://guncelleme.ornek.test/kotu.exe")), ("sha256", json!("cd".repeat(32))), ("size", json!(99)), ("version", json!("99.0.0")), ("releaseDate", json!("2030-01-01"))] {
            let mut bozuk = m.clone();
            bozuk[alan] = deger;
            assert!(updater::verify_manifest_with(&public, "guncelleme.ornek.test", &bozuk).is_err(), "{alan} değişince reddedilmeli");
        }
    }

    #[test]
    fn guncelleme_bildirimi_baska_anahtarla_ya_da_imzasiz_reddedilir() {
        let (_, m) = imzali_bildirim(7);
        let (baska_anahtar, _) = imzali_bildirim(9);
        assert!(updater::verify_manifest_with(&baska_anahtar, "guncelleme.ornek.test", &m).is_err());
        let (public, mut imzasiz) = imzali_bildirim(7);
        imzasiz.as_object_mut().unwrap().remove("signature");
        assert!(updater::verify_manifest_with(&public, "guncelleme.ornek.test", &imzasiz).is_err());
        imzasiz["signature"] = json!("bozuk");
        assert!(updater::verify_manifest_with(&public, "guncelleme.ornek.test", &imzasiz).is_err());
    }

    #[test]
    fn imzali_bile_olsa_baska_sunucudan_indirme_reddedilir() {
        let (public, m) = imzali_bildirim(7);
        assert!(updater::verify_manifest_with(&public, "baska-sunucu.test", &m).is_err());
    }
}
