//! yt-dlp ve ffmpeg süreçleri: metadata, akış adresi, ses/video indirme, 8D ve normalizasyon.
use crate::paths;
use crate::util::{hide_console, opt_text, path_string, text, J};
use anyhow::{anyhow, bail, Result};
use regex::Regex;
use serde_json::json;
use std::path::Path;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, LazyLock};
use tokio::io::{AsyncBufReadExt, AsyncReadExt, BufReader};
use tokio::process::Command;

static PROGRESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[download\]\s+([\d.]+)%").unwrap());
static SPEED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)at\s+([^\s]+/s)").unwrap());
static ETA: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)ETA\s+([\d:]+)").unwrap());
static YOUTUBE_PAGE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(https?://)?(www\.)?(youtube\.com|youtu\.be)/.+").unwrap());
static RETRY_CLIENT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)403|forbidden|requested format is not available").unwrap());

static TLS_ERROR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\[SSL[:\]]|_ssl\.c|SSL routines").unwrap());

/// Bu oturumda TLS hatası tarayıcı taklidiyle aşıldıysa sonraki çağrılar doğrudan onu kullanır.
static IMPERSONATE: AtomicBool = AtomicBool::new(false);

/// DPI aşma araçları, antivirüsün HTTPS taraması ya da servis sağlayıcı, yt-dlp'nin Python TLS
/// bağlantısını bozabiliyor ("[SSL: INVALID_SESSION_ID]"). `--impersonate` indirmeyi tarayıcı
/// parmak izli ayrı bir TLS kütüphanesine geçirir. Sertifika hataları bilerek yinelenmez.
fn tls_retry_flags(flags: &[String], error: &str) -> Option<Vec<String>> {
    if !TLS_ERROR.is_match(error) || error.contains("CERTIFICATE_VERIFY") || flags.iter().any(|f| f == "--impersonate") {
        return None;
    }
    let mut out = flags.to_vec();
    out.extend(["--impersonate".to_string(), "chrome".to_string()]);
    Some(out)
}

/// Sırayla denenecek YouTube istemcileri. İlki boş: seçimi yt-dlp yapar, böylece YouTube bir
/// istemciyi bozduğunda yt-dlp güncellemesi sorunu kendiliğinden giderir. Diğerleri yedektir.
const CLIENTS: [Option<&str>; 3] = [None, Some("youtube:player_client=android_vr,web"), Some("youtube:player_client=android")];

fn client_flags(flags: &[String], client: Option<&str>) -> Vec<String> {
    let mut out = flags.to_vec();
    if let Some(client) = client {
        out.extend(["--extractor-args".to_string(), client.to_string()]);
    }
    out
}

/// İstemciye bağlı bir hata (403, format yok) alınırsa işi sıradaki istemciyle yineler.
/// Hepsi başarısız olursa ilk (asıl) hata döner.
async fn with_client_fallback<T, F, Fut>(handle: Option<&ProcessHandle>, mut run: F) -> Result<T>
where
    F: FnMut(Option<&'static str>) -> Fut,
    Fut: std::future::Future<Output = Result<T>>,
{
    let mut first = None;
    for client in CLIENTS {
        match run(client).await {
            Ok(value) => return Ok(value),
            Err(e) if RETRY_CLIENT.is_match(&e.to_string()) && !handle.is_some_and(ProcessHandle::killed) => {
                log::warn!("[ytdlp] {} istemcisi başarısız: {e}", client.unwrap_or("varsayılan"));
                first.get_or_insert(e);
            }
            Err(e) => return Err(e),
        }
    }
    Err(first.unwrap_or_else(|| anyhow!("YouTube akışı alınamadı.")))
}

/// Çalışan bir yt-dlp sürecini durdurmak için tutamaç. yt-dlp.exe alt süreç açtığı için
/// durdurma tüm süreç ağacına uygulanır.
#[derive(Clone, Default)]
pub struct ProcessHandle(Arc<AtomicU32>, Arc<AtomicBool>);

impl ProcessHandle {
    pub fn set(&self, pid: u32) {
        self.0.store(pid, Ordering::SeqCst);
    }

    pub fn clear(&self) {
        self.0.store(0, Ordering::SeqCst);
    }

    /// Kullanıcı durdurduysa iş başka bir ayarla yeniden başlatılmaz.
    pub fn killed(&self) -> bool {
        self.1.load(Ordering::SeqCst)
    }

    pub fn kill(&self) {
        self.1.store(true, Ordering::SeqCst);
        let pid = self.0.swap(0, Ordering::SeqCst);
        if pid != 0 {
            kill_tree(pid);
        }
    }
}

pub fn kill_tree(pid: u32) {
    let mut cmd = std::process::Command::new("taskkill");
    cmd.args(["/T", "/F", "/PID", &pid.to_string()]).stdout(Stdio::null()).stderr(Stdio::null());
    crate::util::hide_console_std(&mut cmd);
    let _ = cmd.status();
}

pub type Progress = Arc<dyn Fn(f64, J) + Send + Sync>;

fn base_command(url: &str, flags: &[String], force_ipv4: bool) -> Command {
    let mut cmd = Command::new(paths::yt_dlp());
    cmd.arg(url);
    cmd.arg("--ignore-config");
    if force_ipv4 {
        cmd.arg("--force-ipv4");
    }
    cmd.arg("--js-runtimes").arg(format!("node:{}", paths::js_runtime().display()));
    cmd.args(flags);
    if IMPERSONATE.load(Ordering::Relaxed) && !flags.iter().any(|f| f == "--impersonate") {
        cmd.arg("--impersonate").arg("chrome");
    }
    hide_console(&mut cmd);
    cmd
}

pub fn s(values: &[&str]) -> Vec<String> {
    values.iter().map(|v| v.to_string()).collect()
}

/// yt-dlp'yi çalıştırıp stdout JSON'unu döndürür. Bazı sonuçlar kaldırılmış olsa da
/// geçerli JSON yazılmışsa `tolerate_failure` ile o çıktı kullanılır.
pub async fn run_json(url: &str, flags: &[String], timeout_secs: u64, tolerate_failure: bool) -> Result<J> {
    let error = match run_json_once(url, flags, timeout_secs, tolerate_failure).await {
        Ok(value) => return Ok(value),
        Err(e) => e,
    };
    let Some(retry) = tls_retry_flags(flags, &error.to_string()) else { return Err(error) };
    log::warn!("[ytdlp] TLS hatası, tarayıcı taklidiyle yineleniyor: {error}");
    let value = run_json_once(url, &retry, timeout_secs, tolerate_failure).await?;
    IMPERSONATE.store(true, Ordering::Relaxed);
    Ok(value)
}

async fn run_json_once(url: &str, flags: &[String], timeout_secs: u64, tolerate_failure: bool) -> Result<J> {
    let mut cmd = base_command(url, flags, crate::net::youtube_needs_ipv4().await);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| anyhow!("yt-dlp not found: {e}"))?;
    let pid = child.id().unwrap_or(0);
    let mut stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let out_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf).await;
        buf
    });
    let err_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf).await;
        buf
    });
    let status = match tokio::time::timeout(std::time::Duration::from_secs(timeout_secs), child.wait()).await {
        Ok(status) => status?,
        Err(_) => {
            kill_tree(pid);
            bail!("YouTube isteği zaman aşımına uğradı.");
        }
    };
    let out = out_task.await.unwrap_or_default();
    let err = err_task.await.unwrap_or_default();
    if !status.success() && !(tolerate_failure && !out.is_empty()) {
        bail!("{}", String::from_utf8_lossy(&err).trim().to_string());
    }
    serde_json::from_slice(&out).map_err(|e| anyhow!("yt-dlp JSON çıktısı okunamadı: {e}"))
}

