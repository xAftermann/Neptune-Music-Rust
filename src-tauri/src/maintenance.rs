//! Kütüphane bakımı: disk eşitleme, depolama hesabı, sağlık taraması, liste eşitleme,
//! başlık temizleme ve dosya sahipliği denetimi.
use crate::track_match::normalize_for_match;
use crate::util::{is_inside, now_ms, opt_text, real_path, text, truthy, J};
use parking_lot::Mutex;
use regex::{Regex, RegexBuilder};
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

// ---- Dosya sahipliği ------------------------------------------------------------------
static TRACK_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}|yt-[A-Za-z0-9_-]+)(?:_8d|_background)?\.(?:mp3|flac|wav|m4a|opus|mp4|webm|mkv|mov)(?:\.tmp)?$").unwrap());
static BACKGROUND_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(?:custom(?:-\d+)?|background\d*)\.(?:jpg|mp4)(?:\.tmp|\.part)?$").unwrap());
static COVER_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}\.jpg$").unwrap());

pub fn is_owned_app_file(file: &str, music: &Path, user_data: &Path) -> bool {
    let path = Path::new(file);
    if !path.is_absolute() {
        return false;
    }
    let Ok(actual) = real_path(path) else { return false };
    let name = actual.file_name().and_then(|n| n.to_str()).unwrap_or("");
    let roots: [(PathBuf, &Regex); 3] = [(music.to_path_buf(), &TRACK_FILE), (user_data.join("backgrounds"), &BACKGROUND_FILE), (user_data.join("playlist-covers"), &COVER_FILE)];
    roots.iter().any(|(root, pattern)| real_path(root).map(|r| is_inside(&r, &actual) && pattern.is_match(name)).unwrap_or(false))
}

/// Yalnızca uygulamanın kendi ürettiği dosyaları siler; kilitli dosya işlemi durdurmaz.
pub fn safe_unlink(file: &str) {
    if file.is_empty() || !Path::new(file).exists() {
        return;
    }
    if !is_owned_app_file(file, &crate::paths::music_dir(), &crate::paths::user_data()) {
        log::warn!("[files] Neptune dışındaki dosya silinmedi: {file}");
        return;
    }
    if let Err(e) = std::fs::remove_file(file) {
        log::warn!("[files] dosya silinemedi (kilitli olabilir): {file} {e}");
    }
}

// ---- Eski şarkı videolarının sıkıştırılması ------------------------------------------
/// Bir kez çalıştığını gösteren işaret dosyası (ayarlar yalnızca bilinen anahtarları saklar).
const RECOMPRESS_MARKER: &str = "track-videos-recompressed-v1";

/// Kütüphane ve listelerdeki, uygulamaya ait, var olan mp4 şarkı videoları (yinelenmeden).
pub fn track_video_paths(tracks: &[J], music: &Path, user_data: &Path) -> Vec<PathBuf> {
    let mut seen = HashSet::new();
    tracks
        .iter()
        .filter_map(|t| opt_text(t, "videoPath"))
        .filter(|p| p.to_lowercase().ends_with(".mp4") && seen.insert(p.to_lowercase()))
        .filter(|p| Path::new(p).is_file() && is_owned_app_file(p, music, user_data))
        .map(PathBuf::from)
        .collect()
}

/// Sıkıştırma gelmeden önceki sürümlerin indirdiği şarkı videoları ses kanalı taşır ve onlarca MB
/// tutabilir. Açılıştan bir süre sonra bunlar bir kez, sırayla yeniden sıkıştırılır; oyun açıkken
/// beklenir. İş bitince işaret dosyası yazılır ve bir daha çalışmaz.
pub async fn recompress_legacy_track_videos_once() {
    let user_data = crate::paths::user_data();
    let marker = user_data.join(RECOMPRESS_MARKER);
    if marker.exists() {
        return;
    }
    let mut tracks = crate::library::get_all();
    tracks.extend(crate::playlists::all_tracks());
    let paths = track_video_paths(&tracks, &crate::paths::music_dir(), &user_data);
    let (mut count, mut saved) = (0usize, 0u64);
    for path in paths {
        while crate::game_detect::is_active() {
            tokio::time::sleep(std::time::Duration::from_secs(30)).await;
        }
        match crate::ytdlp::recompress_track_video(&path).await {
            Ok(Some(bytes)) => {
                count += 1;
                saved += bytes;
            }
            Ok(None) => {}
            Err(e) => log::warn!("[videolar] yeniden sıkıştırılamadı ({}): {e}", path.display()),
        }
    }
    if count > 0 {
        log::info!("[videolar] {count} eski şarkı videosu sıkıştırıldı, {} MB yer açıldı", saved / (1024 * 1024));
    }
    let _ = std::fs::write(&marker, format!("{count} video, {saved} bayt\n"));
}

// ---- "Sanatçı - Topic" adlarının temizlenmesi ----------------------------------------
const TOPIC_MARKER: &str = "artist-topic-cleaned-v1";