/// Süreç satır satır ilerleme yazarken izler; hata çıktısını hata mesajına taşır.
async fn run_with_progress(url: &str, flags: &[String], handle: Option<&ProcessHandle>, progress: Option<&Progress>) -> Result<()> {
    let error = match run_with_progress_once(url, flags, handle, progress).await {
        Ok(()) => return Ok(()),
        Err(e) => e,
    };
    let Some(retry) = tls_retry_flags(flags, &error.to_string()) else { return Err(error) };
    if handle.is_some_and(ProcessHandle::killed) {
        return Err(error);
    }
    log::warn!("[ytdlp] TLS hatası, tarayıcı taklidiyle yineleniyor: {error}");
    run_with_progress_once(url, &retry, handle, progress).await?;
    IMPERSONATE.store(true, Ordering::Relaxed);
    Ok(())
}

async fn run_with_progress_once(url: &str, flags: &[String], handle: Option<&ProcessHandle>, progress: Option<&Progress>) -> Result<()> {
    let mut cmd = base_command(url, flags, crate::net::youtube_needs_ipv4().await);
    cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
    let mut child = cmd.spawn().map_err(|e| anyhow!("yt-dlp not found: {e}"))?;
    if let (Some(handle), Some(pid)) = (handle, child.id()) {
        handle.set(pid);
    }
    let stdout = child.stdout.take().unwrap();
    let mut stderr = child.stderr.take().unwrap();
    let err_task = tokio::spawn(async move {
        let mut buf = Vec::new();
        let _ = stderr.read_to_end(&mut buf).await;
        buf
    });
    let mut lines = BufReader::new(stdout).lines();
    while let Ok(Some(line)) = lines.next_line().await {
        if let (Some(cb), Some(caps)) = (progress, PROGRESS.captures(&line)) {
            let percent: f64 = caps[1].parse().unwrap_or(0.0);
            let speed = SPEED.captures(&line).map(|c| c[1].to_string());
            let eta = ETA.captures(&line).map(|c| c[1].to_string());
            cb(percent, json!({"speedText": speed, "etaText": eta}));
        }
    }
    let status = child.wait().await?;
    if let Some(handle) = handle {
        handle.clear();
    }
    let err = err_task.await.unwrap_or_default();
    if !status.success() {
        let message = String::from_utf8_lossy(&err).trim().to_string();
        bail!("{}", if message.is_empty() { format!("yt-dlp {status} ile sonlandı.") } else { message });
    }
    Ok(())
}

pub async fn run_tracked(url: &str, flags: &[String], handle: Option<&ProcessHandle>, progress: Option<&Progress>) -> Result<()> {
    run_with_progress(url, flags, handle, progress).await
}

pub fn first_entry(info: J) -> J {
    match info.get("entries").and_then(J::as_array) {
        Some(entries) => entries.first().cloned().unwrap_or(J::Null),
        None => info,
    }
}

fn first_text(data: &J, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| opt_text(data, k))
}

fn last_thumbnail(entry: &J) -> J {
    match entry.get("thumbnails").and_then(J::as_array) {
        Some(list) => list.last().and_then(|t| t.get("url")).cloned().unwrap_or(J::Null),
        None => entry.get("thumbnail").filter(|t| crate::util::truthy(t)).cloned().unwrap_or(J::Null),
    }
}