/// Sanatçısı YouTube'un otomatik kanal adıyla ("Tarkan - Topic") kaydedilmiş şarkılar için
/// (kimlik, temiz ad) çiftleri; her kimlik bir kez.
pub fn topic_artist_fixes(tracks: &[J]) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    tracks
        .iter()
        .filter_map(|t| {
            let (id, artist) = (text(t, "id"), text(t, "artist"));
            let cleaned = crate::util::clean_channel_artist(artist);
            (!id.is_empty() && cleaned != artist.trim() && seen.insert(id.to_string())).then(|| (id.to_string(), cleaned))
        })
        .collect()
}

/// Önceki sürümlerin "Sanatçı - Topic" olarak kaydettiği sanatçı adlarını bir kez düzeltir.
pub fn clean_topic_artists_once() {
    let marker = crate::paths::user_data().join(TOPIC_MARKER);
    if marker.exists() {
        return;
    }
    let mut tracks = crate::library::get_all();
    tracks.extend(crate::playlists::all_tracks());
    let fixes = topic_artist_fixes(&tracks);
    for (id, artist) in &fixes {
        crate::records::update_everywhere(id, &json!({"artist": artist}));
    }
    if !fixes.is_empty() {
        log::info!("[kütüphane] {} şarkının sanatçı adındaki \"- Topic\" eki kaldırıldı", fixes.len());
        crate::core::notify_library_changed();
        crate::core::notify_playlists_changed(json!({"action": "artistCleanup"}));
    }
    let _ = std::fs::write(&marker, format!("{}
", fixes.len()));
}

// ---- Disk eşitleme --------------------------------------------------------------------
/// Silinmiş video/8D dosyalarının alanlarını temizler; değişiklik varsa true döner.
pub async fn sync_optional_media() -> bool {
    let library = crate::library::get_all();
    let lists = crate::playlists::get_all();
    let mut paths: HashSet<String> = HashSet::new();
    let mut collect = |t: &J| {
        for key in ["videoPath", "filePath8D"] {
            if let Some(p) = opt_text(t, key) {
                paths.insert(p);
            }
        }
    };
    library.iter().for_each(&mut collect);
    lists.iter().flat_map(|p| p["tracks"].as_array().cloned().unwrap_or_default()).for_each(|t| collect(&t));
    let exists: HashMap<String, bool> = tokio::task::spawn_blocking(move || paths.into_iter().map(|p| {
        let e = Path::new(&p).exists();
        (p, e)
    }).collect()).await.unwrap_or_default();
    let patch_for = |t: &J| -> Option<J> {
        let mut patch = serde_json::Map::new();
        for key in ["videoPath", "filePath8D"] {
            if let Some(p) = opt_text(t, key) {
                if !exists.get(&p).copied().unwrap_or(true) {
                    patch.insert(key.to_string(), J::Null);
                }
            }
        }
        (!patch.is_empty()).then_some(J::Object(patch))
    };
    let mut changed = false;
    for t in &library {
        if let Some(patch) = patch_for(t) {
            crate::library::update(text(t, "id"), &patch);
            changed = true;
        }
    }
    for p in &lists {
        for t in p["tracks"].as_array().into_iter().flatten() {
            if let Some(patch) = patch_for(t) {
                crate::playlists::update_track(text(p, "id"), text(t, "id"), &patch);
                changed = true;
            }
        }
    }
    changed
}

// ---- Depolama hesabı ------------------------------------------------------------------
static BG_VIDEO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)_background\.[^.]+$").unwrap());
static AUDIO_FILE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.(flac|opus|mp3|m4a|aac|wav|ogg|wma)$").unwrap());
static AI_DIR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(whisper-models|translate-models|voice-intent-models|\.cache$|models$)").unwrap());

/// Sabit bağlantılı dosyalar iki kez sayılmaz. Dosya kimliği 64 bit olarak okunur.
#[cfg(windows)]
fn file_identity(path: &Path) -> Option<(u32, u64)> {
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::{GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS};
    let file = std::fs::OpenOptions::new().read(true).custom_flags(FILE_FLAG_BACKUP_SEMANTICS).open(path).ok()?;
    let mut info: BY_HANDLE_FILE_INFORMATION = unsafe { std::mem::zeroed() };
    if unsafe { GetFileInformationByHandle(file.as_raw_handle() as _, &mut info) } == 0 {
        return None;
    }
    Some((info.dwVolumeSerialNumber, ((info.nFileIndexHigh as u64) << 32) | info.nFileIndexLow as u64))
}

#[cfg(not(windows))]
fn file_identity(path: &Path) -> Option<(u32, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(path).ok()?;
    Some((m.dev() as u32, m.ino()))
}

pub fn scan_storage(music: &Path, user_data: &Path, install: Option<&Path>) -> J {
    let (mut music_b, mut videos, mut ai, mut application, mut other, mut total) = (0u64, 0u64, 0u64, 0u64, 0u64, 0u64);
    let mut roots: Vec<(&Path, &str)> = vec![(music, "music"), (user_data, "app")];
    if let Some(install) = install {
        roots.push((install, "install"));
    }
    let mut seen: HashSet<String> = HashSet::new();
    for (root, area) in roots {
        let mut pending = vec![root.to_path_buf()];
        while let Some(dir) = pending.pop() {
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for entry in entries.flatten() {
                let Ok(kind) = entry.file_type() else { continue };
                if kind.is_symlink() {
                    continue;
                }
                let full = entry.path();
                if kind.is_dir() {
                    pending.push(full);
                    continue;
                }
                if !kind.is_file() {
                    continue;
                }
                let key = match file_identity(&full) {
                    Some((dev, ino)) if ino != 0 => format!("{dev}:{ino}"),
                    _ => full.to_string_lossy().to_lowercase(),
                };
                if !seen.insert(key) {
                    continue;
                }
                let Ok(meta) = entry.metadata() else { continue };
                let size = meta.len();
                let name = entry.file_name().to_string_lossy().to_string();
                let top = full.strip_prefix(root).ok().and_then(|r| r.components().next()).map(|c| c.as_os_str().to_string_lossy().to_lowercase()).unwrap_or_default();
                let bucket = match area {
                    "install" => &mut application,
                    "music" if BG_VIDEO.is_match(&name) => &mut videos,
                    "music" if AUDIO_FILE.is_match(&name) => &mut music_b,
                    "music" => &mut other,
                    // İndirilen yt-dlp gibi araçlar uygulamanın parçasıdır.
                    "app" if top == "tools" => &mut application,
                    _ if AI_DIR.is_match(&top) => &mut ai,
                    _ => &mut other,
                };
                *bucket += size;
                total += size;
            }
        }
    }
    json!({"music": music_b, "videos": videos, "ai": ai, "application": application, "other": other, "total": total, "scannedAt": now_ms()})
}

pub fn dir_size(root: &Path) -> u64 {
    let mut total = 0;
    let Ok(entries) = std::fs::read_dir(root) else { return 0 };
    for entry in entries.flatten() {
        let path = entry.path();
        match entry.file_type() {
            Ok(k) if k.is_dir() => total += dir_size(&path),
            Ok(_) => total += entry.metadata().map(|m| m.len()).unwrap_or(0),
            Err(_) => {}
        }
    }
    total
}

// ---- Kütüphane bakımı -----------------------------------------------------------------
fn brief(t: &J) -> J {
    json!({"id": t.get("id"), "title": t.get("title"), "artist": t.get("artist"), "filePath": t.get("filePath")})
}

pub fn missing(tracks: &[J]) -> Vec<J> {
    tracks.iter().filter(|t| !crate::util::value_exists(t, "filePath")).map(brief).collect()
}

pub fn duplicate_groups(tracks: &[J]) -> Vec<J> {
    let mut order: Vec<String> = Vec::new();
    let mut groups: HashMap<String, Vec<&J>> = HashMap::new();
    for t in tracks {
        let key = format!("{}|{}", normalize_for_match(text(t, "title")), normalize_for_match(text(t, "artist")));
        if !groups.contains_key(&key) {
            order.push(key.clone());
        }
        groups.entry(key).or_default().push(t);
    }
    order.iter().filter(|k| groups[*k].len() > 1).map(|k| J::Array(groups[k].iter().map(|t| brief(t)).collect())).collect()
}

static RELINK_AUDIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.(mp3|ogg|wav|flac|m4a|aac|opus|wma|webm)$").unwrap());

pub fn build_relink_index(folder: &Path) -> HashMap<String, String> {
    let mut index = HashMap::new();
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if entry.file_type().map(|k| k.is_file()).unwrap_or(false) && RELINK_AUDIO.is_match(&name) {
            index.insert(name.to_lowercase(), entry.path().to_string_lossy().to_string());
        }
    }
    index
}

pub fn find_relink_candidate(track: &J, index: &HashMap<String, String>) -> Option<String> {
    let wanted = crate::util::basename(text(track, "filePath")).to_lowercase();
    index.get(&wanted).cloned()
}

// ---- Kütüphane Doktoru ----------------------------------------------------------------
const SEVEN_DAYS_MS: i64 = 7 * 24 * 60 * 60 * 1000;

pub fn should_run_weekly_scan(last: &J) -> bool {
    if !truthy(last) {
        return true;
    }
    let time = match last {
        J::Number(n) => n.as_f64().map(|v| v as i64),
        J::String(s) => chrono::DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp_millis()),
        _ => None,
    };
    match time {
        Some(t) => now_ms() - t >= SEVEN_DAYS_MS,
        None => true,
    }
}

pub fn scan_library_health(tracks: &[J]) -> J {
    let (mut healthy, mut missing_audio, mut missing_video, mut corrupted) = (0, 0, 0, 0);
    let mut issues = Vec::new();
    for t in tracks {
        let mut has_issue = false;
        let (mut audio, mut video) = ("healthy", "healthy");
        match opt_text(t, "filePath") {
            None => {
                audio = "missing";
                missing_audio += 1;
                has_issue = true;
            }
            Some(path) => match std::fs::metadata(&path) {
                Ok(m) if m.len() == 0 => {
                    audio = "corrupted";
                    corrupted += 1;
                    has_issue = true;
                }
                Ok(_) => {}
                Err(_) => {
                    audio = "missing";
                    missing_audio += 1;
                    has_issue = true;
                }
            },
        }
        if let Some(path) = opt_text(t, "videoPath") {
            match std::fs::metadata(&path) {
                Ok(m) if m.len() == 0 => {
                    video = "corrupted";
                    missing_video += 1;
                    has_issue = true;
                }
                Ok(_) => {}
                Err(_) => {
                    video = "missing";
                    missing_video += 1;
                    has_issue = true;
                }
            }
        }
        if has_issue {
            issues.push(json!({
                "id": t.get("id"),
                "title": opt_text(t, "title").unwrap_or_else(|| "Bilinmeyen Şarkı".into()),
                "artist": opt_text(t, "artist").unwrap_or_else(|| "Bilinmeyen Sanatçı".into()),
                "audioStatus": audio, "videoStatus": video,
                "canAutoRepair": t.get("sourceUrl").map(truthy).unwrap_or(false) || t.get("videoId").map(truthy).unwrap_or(false),
            }));
        } else {
            healthy += 1;
        }
    }
    json!({"totalTracks": tracks.len(), "healthyCount": healthy, "missingAudioCount": missing_audio, "missingVideoCount": missing_video, "corruptedCount": corrupted, "timestamp": now_ms(), "issues": issues})
}