/// Sadece metadata: önce hızlı oEmbed, olmazsa yt-dlp.
pub async fn get_metadata(url: &str) -> Result<J> {
    if YOUTUBE_PAGE.is_match(url) {
        let oembed = format!("https://www.youtube.com/oembed?url={}&format=json", crate::net::encode_component(url));
        if let Ok(resp) = crate::net::client().get(oembed).timeout(std::time::Duration::from_secs(2)).send().await {
            if resp.status().is_success() {
                if let Ok(data) = resp.json::<J>().await {
                    if let Some(title) = opt_text(&data, "title") {
                        let (artist, title) = split_dash(&title, opt_text(&data, "author_name").map(|a| crate::util::clean_channel_artist(&a)).unwrap_or_default());
                        return Ok(json!({"title": title, "artist": artist, "cover": data.get("thumbnail_url").cloned().unwrap_or(J::Null), "sourceUrl": url}));
                    }
                }
            }
        }
    }
    let info = run_json(url, &s(&["--dump-single-json", "--no-playlist", "--no-warnings", "--skip-download"]), 120, false).await?;
    let data = first_entry(info);
    Ok(json!({
        "title": first_text(&data, &["track", "title"]),
        "artist": first_text(&data, &["artist", "uploader", "channel"]).map(|a| crate::util::clean_channel_artist(&a)).unwrap_or_default(),
        "cover": data.get("thumbnail").filter(|t| crate::util::truthy(t)).cloned().unwrap_or(J::Null),
        "sourceUrl": opt_text(&data, "webpage_url").or_else(|| opt_text(&data, "id").map(|id| format!("https://www.youtube.com/watch?v={id}"))),
    }))
}

fn split_dash(title: &str, artist: String) -> (String, String) {
    match title.find(" - ") {
        Some(i) if i > 0 => (title[..i].trim().to_string(), title[i + 3..].trim().to_string()),
        _ => (artist, title.to_string()),
    }
}

pub async fn get_stream_source(url: &str) -> Result<J> {
    let mut flags = s(&["--dump-single-json", "--no-playlist", "--no-warnings", "--skip-download"]);
    flags.extend(s(&["--format", "bestaudio[ext=m4a][acodec^=mp4a]/bestaudio[ext=m4a]/bestaudio[acodec^=opus]/bestaudio[ext=webm]/bestaudio"]));
    // m3u8 akışı oynatıcıda çalmaz; doğrudan https ses dosyası tercih edilir.
    flags.extend(s(&["--format-sort", "proto:https"]));
    let info = with_client_fallback(None, |client| {
        let flags = client_flags(&flags, client);
        async move { run_json(url, &flags, 120, false).await }
    })
    .await?;
    let data = first_entry(info);
    let stream_url = opt_text(&data, "url").ok_or_else(|| anyhow!("Şarkı için oynatılabilir akış bulunamadı."))?;
    let acodec = text(&data, "acodec");
    let vcodec = text(&data, "vcodec");
    if acodec.is_empty() || acodec == "none" || (!vcodec.is_empty() && vcodec != "none") {
        bail!("YouTube ses yerine oynatılamayan bir format seçti (audio: {}, video: {}).", if acodec.is_empty() { "yok" } else { acodec }, if vcodec.is_empty() { "yok" } else { vcodec });
    }
    let ext = text(&data, "ext");
    Ok(json!({
        "url": stream_url,
        "headers": data.get("http_headers").cloned().unwrap_or(json!({})),
        "title": first_text(&data, &["track", "title"]),
        "artist": first_text(&data, &["artist", "uploader", "channel"]).map(|a| crate::util::clean_channel_artist(&a)).unwrap_or_default(),
        "cover": data.get("thumbnail").filter(|t| crate::util::truthy(t)).cloned().unwrap_or(J::Null),
        "duration": data.get("duration").and_then(J::as_f64).unwrap_or(0.0),
        "contentType": match ext { "webm" => json!("audio/webm"), "m4a" | "mp4" => json!("audio/mp4"), _ => J::Null },
    }))
}

#[derive(Default, Clone)]
pub struct AudioOptions {
    pub download_quality: Option<String>,
    pub stream_safe: bool,
}

pub async fn download_audio(url: &str, out_dir: &Path, base_name: &str, format: &str, progress: Option<Progress>, handle: Option<ProcessHandle>, options: AudioOptions) -> Result<String> {
    let audio_format = if format.is_empty() { "flac" } else { format };
    let template = out_dir.join(format!("{base_name}.%(ext)s"));
    let quality = options.download_quality.clone().unwrap_or_else(|| "best".into());
    let audio_quality = if ["320k", "256k", "192k", "128k"].contains(&quality.as_str()) { quality.clone() } else { "0".to_string() };
    let build = |fmt: &str| {
        let mut f = vec![
            "--extract-audio".to_string(), "--audio-format".to_string(), audio_format.to_string(), "--audio-quality".to_string(), audio_quality.clone(), "--format".to_string(), fmt.to_string(),
            "--output".to_string(), path_string(&template), "--ffmpeg-location".to_string(), path_string(&paths::ffmpeg()), "--no-playlist".to_string(), "--no-warnings".to_string(), "--prefer-free-formats".to_string(), "--newline".to_string(),
            "--concurrent-fragments".to_string(), "8".to_string(), "--retries".to_string(), "3".to_string(), "--fragment-retries".to_string(), "3".to_string(), "--continue".to_string(), "--part".to_string(),
        ];
        if audio_format == "flac" {
            f.extend(["--postprocessor-args".to_string(), "ExtractAudio:-sample_fmt s16".to_string()]);
        } else if quality == "320k" && audio_format == "mp3" {
            f.extend(["--postprocessor-args".to_string(), "ExtractAudio:-b:a 320k".to_string()]);
        }
        f
    };
    let format = if options.stream_safe { "bestaudio[acodec^=opus]/bestaudio[ext=webm]/bestaudio[ext=m4a]/bestaudio/best" } else { "bestaudio/best" };
    let flags = build(format);
    with_client_fallback(handle.as_ref(), |client| {
        let flags = client_flags(&flags, client);
        let (handle, progress) = (handle.as_ref(), progress.as_ref());
        async move { run_with_progress(url, &flags, handle, progress).await }
    })
    .await?;
    let file = out_dir.join(format!("{base_name}.{audio_format}"));
    verify_downloaded_audio(&file).await?;
    Ok(path_string(&file))
}

pub async fn download_background_video(url: &str, out_dir: &Path, base_name: &str, quality: &str, handle: Option<ProcessHandle>, progress: Option<Progress>) -> Result<String> {
    let template = out_dir.join(format!("{base_name}_background.%(ext)s"));
    let height: u32 = if ["1080", "720", "480", "360"].contains(&quality) { quality.parse().unwrap() } else { 1080 };
    let format = format!("bestvideo[height<={height}][fps<=30]/best[height<={height}][fps<=30]");
    let flags = vec![
        "--format".to_string(), format, "--output".to_string(), path_string(&template), "--no-playlist".to_string(), "--no-warnings".to_string(), "--newline".to_string(), "--retries".to_string(), "3".to_string(), "--fragment-retries".to_string(),
        "3".to_string(), "--continue".to_string(), "--part".to_string(),
    ];
    with_client_fallback(handle.as_ref(), |client| {
        let flags = client_flags(&flags, client);
        let (handle, progress) = (handle.as_ref(), progress.as_ref());
        async move { run_with_progress(url, &flags, handle, progress).await }
    })
    .await?;
    let prefix = format!("{base_name}_background.");
    let mut newest: Option<(std::time::SystemTime, std::path::PathBuf)> = None;
    for entry in std::fs::read_dir(out_dir)?.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let lower = name.to_lowercase();
        if name.starts_with(&prefix) && [".mp4", ".webm", ".mkv", ".mov"].iter().any(|e| lower.ends_with(e)) {
            if let Ok(time) = entry.metadata().and_then(|m| m.modified()) {
                if newest.as_ref().map(|(t, _)| time > *t).unwrap_or(true) {
                    newest = Some((time, entry.path()));
                }
            }
        }
    }
    let raw = newest.map(|(_, p)| p).ok_or_else(|| anyhow!("Arka plan videosu indirildi ancak dosya bulunamadı."))?;
    match compress_and_cap_video(&raw, MAX_VIDEO_BYTES, height).await {
        Ok(path) => {
            let dir = out_dir.to_path_buf();
            tokio::task::spawn_blocking(move || clean_video_cache(&dir));
            Ok(path)
        }
        Err(e) => {
            log::warn!("[ytdlp] Video sıkıştırma uyarısı: {e}. Ham video kullanılacak.");
            Ok(path_string(&raw))
        }
    }
}

const PLAYLIST_FILTER_PARAM: &str = "EgIQAw%253D%253D";

pub async fn search_youtube_playlists(query: &str, count: usize) -> Result<J> {
    match crate::yt_search::search_playlists(query, count).await {
        Ok(found) if !found.is_empty() => {
            let list = found
                .into_iter()
                .map(|mut e| {
                    if e.get("title").and_then(J::as_str).is_none_or(str::is_empty) {
                        e["title"] = json!("Adsız Liste");
                    }
                    e
                })
                .collect();
            return Ok(J::Array(list));
        }
        Ok(_) => log::info!("[youtube] yerleşik liste araması sonuç vermedi; yt-dlp deneniyor"),
        Err(e) => log::info!("[youtube] yerleşik liste araması başarısız ({e}); yt-dlp deneniyor"),
    }
    let result = search_youtube_playlists_ytdlp(query, count).await;
    if result.is_err() {
        crate::ytdlp_update::check_after_failure();
    }
    result
}

async fn search_youtube_playlists_ytdlp(query: &str, count: usize) -> Result<J> {
    let url = format!("https://www.youtube.com/results?search_query={}&sp={PLAYLIST_FILTER_PARAM}", crate::net::encode_component(query));
    let mut flags = s(&["--dump-single-json", "--flat-playlist", "--no-warnings", "--skip-download", "--playlist-end"]);
    flags.push(count.to_string());
    let info = run_json(&url, &flags, 120, false).await?;
    let list: Vec<J> = info
        .get("entries")
        .and_then(J::as_array)
        .into_iter()
        .flatten()
        .filter(|e| !text(e, "id").is_empty())
        .take(count)
        .map(|e| {
            json!({
                "id": e.get("id"),
                "title": opt_text(e, "title").unwrap_or_else(|| "Adsız Liste".into()),
                "channel": first_text(e, &["channel", "uploader"]).unwrap_or_default(),
                "thumbnail": last_thumbnail(e),
                "trackCount": e.get("playlist_count").filter(|c| c.is_number()).cloned().unwrap_or(J::Null),
            })
        })
        .collect();
    Ok(J::Array(list))
}

pub async fn get_youtube_playlist_tracks(playlist_id: &str) -> Result<J> {
    let url = format!("https://www.youtube.com/playlist?list={playlist_id}");
    let info = run_json(&url, &s(&["--dump-single-json", "--flat-playlist", "--no-warnings", "--skip-download"]), 180, false).await?;
    let tracks: Vec<J> = info
        .get("entries")
        .and_then(J::as_array)
        .into_iter()
        .flatten()
        .filter(|e| !text(e, "id").is_empty())
        .map(|e| {
            json!({
                "title": opt_text(e, "title").unwrap_or_else(|| "Bilinmeyen Şarkı".into()),
                "artist": first_text(e, &["channel", "uploader"]).map(|a| crate::util::clean_channel_artist(&a)).unwrap_or_else(|| "Bilinmeyen Sanatçı".into()),
                "cover": last_thumbnail(e),
                "url": format!("https://www.youtube.com/watch?v={}", text(e, "id")),
            })
        })
        .collect();
    if tracks.is_empty() {
        bail!("Bu listeden şarkı bilgisi alınamadı.");
    }
    Ok(json!({"name": opt_text(&info, "title").unwrap_or_else(|| "YouTube Listesi".into()), "tracks": tracks}))
}