// ---- Liste eşitleme -------------------------------------------------------------------
fn identity(t: &J) -> String {
    format!("{}\0{}", normalize_for_match(text(t, "artist")), normalize_for_match(text(t, "title")))
}

pub struct SyncPreview {
    pub added: Vec<J>,
    pub removed: Vec<J>,
    pub unchanged: usize,
}

pub fn preview_sync(local: &[J], remote: &[J]) -> SyncPreview {
    let mut local_counts: HashMap<String, i32> = HashMap::new();
    let mut remote_counts: HashMap<String, i32> = HashMap::new();
    for t in local {
        *local_counts.entry(identity(t)).or_default() += 1;
    }
    for t in remote {
        *remote_counts.entry(identity(t)).or_default() += 1;
    }
    let added: Vec<J> = remote
        .iter()
        .filter(|t| match local_counts.get_mut(&identity(t)) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        })
        .cloned()
        .collect();
    let removed: Vec<J> = local
        .iter()
        .filter(|t| match remote_counts.get_mut(&identity(t)) {
            Some(n) if *n > 0 => {
                *n -= 1;
                false
            }
            _ => true,
        })
        .cloned()
        .collect();
    let unchanged = local.len() - removed.len();
    SyncPreview { added, removed, unchanged }
}

pub fn order_synced_tracks(local: &[J], remote: &[J]) -> Vec<J> {
    let mut by_identity: HashMap<String, std::collections::VecDeque<&J>> = HashMap::new();
    for t in local {
        by_identity.entry(identity(t)).or_default().push_back(t);
    }
    let mut ordered: Vec<J> = Vec::new();
    let mut used: HashSet<String> = HashSet::new();
    for r in remote {
        if let Some(found) = by_identity.get_mut(&identity(r)).and_then(|q| q.pop_front()) {
            ordered.push(found.clone());
            used.insert(text(found, "id").to_string());
        }
    }
    ordered.extend(local.iter().filter(|t| !used.contains(text(t, "id"))).cloned());
    ordered
}

pub fn parse_playlist_source(value: &J) -> anyhow::Result<J> {
    let raw = value.as_str().unwrap_or("").trim();
    let url = url::Url::parse(raw).map_err(|_| anyhow::anyhow!("Geçerli bir Spotify, Deezer veya YouTube liste bağlantısı gir."))?;
    if url.scheme() != "https" {
        anyhow::bail!("Liste bağlantısı HTTPS olmalı.");
    }
    static SPOTIFY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"/(playlist|album)/[A-Za-z0-9]+").unwrap());
    static YT_ID: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[\w-]{8,80}$").unwrap());
    let host = url.host_str().unwrap_or("");
    if host == "open.spotify.com" && SPOTIFY.is_match(url.path()) {
        return Ok(json!({"type": "spotify", "url": url.to_string()}));
    }
    if crate::deezer::is_deezer_url(raw) && crate::deezer::is_deezer_playlist_url(raw) {
        return Ok(json!({"type": "deezer", "url": url.to_string()}));
    }
    if ["youtube.com", "www.youtube.com", "music.youtube.com"].contains(&host) {
        if let Some((_, id)) = url.query_pairs().find(|(k, _)| k == "list") {
            if YT_ID.is_match(&id) {
                return Ok(json!({"type": "youtube", "url": id.to_string()}));
            }
        }
    }
    anyhow::bail!("Bağlantı, Spotify veya Deezer albümü/listesi ya da YouTube çalma listesi olmalı.")
}

// ---- Başlık temizleme -----------------------------------------------------------------
const NOISE: [&str; 17] = [
    r"official\s*(?:music)?\s*(?:video|clip|audio|lyric|visualizer)", r"official\s*video", r"official\s*clip", r"official\s*audio", r"official\s*visualizer", r"official\s*lyric\s*video", r"lyric\s*video", "lyrics?", "sözleri",
    r"şarkı\s*sözleri", r"clip\s*officiel", r"video\s*officiel", "clip", "klip", "visualizer", "audio", "video",
];
const QUALITY: [&str; 9] = ["4k", "1080p", "720p", "hd", "hq", "60fps", "remaster(?:ed)?", "remaster", "explicit"];