// ---- Ses doğrulama --------------------------------------------------------------------
pub async fn ffmpeg_output(args: &[String]) -> Result<(bool, String)> {
    let mut cmd = Command::new(paths::ffmpeg());
    cmd.args(args).stdin(Stdio::null());
    hide_console(&mut cmd);
    let out = cmd.output().await.map_err(|e| anyhow!("ffmpeg not found: {e}"))?;
    Ok((out.status.success(), String::from_utf8_lossy(&out.stderr).to_string()))
}

pub async fn ffmpeg_run(args: &[&str]) -> Result<()> {
    let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let (ok, stderr) = ffmpeg_output(&owned).await?;
    if !ok {
        bail!("{}", stderr.trim().to_string());
    }
    Ok(())
}

pub fn parse_ffmpeg_info(output: &str) -> J {
    static STREAM: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Stream #.*Audio:").unwrap());
    static CODEC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Audio:\s*([^,\s]+)").unwrap());
    static RATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)\s*Hz").unwrap());
    static KBPS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(\d+)\s*kb/s").unwrap());
    static BITRATE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"bitrate:\s*(\d+)\s*kb/s").unwrap());
    static SAMPLE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(s16|s24|s32|flt|fltp|dbl|dblp)(?-u:\b)").unwrap());
    let stream = output.lines().find(|l| STREAM.is_match(l)).unwrap_or("");
    let positive = |c: Option<regex::Captures>| c.and_then(|c| c[1].parse::<i64>().ok()).filter(|v| *v != 0);
    json!({
        "codec": CODEC.captures(stream).map(|c| c[1].to_string()),
        "sampleRate": positive(RATE.captures(stream)),
        "bitRateKbps": positive(KBPS.captures(stream)).or_else(|| positive(BITRATE.captures(output))),
        "sampleFormat": SAMPLE.captures(stream).map(|c| c[1].to_string()),
    })
}

pub fn describe_quality(track: &J, info: &J) -> &'static str {
    static LOSSLESS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(flac|alac|pcm_|wavpack)").unwrap());
    let codec = text(info, "codec");
    if codec.is_empty() {
        return "Ses biçimi doğrulanamadı.";
    }
    let lossless = LOSSLESS.is_match(codec);
    if lossless && ["youtube", "spotify"].contains(&text(track, "source")) {
        return "Dosya kayıpsız biçimde kodlanmış; çevrimiçi kaynak kayıplı olduğu için özgün kayıpsız ses değildir.";
    }
    if lossless {
        "Kayıpsız codec algılandı; orijinal kaydın kalitesi yalnızca dosyadan kesin doğrulanamaz."
    } else {
        "Kayıplı codec algılandı."
    }
}

pub async fn inspect_audio(file: &str, track: &J) -> Result<J> {
    let args: Vec<String> = ["-hide_banner", "-i", file, "-t", "0.1", "-f", "null", "-"].iter().map(|a| a.to_string()).collect();
    let (ok, stderr) = tokio::time::timeout(std::time::Duration::from_secs(15), ffmpeg_output(&args)).await.map_err(|_| anyhow!("Ses dosyası okunamadı veya bozuk."))??;
    if !ok {
        bail!("Ses dosyası okunamadı veya bozuk.");
    }
    let mut info = parse_ffmpeg_info(&stderr);
    let explanation = describe_quality(track, &info);
    info["explanation"] = json!(explanation);
    Ok(info)
}

pub fn has_audio_container_header(buf: &[u8]) -> bool {
    if buf.len() < 8 {
        return false;
    }
    buf.starts_with(b"OggS") || buf.starts_with(b"fLaC") || buf.starts_with(b"ID3") || (buf[0] == 0xFF && buf[1] & 0xE0 == 0xE0) || &buf[4..8] == b"ftyp"
}

pub async fn verify_downloaded_audio(file: &Path) -> Result<u64> {
    let meta = std::fs::metadata(file).ok().filter(|m| m.is_file() && m.len() > 0).ok_or_else(|| anyhow!("İndirilen ses dosyası eksik veya boş."))?;
    if meta.len() >= 16384 {
        use std::io::Read;
        let mut buf = [0u8; 32];
        if std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut buf)).is_ok() && has_audio_container_header(&buf) {
            return Ok(meta.len());
        }
    }
    let info = inspect_audio(&path_string(file), &json!({"source": "unknown"})).await?;
    if text(&info, "codec").is_empty() {
        bail!("İndirilen dosyada okunabilir ses akışı bulunamadı.");
    }
    Ok(meta.len())
}

// ---- Video sıkıştırma -----------------------------------------------------------------
pub const MAX_VIDEO_BYTES: u64 = 250 * 1024 * 1024;
const TARGET_SAFETY_BYTES: f64 = 240.0 * 1024.0 * 1024.0;

pub async fn video_duration(path: &str) -> f64 {
    static DURATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"Duration:\s*(\d+):(\d+):(\d+\.?\d*)").unwrap());
    let args = vec!["-hide_banner".to_string(), "-i".to_string(), path.to_string()];
    if let Ok((_, stderr)) = ffmpeg_output(&args).await {
        if let Some(c) = DURATION.captures(&stderr) {
            let parse = |i: usize| c[i].parse::<f64>().unwrap_or(0.0);
            return parse(1) * 3600.0 + parse(2) * 60.0 + parse(3);
        }
    }
    180.0
}

pub async fn compress_and_cap_video(input: &Path, max_bytes: u64, max_height: u32) -> Result<String> {
    if !input.exists() {
        bail!("Video dosyası bulunamadı: {}", input.display());
    }
    let dir = input.parent().unwrap_or(Path::new("."));
    let stem = input.file_stem().and_then(|s| s.to_str()).unwrap_or("video");
    let temp = dir.join(format!("{stem}.compressed.tmp.mp4"));
    let finished = dir.join(format!("{stem}.mp4"));
    let _ = std::fs::remove_file(&temp);
    let scale = format!("scale=w='min(1920,iw)':h='min({max_height},ih)':force_original_aspect_ratio=decrease:force_divisible_by=2,fps=30");
    let input_text = path_string(input);
    let temp_text = path_string(&temp);
    ffmpeg_run(&["-hide_banner", "-loglevel", "error", "-y", "-i", &input_text, "-vf", &scale, "-an", "-c:v", "libx264", "-preset", "veryfast", "-crf", "26", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &temp_text]).await?;
    if std::fs::metadata(&temp)?.len() > max_bytes {
        let duration = video_duration(&input_text).await;
        let bitrate_bps = ((TARGET_SAFETY_BYTES * 8.0) / duration.max(10.0)).floor().max(100_000.0);
        let k = (bitrate_bps / 1000.0).floor() as u64;
        let second = dir.join(format!("{stem}.capped.tmp.mp4"));
        let _ = std::fs::remove_file(&second);
        let second_text = path_string(&second);
        let (b, maxrate, buf) = (format!("{k}k"), format!("{}k", (k as f64 * 1.15).floor() as u64), format!("{}k", k * 2));
        ffmpeg_run(&["-hide_banner", "-loglevel", "error", "-y", "-i", &temp_text, "-vf", &scale, "-an", "-c:v", "libx264", "-preset", "veryfast", "-b:v", &b, "-maxrate", &maxrate, "-bufsize", &buf, "-pix_fmt", "yuv420p", "-movflags", "+faststart", &second_text]).await?;
        let _ = std::fs::remove_file(&temp);
        std::fs::rename(&second, &temp)?;
    }
    if input != finished {
        let _ = std::fs::remove_file(input);
    }
    if finished.exists() {
        let _ = std::fs::remove_file(&finished);
    }
    std::fs::rename(&temp, &finished)?;
    Ok(path_string(&finished))
}

/// Sıkıştırma adımı sesi her zaman atar (`-an`); ses kanalı taşıyan şarkı videosu, sıkıştırma
/// gelmeden önceki sürümlerden kalmıştır.
pub fn has_audio_stream(ffmpeg_info: &str) -> bool {
    ffmpeg_info.lines().any(|line| line.contains("Stream #") && line.contains("Audio:"))
}

/// Eski bir şarkı videosunu yerinde yeniden sıkıştırır; sonuç küçükse dosyanın yerine geçer ve
/// kazanılan bayt sayısı döner. Sonuç büyükse ya da dosya o an kullanımdaysa özgün dosya kalır.
/// Arka planda çalıştığı için ffmpeg iki iş parçacığıyla sınırlanır.
pub async fn recompress_track_video(path: &Path) -> Result<Option<u64>> {
    let (_, info) = ffmpeg_output(&["-hide_banner".to_string(), "-i".to_string(), path_string(path)]).await?;
    if !has_audio_stream(&info) {
        return Ok(None);
    }
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("video");
    let temp = path.with_file_name(format!("{stem}.recompress.tmp.mp4"));
    let _ = std::fs::remove_file(&temp);
    let scale = "scale=w='min(1920,iw)':h='min(1080,ih)':force_original_aspect_ratio=decrease:force_divisible_by=2,fps=30";
    let (input, output) = (path_string(path), path_string(&temp));
    let encoded = ffmpeg_run(&["-hide_banner", "-loglevel", "error", "-y", "-i", &input, "-vf", scale, "-an", "-c:v", "libx264", "-preset", "veryfast", "-crf", "26", "-threads", "2", "-pix_fmt", "yuv420p", "-movflags", "+faststart", &output]).await;
    let replace = || -> Result<Option<u64>> {
        let before = std::fs::metadata(path)?.len();
        let after = std::fs::metadata(&temp)?.len();
        if after == 0 || after >= before {
            return Ok(None);
        }
        std::fs::rename(&temp, path)?;
        Ok(Some(before - after))
    };
    let result = encoded.and_then(|_| replace());
    let _ = std::fs::remove_file(&temp);
    result
}

const VIDEO_CACHE_LIMIT: u64 = 2_684_354_560;

/// Klasördeki videolar 2.5 GB kotasını aşarsa en eski erişilenden başlayarak siler.
pub fn clean_video_cache(dir: &Path) {
    let mut videos: Vec<(std::path::PathBuf, u64, std::time::SystemTime)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            [".mp4", ".webm", ".mkv", ".mov"].iter().any(|ext| name.ends_with(ext))
        })
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            let time = m.accessed().or_else(|_| m.modified()).ok()?;
            m.is_file().then(|| (e.path(), m.len(), time))
        })
        .collect();
    let mut total: u64 = videos.iter().map(|v| v.1).sum();
    if total <= VIDEO_CACHE_LIMIT {
        return;
    }
    videos.sort_by_key(|v| v.2);
    for (path, size, _) in videos {
        if total <= VIDEO_CACHE_LIMIT {
            break;
        }
        if std::fs::remove_file(&path).is_ok() {
            total -= size;
        }
    }
}

// ---- Efektler -------------------------------------------------------------------------
const SAFETY_LIMITER: &str = "alimiter=limit=0.9:level=0";