fn ci(pattern: &str) -> Regex {
    RegexBuilder::new(pattern).case_insensitive(true).build().unwrap()
}

static TITLE_PATTERNS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    let q = QUALITY.join("|");
    let mut list = vec![ci(&format!(r"[\[\(]\s*(?:{q})(?:\s+(?:{q}))*\s*[\]\)]"))];
    list.extend(NOISE.iter().map(|kw| ci(&format!(r"[\[\(]\s*{kw}\s*[\]\)]"))));
    let all: Vec<&str> = NOISE.iter().chain(QUALITY.iter()).copied().collect();
    list.push(ci(&format!(r"[\[\(][^\]\)]*?(?:{})[^\]\)]*?[\]\)]", all.join("|"))));
    list
});
static QUOTES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?s)^["'“](.*)["'”]$"#).unwrap());
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s{2,}").unwrap());
static TAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\s\-_|:]+$").unwrap());

pub fn clean_track_title(title: &str) -> String {
    if title.trim().is_empty() {
        return title.to_string();
    }
    let mut cleaned = title.to_string();
    for pattern in TITLE_PATTERNS.iter() {
        cleaned = pattern.replace_all(&cleaned, " ").into_owned();
    }
    let cleaned = QUOTES.replace(cleaned.trim(), "$1").into_owned();
    let cleaned = SPACES.replace_all(&cleaned, " ").trim().to_string();
    let cleaned = TAIL.replace(&cleaned, "").trim().to_string();
    if cleaned.is_empty() {
        title.to_string()
    } else {
        cleaned
    }
}

// ---- Sonraki şarkı doğrulayıcı ---------------------------------------------------------
const VERIFY_TTL_MS: i64 = 30_000;
static VERIFY_CACHE: LazyLock<Mutex<HashMap<String, (bool, i64)>>> = LazyLock::new(Default::default);

pub fn verify_file_exists_fast(path: &str) -> bool {
    if path.is_empty() {
        return false;
    }
    if crate::covers::is_remote(path) {
        return true;
    }
    let now = now_ms();
    if let Some((exists, at)) = VERIFY_CACHE.lock().get(path) {
        if now - at < VERIFY_TTL_MS {
            return *exists;
        }
    }
    let exists = Path::new(path).exists();
    VERIFY_CACHE.lock().insert(path.to_string(), (exists, now));
    exists
}

/// Kayıtlı yolunda bulunamayan bir şarkı dosyasının durumu.
#[derive(Debug, PartialEq)]
pub enum MissingFile {
    /// Dosya aslında yerinde (önbellek eskiydi).
    Present,
    /// Aynı adla aranan klasörlerden birinde bulundu (Müzik klasörü taşındı, kullanıcı adı değişti).
    Relocated(PathBuf),
    /// Dosyanın klasörüne ya da sürücüsüne şu an ulaşılamıyor (harici disk takılı değil,
    /// ağ klasörü kapalı, erişim reddedildi). Dosya silinmiş sayılmaz.
    Unreachable,
    /// Klasör yerinde ama dosya yok: gerçekten silinmiş.
    Deleted,
}

/// Eksik görünen dosyanın gerçekten silinip silinmediğine karar verir. Yalnızca `Deleted`
/// şarkıyı kütüphaneden kaldırmaya yeter; geçici olarak ulaşılamayan dosya için kayıt silinmez.
pub fn classify_missing_file(path: &str, search_dirs: &[PathBuf]) -> MissingFile {
    let file = Path::new(path);
    if path.trim().is_empty() {
        return MissingFile::Deleted;
    }
    match file.try_exists() {
        Ok(true) => return MissingFile::Present,
        Ok(false) => {}
        Err(_) => return MissingFile::Unreachable,
    }
    if let Some(name) = file.file_name() {
        for dir in search_dirs {
            let candidate = dir.join(name);
            if candidate != file && candidate.is_file() {
                return MissingFile::Relocated(candidate);
            }
        }
    }
    match file.parent() {
        Some(parent) if !parent.as_os_str().is_empty() && matches!(parent.try_exists(), Ok(true)) && parent.is_dir() => MissingFile::Deleted,
        _ => MissingFile::Unreachable,
    }
}

pub fn verify_next_track(track: &J, use_8d: bool) -> J {
    if !truthy(track) {
        return json!({"exists": false, "isDeleted": true, "targetPath": null});
    }
    if crate::util::flag(track, "streaming") || crate::covers::is_remote(text(track, "sourceUrl")) {
        return json!({"exists": true, "isDeleted": false, "targetPath": null, "streaming": true});
    }
    if use_8d {
        if let Some(path) = opt_text(track, "filePath8D") {
            if verify_file_exists_fast(&path) {
                return json!({"exists": true, "isDeleted": false, "targetPath": path, "is8D": true});
            }
        }
    }
    let Some(path) = opt_text(track, "filePath") else {
        return json!({"exists": false, "isDeleted": true, "targetPath": null});
    };
    let exists = verify_file_exists_fast(&path);
    json!({"exists": exists, "isDeleted": !exists, "targetPath": path})
}