fn eight_d_filter(style: &str) -> String {
    let chain = match style {
        "echo" => "apulsator=hz=0.08,aecho=0.6:0.7:150:0.35,extrastereo=m=2.2",
        "hall" => "apulsator=hz=0.08,aecho=0.7:0.85:700:0.3,extrastereo=m=2.5",
        "deep" => "apulsator=hz=0.07,bass=g=6,aecho=0.6:0.7:300:0.25,extrastereo=m=2.3",
        "fast" => "apulsator=hz=0.15,extrastereo=m=2.5",
        _ => "apulsator=hz=0.08,extrastereo=m=2.5",
    };
    format!("{chain},{SAFETY_LIMITER}")
}

fn codec_args(format: &str) -> &'static [&'static str] {
    match format {
        "wav" => &["-codec:a", "pcm_s16le"],
        "flac" => &["-codec:a", "flac", "-sample_fmt", "s16"],
        "m4a" => &["-codec:a", "aac", "-b:a", "320k"],
        "opus" => &["-codec:a", "libopus", "-b:a", "256k"],
        _ => &["-codec:a", "libmp3lame", "-q:a", "0"],
    }
}

pub async fn generate_8d(input: &str, output: &str, format: &str, style: &str) -> Result<()> {
    let filter = eight_d_filter(style);
    let mut args: Vec<&str> = vec!["-y", "-i", input, "-af", &filter];
    args.extend_from_slice(codec_args(format));
    args.push(output);
    ffmpeg_run(&args).await.map_err(|e| anyhow!("8D dönüşümü başarısız: {e}"))
}

pub async fn normalize_loudness(file: &str, format: &str) -> Result<()> {
    let ext = crate::util::ext_of(file);
    let temp = format!("{}.norm{}", &file[..file.len() - ext.len()], ext);
    let mut args: Vec<&str> = vec!["-y", "-i", file, "-af", "loudnorm=I=-14:TP=-1.5:LRA=11", "-ar", "48000"];
    args.extend_from_slice(codec_args(format));
    args.push(&temp);
    ffmpeg_run(&args).await.map_err(|e| anyhow!("Ses seviyesi normalizasyonu başarısız: {e}"))?;
    std::fs::rename(&temp, file)?;
    Ok(())
}

/// PCM çözümleme: ffmpeg çıktısını doğrudan bellekte okur.
pub async fn decode_pcm(args: &[String]) -> Result<Vec<u8>> {
    let mut cmd = Command::new(paths::ffmpeg());
    cmd.args(args).stdin(Stdio::null()).stderr(Stdio::null());
    hide_console(&mut cmd);
    let out = cmd.output().await.map_err(|e| anyhow!("ffmpeg not found: {e}"))?;
    if !out.status.success() && out.stdout.is_empty() {
        bail!("ffmpeg {} kodu ile sonlandı.", out.status.code().unwrap_or(-1));
    }
    Ok(out.stdout)
}

pub async fn compute_waveform(file: &str) -> Result<J> {
    const BUCKETS: usize = 150;
    let args: Vec<String> = ["-i", file, "-ac", "1", "-ar", "2000", "-f", "s16le", "-"].iter().map(|a| a.to_string()).collect();
    let pcm = decode_pcm(&args).await.map_err(|e| anyhow!("Dalga formu üretilemedi: {e}"))?;
    Ok(J::Array(waveform_peaks(&pcm, BUCKETS)))
}

pub fn waveform_peaks(pcm: &[u8], buckets: usize) -> Vec<J> {
    let samples = pcm.len() / 2;
    if samples == 0 {
        return vec![json!(0); buckets];
    }
    let size = (samples / buckets).max(1);
    (0..buckets)
        .map(|b| {
            let start = b * size;
            let end = (start + size).min(samples);
            let mut max = 0i32;
            for i in start..end {
                let v = (i16::from_le_bytes([pcm[i * 2], pcm[i * 2 + 1]]) as i32).abs();
                max = max.max(v);
            }
            crate::util::num(crate::util::js_round(max as f64 / 32768.0 * 100.0) / 100.0)
        })
        .collect()
}

#[cfg(test)]
mod client_tests {
    use super::*;

    #[test]
    fn format_hatasinda_siradaki_istemci_denenir() {
        let rt = tokio::runtime::Builder::new_current_thread().build().unwrap();
        let mut seen = Vec::new();
        let result = rt.block_on(with_client_fallback(None, |client| {
            seen.push(client);
            let ok = client.is_some();
            async move { if ok { Ok(1) } else { Err(anyhow!("ERROR: [youtube] x: Requested format is not available.")) } }
        }));
        assert_eq!(result.unwrap(), 1);
        assert_eq!(seen, vec![CLIENTS[0], CLIENTS[1]]);

        let mut calls = 0;
        let failed: Result<()> = rt.block_on(with_client_fallback(None, |_| {
            calls += 1;
            async { Err(anyhow!("Video unavailable")) }
        }));
        assert!(failed.is_err());
        assert_eq!(calls, 1, "istemciyle ilgisi olmayan hata yinelenmez");

        let handle = ProcessHandle::default();
        handle.kill();
        let mut calls = 0;
        let stopped: Result<()> = rt.block_on(with_client_fallback(Some(&handle), |_| {
            calls += 1;
            async { Err(anyhow!("HTTP Error 403: Forbidden")) }
        }));
        assert!(stopped.is_err());
        assert_eq!(calls, 1, "durdurulan indirme yeniden başlatılmaz");
    }

    #[test]
    fn tls_hatasi_tarayici_taklidiyle_bir_kez_yinelenir() {
        let flags = s(&["--format", "bestaudio/best"]);
        let error = "ERROR: \n[download] Got error: [SSL: INVALID_SESSION_ID] invalid session id (_ssl.c:1087). Giving up after 3 retries";
        let retry = tls_retry_flags(&flags, error).unwrap();
        assert_eq!(&retry[2..], ["--impersonate", "chrome"]);
        assert!(tls_retry_flags(&retry, error).is_none(), "ikinci kez yinelenmez");
        assert!(tls_retry_flags(&flags, "[SSL: CERTIFICATE_VERIFY_FAILED] certificate verify failed (_ssl.c:1007)").is_none());
        assert!(tls_retry_flags(&flags, "Video unavailable").is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ffmpeg_bilgisi_ayristirilir() {
        let out = "Input #0\n  Duration: 00:03:00.00, start: 0.0, bitrate: 128 kb/s\n  Stream #0:0: Audio: opus, 48000 Hz, stereo, fltp\n";
        let info = parse_ffmpeg_info(out);
        assert_eq!(info["codec"], "opus");
        assert_eq!(info["sampleRate"], 48000);
        assert_eq!(info["bitRateKbps"], 128);
        assert_eq!(info["sampleFormat"], "fltp");
        assert_eq!(parse_ffmpeg_info("alakasiz")["codec"], J::Null);
    }

    #[test]
    fn ses_kanali_algilanir() {
        assert!(has_audio_stream("  Stream #0:0: Video: h264\n  Stream #0:1(und): Audio: aac (LC), 44100 Hz\n"));
        assert!(!has_audio_stream("  Stream #0:0[0x1](und): Video: h264 (High), yuv420p, 640x360\n"));
        assert!(!has_audio_stream("Audio: yalnızca metinde geçiyor"));
    }

    #[test]
    fn eski_video_sessiz_ve_kucuk_olarak_yeniden_sikistirilir() {
        if !crate::paths::ffmpeg().exists() {
            eprintln!("ffmpeg bulunamadı, test atlandı");
            return;
        }
        let dir = std::env::temp_dir().join(format!("neptune-video-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let video = dir.join("eski_background.mp4");
        let video_text = path_string(&video);
        let rt = tokio::runtime::Runtime::new().unwrap();
        // Eski sürümlerin bıraktığı gibi: yüksek bit hızlı, sesli video.
        rt.block_on(ffmpeg_run(&["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=640x360:rate=30:duration=4", "-f", "lavfi", "-i", "sine=frequency=440:duration=4", "-c:v", "libx264", "-preset", "ultrafast", "-b:v", "4000k", "-c:a", "aac", "-shortest", &video_text])).unwrap();
        let before = std::fs::metadata(&video).unwrap().len();
        let saved = rt.block_on(recompress_track_video(&video)).unwrap();
        let after = std::fs::metadata(&video).unwrap().len();
        assert!(saved.is_some(), "yer kazanılmadı");
        assert_eq!(saved.unwrap(), before - after);
        let (_, info) = rt.block_on(ffmpeg_output(&["-hide_banner".into(), "-i".into(), video_text.clone()])).unwrap();
        assert!(!has_audio_stream(&info), "ses kanalı kalmış");
        assert!(info.contains("Video: h264"), "video bozulmuş: {info}");
        // Sessiz (zaten sıkıştırılmış) videoya ikinci kez dokunulmaz.
        assert_eq!(rt.block_on(recompress_track_video(&video)).unwrap(), None);
        assert!(std::fs::read_dir(&dir).unwrap().count() == 1, "geçici dosya kalmış");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn kalite_aciklamasi() {
        assert_eq!(describe_quality(&json!({"source": "youtube"}), &json!({"codec": "flac"})), "Dosya kayıpsız biçimde kodlanmış; çevrimiçi kaynak kayıplı olduğu için özgün kayıpsız ses değildir.");
        assert_eq!(describe_quality(&json!({"source": "local"}), &json!({"codec": "flac"})), "Kayıpsız codec algılandı; orijinal kaydın kalitesi yalnızca dosyadan kesin doğrulanamaz.");
        assert_eq!(describe_quality(&json!({}), &json!({"codec": "opus"})), "Kayıplı codec algılandı.");
        assert_eq!(describe_quality(&json!({}), &json!({"codec": null})), "Ses biçimi doğrulanamadı.");
    }

    #[test]
    fn ses_kapsayici_basliklari() {
        assert!(has_audio_container_header(b"OggS....xxxxxxxx"));
        assert!(has_audio_container_header(b"fLaC....xxxxxxxx"));
        assert!(has_audio_container_header(b"ID3.....xxxxxxxx"));
        assert!(has_audio_container_header(b"....ftypM4A xxxx"));
        assert!(has_audio_container_header(&[0xFF, 0xFB, 0, 0, 0, 0, 0, 0]));
        assert!(!has_audio_container_header(b"<html><body>hata"));
    }

    #[test]
    fn dalga_formu_tepe_degerleri() {
        let mut pcm = Vec::new();
        for v in [0i16, 16384, -32768, 0] {
            pcm.extend_from_slice(&v.to_le_bytes());
        }
        let peaks = waveform_peaks(&pcm, 2);
        assert_eq!(peaks, vec![json!(0.5), json!(1)]);
        assert_eq!(waveform_peaks(&[], 3), vec![json!(0), json!(0), json!(0)]);
    }

    #[test]
    fn baslik_sanatci_ayrimi() {
        assert_eq!(split_dash("Sanatçı - Şarkı", "Kanal".into()), ("Sanatçı".to_string(), "Şarkı".to_string()));
        assert_eq!(split_dash("Şarkı", "Kanal".into()), ("Kanal".to_string(), "Şarkı".to_string()));
    }

    #[test]
    fn efekt_zinciri_guvenlik_sinirlayicisi_ile_biter() {
        for style in ["pure", "echo", "hall", "deep", "fast", "bilinmeyen"] {
            assert!(eight_d_filter(style).ends_with(SAFETY_LIMITER));
        }
    }
}