pub fn invalidate_verify(path: &str) {
    if !path.is_empty() {
        VERIFY_CACHE.lock().insert(path.to_string(), (false, now_ms()));
    }
}

// ---- Çeviri önbelleği -----------------------------------------------------------------
pub mod translation_cache {
    use super::*;
    use crate::store::Store;
    use sha2::{Digest, Sha256};

    static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("translation-cache", json!({}))));
    static CORRUPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x{0900}-\x{097F}\x{0980}-\x{09FF}\x{0B80}-\x{0BFF}\x{1100}-\x{11FF}\x{3130}-\x{318F}\x{AC00}-\x{D7AF}\x{4E00}-\x{9FFF}]").unwrap());
    static MESSY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"[\s\-_.:,;'"!?]+"#).unwrap());
    const LATIN_TARGETS: [&str; 6] = ["en", "tr", "de", "fr", "es", "hu"];

    fn clean(s: &str) -> String {
        MESSY.replace_all(s.to_lowercase().trim(), " ").into_owned()
    }

    fn normalize_meta(meta: &J) -> String {
        let title = text(meta, "title");
        if title.is_empty() {
            return String::new();
        }
        format!("{}|{}", clean(title), clean(text(meta, "artist")))
    }

    fn key(track_id: &str, target: &str, provider: &str, source: &str, lines: &[J]) -> String {
        let texts: Vec<&J> = lines.iter().map(|l| l.get("text").unwrap_or(&J::Null)).collect();
        let payload = serde_json::to_string(&json!([source, texts])).unwrap_or_default();
        let fingerprint = hex::encode(Sha256::digest(payload.as_bytes()));
        format!("v3:{track_id}:{target}:{provider}:{}", &fingerprint[..24])
    }

    fn corrupted(target: &str, lines: &[J]) -> bool {
        LATIN_TARGETS.contains(&target) && lines.iter().any(|l| CORRUPT.is_match(l.as_str().unwrap_or("")))
    }

    pub fn get(track_id: &str, target: &str, provider: &str, source: &str, lines: &[J]) -> Option<J> {
        if track_id.is_empty() || source.is_empty() {
            return None;
        }
        let entry = STORE.lock().get(&key(track_id, target, provider, source, lines)).cloned()?;
        let saved = entry.get("lines").and_then(J::as_array)?;
        if saved.is_empty() || corrupted(target, saved) {
            return None;
        }
        Some(J::Array(saved.clone()))
    }

    pub fn save(track_id: &str, target: &str, lines: &[J], provider: &str, source: &str, source_lines: &[J], meta: &J) {
        if track_id.is_empty() || lines.is_empty() || source.is_empty() {
            return;
        }
        let payload = json!({"lines": lines, "targetLang": target, "provider": provider, "updatedAt": now_ms()});
        let mut store = STORE.lock();
        store.put(&key(track_id, target, provider, source, source_lines), payload.clone());
        let meta_key = normalize_meta(meta);
        if !meta_key.is_empty() {
            store.put(&format!("v3:meta:{meta_key}"), payload);
        }
        store.commit();
    }

    pub fn clear_track(track_id: &str, target: Option<&str>) {
        let mut store = STORE.lock();
        let all = store.all();
        let prefix = format!("v3:{track_id}:");
        let mut changed = false;
        for k in all.as_object().unwrap().keys() {
            if !track_id.is_empty() && k.starts_with(&prefix) && target.map(|t| k.contains(&format!(":{t}:"))).unwrap_or(true) {
                store.remove_key(k);
                changed = true;
            }
        }
        if changed {
            store.commit();
        }
    }

    pub fn has_translation(track_id: &str) -> bool {
        let store = STORE.lock();
        let prefix = format!("v3:{track_id}:");
        !track_id.is_empty() && store.all().as_object().unwrap().keys().any(|k| k.starts_with(&prefix))
    }

    pub fn latest(track_id: &str, meta: &J) -> Option<J> {
        let data = STORE.lock().all();
        let map = data.as_object().unwrap();
        let usable = |e: &&J| e.get("lines").and_then(J::as_array).map(|l| !l.is_empty()).unwrap_or(false);
        let mut best: Option<&J> = None;
        if !track_id.is_empty() {
            let prefix = format!("v3:{track_id}:");
            for (k, entry) in map {
                if k.starts_with(&prefix) && usable(&entry) {
                    let time = |e: &J| e.get("updatedAt").and_then(J::as_f64).unwrap_or(0.0);
                    if best.map(|b| time(entry) > time(b)).unwrap_or(true) {
                        best = Some(entry);
                    }
                }
            }
        }
        if best.is_none() {
            let meta_key = normalize_meta(meta);
            if !meta_key.is_empty() {
                best = map.get(&format!("v3:meta:{meta_key}")).filter(|e| usable(e));
            }
        }
        let best = best?;
        if corrupted(text(best, "targetLang"), best["lines"].as_array().unwrap()) {
            return None;
        }
        Some(json!({"targetLang": best.get("targetLang"), "lines": best.get("lines")}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn topic_ekli_sanatcilar_bir_kez_duzeltilir() {
        let tracks = [
            json!({"id": "a", "artist": "Tarkan - Topic"}),
            json!({"id": "b", "artist": "Sezen Aksu"}),
            json!({"id": "a", "artist": "Tarkan - Topic"}),
            json!({"id": "c", "artist": "ASLAR - Topic"}),
            json!({"artist": "Kimliksiz - Topic"}),
        ];
        assert_eq!(topic_artist_fixes(&tracks), vec![("a".to_string(), "Tarkan".to_string()), ("c".to_string(), "ASLAR".to_string())]);
    }

    #[test]
    fn baslik_temizleme() {
        assert_eq!(clean_track_title("Song (Official Video)"), "Song");
        assert_eq!(clean_track_title("Song [4K Remastered]"), "Song");
        assert_eq!(clean_track_title("Song [Official Video - 4K] - "), "Song");
        assert_eq!(clean_track_title("\"Song\""), "Song");
        assert_eq!(clean_track_title("Şarkı (Sözleri)"), "Şarkı");
        assert_eq!(clean_track_title("Song (Live at Wembley)"), "Song (Live at Wembley)");
        assert_eq!(clean_track_title("(Official Video)"), "(Official Video)");
    }

    #[test]
    fn liste_esitleme_tekrarlari_sayarak_karsilastirir() {
        let local = vec![json!({"id": "1", "title": "A", "artist": "X"}), json!({"id": "2", "title": "A", "artist": "X"}), json!({"id": "3", "title": "B", "artist": "X"})];
        let remote = vec![json!({"title": "A", "artist": "X"}), json!({"title": "C", "artist": "X"})];
        let p = preview_sync(&local, &remote);
        assert_eq!(p.added.len(), 1);
        assert_eq!(p.added[0]["title"], "C");
        assert_eq!(p.removed.len(), 2);
        assert_eq!(p.unchanged, 1);
    }

    #[test]
    fn esitleme_sirasi_uzak_listeyi_izler() {
        let local = vec![json!({"id": "1", "title": "A", "artist": "X"}), json!({"id": "2", "title": "B", "artist": "X"}), json!({"id": "3", "title": "Z", "artist": "X"})];
        let remote = vec![json!({"title": "B", "artist": "X"}), json!({"title": "A", "artist": "X"})];
        let ids: Vec<String> = order_synced_tracks(&local, &remote).iter().map(|t| text(t, "id").to_string()).collect();
        assert_eq!(ids, ["2", "1", "3"]);
    }

    #[test]
    fn liste_kaynagi_dogrulama() {
        assert_eq!(parse_playlist_source(&json!("https://open.spotify.com/playlist/abc123")).unwrap()["type"], "spotify");
        assert_eq!(parse_playlist_source(&json!("https://music.youtube.com/playlist?list=PLabcdefgh")).unwrap()["url"], "PLabcdefgh");
        assert!(parse_playlist_source(&json!("http://open.spotify.com/playlist/abc")).is_err());
        assert!(parse_playlist_source(&json!("https://example.com/x")).is_err());
        assert!(parse_playlist_source(&json!("kotu")).is_err());
    }

    #[test]
    fn haftalik_tarama_zamani() {
        assert!(should_run_weekly_scan(&J::Null));
        assert!(!should_run_weekly_scan(&json!(now_ms())));
        assert!(should_run_weekly_scan(&json!(now_ms() - SEVEN_DAYS_MS)));
        assert!(should_run_weekly_scan(&json!("kotu tarih")));
    }

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("neptune-maint-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn yeniden_sikistirma_yalnizca_uygulamanin_videolarini_secer() {
        let music = temp();
        let user_data = temp();
        let outside = temp();
        let own = music.join("5bfbd060-4fe7-43ce-9f9e-d5b5dfb33a32_background.mp4");
        let foreign = music.join("tatil-videom.mp4");
        let elsewhere = outside.join("5bfbd060-4fe7-43ce-9f9e-d5b5dfb33a33_background.mp4");
        let webm = music.join("5bfbd060-4fe7-43ce-9f9e-d5b5dfb33a34_background.webm");
        for f in [&own, &foreign, &elsewhere, &webm] {
            std::fs::write(f, b"x").unwrap();
        }
        let tracks = vec![
            json!({"videoPath": own}), json!({"videoPath": own}), json!({"videoPath": foreign}), json!({"videoPath": elsewhere}),
            json!({"videoPath": webm}), json!({"videoPath": music.join("00000000-0000-0000-0000-000000000000_background.mp4")}), json!({"id": "videosuz"}),
        ];
        assert_eq!(track_video_paths(&tracks, &music, &user_data), vec![own.clone()]);
        for d in [music, user_data, outside] {
            let _ = std::fs::remove_dir_all(d);
        }
    }

    #[test]
    fn eksik_dosya_yalnizca_klasoru_yerindeyse_silinmis_sayilir() {
        let dir = temp();
        let music = dir.join("music");
        let moved = dir.join("yeni-muzik");
        std::fs::create_dir_all(&music).unwrap();
        std::fs::create_dir_all(&moved).unwrap();
        let present = music.join("var.opus");
        std::fs::write(&present, b"x").unwrap();
        std::fs::write(moved.join("tasindi.opus"), b"x").unwrap();
        let search = [moved.clone()];
        let s = |p: &Path| p.to_string_lossy().to_string();
        assert_eq!(classify_missing_file(&s(&present), &search), MissingFile::Present);
        // Müzik klasörü taşınmış: aynı adlı dosya yeni yerde.
        assert_eq!(classify_missing_file(&s(&music.join("tasindi.opus")), &search), MissingFile::Relocated(moved.join("tasindi.opus")));
        // Klasör yerinde, dosya yok: gerçekten silinmiş.
        assert_eq!(classify_missing_file(&s(&music.join("silindi.opus")), &search), MissingFile::Deleted);
        // Klasörün kendisi yok (çıkarılmış disk, kapalı ağ klasörü): kayıt silinmemeli.
        assert_eq!(classify_missing_file(&s(&dir.join("cikarilan-disk").join("a.opus")), &search), MissingFile::Unreachable);
        assert_eq!(classify_missing_file("", &search), MissingFile::Deleted);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn saglik_taramasi_eksik_ve_bos_dosyayi_ayirir() {
        let dir = temp();
        let ok = dir.join("ok.mp3");
        let empty = dir.join("empty.mp3");
        std::fs::write(&ok, b"data").unwrap();
        std::fs::write(&empty, b"").unwrap();
        let tracks = vec![json!({"id": "1", "filePath": ok}), json!({"id": "2", "filePath": empty, "sourceUrl": "https://x"}), json!({"id": "3", "filePath": dir.join("yok.mp3")}), json!({"id": "4"})];
        let report = scan_library_health(&tracks);
        assert_eq!(report["healthyCount"], 1);
        assert_eq!(report["corruptedCount"], 1);
        assert_eq!(report["missingAudioCount"], 2);
        assert_eq!(report["issues"][0]["canAutoRepair"], true);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn depolama_hesabi_kategorileri_ayirir_ve_sabit_baglantiyi_bir_sayar() {
        let dir = temp();
        let music = dir.join("music");
        let data = dir.join("data");
        std::fs::create_dir_all(data.join("whisper-models-base")).unwrap();
        std::fs::create_dir_all(&music).unwrap();
        std::fs::write(music.join("a.opus"), vec![0; 10]).unwrap();
        std::fs::write(music.join("a_background.mp4"), vec![0; 20]).unwrap();
        std::fs::write(music.join("notlar.txt"), vec![0; 5]).unwrap();
        std::fs::write(data.join("whisper-models-base").join("m.onnx"), vec![0; 40]).unwrap();
        std::fs::create_dir_all(data.join("tools").join("yt-dlp").join("2026.11.20")).unwrap();
        std::fs::write(data.join("tools").join("yt-dlp").join("2026.11.20").join("yt-dlp.exe"), vec![0; 7]).unwrap();
        std::fs::hard_link(music.join("a.opus"), music.join("b.opus")).unwrap();
        let u = scan_storage(&music, &data, None);
        assert_eq!(u["music"], 10);
        assert_eq!(u["videos"], 20);
        assert_eq!(u["other"], 5);
        assert_eq!(u["ai"], 40);
        assert_eq!(u["application"], 7, "indirilen yt-dlp uygulama payına sayılır");
        assert_eq!(u["total"], 82);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn kopya_gruplari() {
        let tracks = vec![json!({"id": "1", "title": "A (Official Video)", "artist": "X"}), json!({"id": "2", "title": "A", "artist": "X"}), json!({"id": "3", "title": "B", "artist": "X"})];
        let groups = duplicate_groups(&tracks);
        assert_eq!(groups.len(), 1);
        assert_eq!(groups[0].as_array().unwrap().len(), 2);
    }

    #[test]
    fn dosya_sahipligi_dis_dosyalari_reddeder() {
        let dir = temp();
        let music = dir.join("m");
        let data = dir.join("d");
        std::fs::create_dir_all(&music).unwrap();
        std::fs::create_dir_all(data.join("backgrounds")).unwrap();
        let track = music.join("6f1c2b1e-1111-4222-8333-444455556666.opus");
        let foreign = music.join("kisisel-belge.mp3");
        let outside = dir.join("6f1c2b1e-1111-4222-8333-444455556666.opus");
        let bg = data.join("backgrounds").join("custom-123.jpg");
        for f in [&track, &foreign, &outside, &bg] {
            std::fs::write(f, b"x").unwrap();
        }
        assert!(is_owned_app_file(track.to_str().unwrap(), &music, &data));
        assert!(is_owned_app_file(bg.to_str().unwrap(), &music, &data));
        assert!(!is_owned_app_file(foreign.to_str().unwrap(), &music, &data));
        assert!(!is_owned_app_file(outside.to_str().unwrap(), &music, &data));
        assert!(!is_owned_app_file("goreli.mp3", &music, &data));
        let _ = std::fs::remove_dir_all(dir);
    }
}
