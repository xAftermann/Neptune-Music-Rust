//! main.js'in iş mantığı: şarkı ekleme, indirme görevleri, liste içe aktarma, ayar yan etkileri.
use crate::deezer;
use crate::events;
use crate::maintenance::{self, clean_track_title, safe_unlink};
use crate::misc::{diagnostics, metrics};
use crate::paths;
use crate::records::{download_history, history, smart_rules};
use crate::spotify;
use crate::track_match::{extract_youtube_id, find_existing_track, normalize_for_match};
use crate::util::{assign, flag, merged, now_ms, opt_text, path_string, text, truthy, value_exists, J};
use crate::ytdlp::{self, AudioOptions, ProcessHandle, Progress};
use crate::{covers, library, playlists, settings, stats};
use anyhow::{anyhow, bail, Result};
use futures_util::{stream, StreamExt};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, LazyLock};

const DOWNLOAD_HISTORY_LIMIT: usize = 100;
const DOWNLOAD_RETENTION_MS: i64 = 30 * 60 * 1000;
pub const LOCAL_AUDIO_EXTENSIONS: [&str; 9] = [".mp3", ".ogg", ".wav", ".flac", ".m4a", ".opus", ".aac", ".wma", ".webm"];

fn uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

// ---- Oturum hataları -------------------------------------------------------------------
static SESSION_ERRORS: LazyLock<Mutex<Vec<J>>> = LazyLock::new(Default::default);

pub fn report_app_error(source: &str, message: &str) {
    metrics::increment(&format!("errors.{source}"));
    let item = json!({"id": format!("{}-{:x}", now_ms(), rand::random::<u32>()), "source": source, "message": message, "time": now_ms()});
    {
        let mut errors = SESSION_ERRORS.lock();
        errors.insert(0, item.clone());
        errors.truncate(100);
    }
    log::error!("[{source}] {message}");
    events::main("app:error", item);
}

pub fn session_errors() -> J {
    J::Array(SESSION_ERRORS.lock().clone())
}

pub fn clear_session_errors() {
    SESSION_ERRORS.lock().clear();
}

// ---- Bildirimler -----------------------------------------------------------------------
pub fn notify_playlists_changed(payload: J) {
    events::main("playlists:changed", payload);
}

pub fn notify_library_changed() {
    events::main("library:changed", json!({"silent": true}));
}

// ---- Şarkı arama yardımcıları ----------------------------------------------------------
pub fn all_known_tracks() -> Vec<J> {
    let mut tracks = library::get_all();
    tracks.extend(playlists::all_tracks());
    tracks
}

pub fn find_track_anywhere(id: &str) -> Option<J> {
    library::get_by_id(id).or_else(|| playlists::all_tracks().into_iter().find(|t| text(t, "id") == id))
}

fn inside_playlist_folder(file: &str, folder: &Path) -> bool {
    !file.is_empty() && crate::util::is_inside(folder, Path::new(file))
}

/// Eski liste dosyalarını, liste silinse de kütüphanede kalacak şekilde kopyalar.
pub async fn adopt_playlist_track(track: &J) -> Result<Option<J>> {
    if text(track, "id").is_empty() || !value_exists(track, "filePath") {
        return Ok(None);
    }
    let title = normalize_for_match(text(track, "title"));
    let artist = normalize_for_match(text(track, "artist"));
    let existing = library::get_all().into_iter().find(|item| {
        text(item, "id") == text(track, "id") || (!title.is_empty() && normalize_for_match(text(item, "title")) == title && normalize_for_match(text(item, "artist")) == artist)
    });
    let mut adopted = existing.clone().unwrap_or_else(|| track.clone());
    let music = paths::music_dir();
    let lists_dir = paths::playlists_music_dir();
    for field in ["filePath", "filePath8D", "videoPath"] {
        let source = if value_exists(&adopted, field) { text(&adopted, field).to_string() } else { text(track, field).to_string() };
        if source.is_empty() || !Path::new(&source).exists() {
            if field != "filePath" {
                adopted[field] = J::Null;
            }
            continue;
        }
        if inside_playlist_folder(&source, &lists_dir) {
            let suffix = match field {
                "videoPath" => "_background",
                "filePath8D" => "_8d",
                _ => "",
            };
            let target = music.join(format!("{}{suffix}{}", text(&adopted, "id"), crate::util::ext_of(&source)));
            tokio::fs::copy(&source, &target).await?;
            adopted[field] = json!(path_string(&target));
        } else {
            adopted[field] = json!(source);
        }
    }
    const PATH_FIELDS: [&str; 3] = ["filePath", "filePath8D", "videoPath"];
    let saved = match &existing {
        Some(found) => {
            if PATH_FIELDS.iter().any(|f| found.get(*f) != adopted.get(*f)) {
                library::update(text(found, "id"), &adopted).unwrap_or_else(|| found.clone())
            } else {
                found.clone()
            }
        }
        None => library::add(adopted),
    };
    let track_id = text(track, "id");
    let saved_id = text(&saved, "id");
    for playlist in playlists::get_all() {
        for item in playlist["tracks"].as_array().unwrap() {
            let id = text(item, "id");
            if (id == track_id || id == saved_id) && PATH_FIELDS.iter().any(|f| item.get(*f) != saved.get(*f)) {
                playlists::update_track(text(&playlist, "id"), id, &crate::util::pick(&saved, &PATH_FIELDS));
            }
        }
    }
    Ok(Some(saved))
}

pub async fn adopt_existing_playlist_tracks() {
    let mut added = 0;
    let lists_dir = paths::playlists_music_dir();
    for playlist in playlists::get_all() {
        for track in playlist["tracks"].as_array().unwrap() {
            let before = library::get_by_id(text(track, "id"));
            if let Some(b) = &before {
                if b.get("filePath") == track.get("filePath") && !inside_playlist_folder(text(track, "filePath"), &lists_dir) {
                    continue;
                }
            }
            match adopt_playlist_track(track).await {
                Ok(Some(adopted)) => {
                    if before.as_ref().map(|b| b.get("filePath") != adopted.get("filePath")).unwrap_or(true) {
                        added += 1;
                    }
                }
                Ok(None) => {}
                Err(e) => report_app_error("Kütüphaneye çalma listesi aktarımı", &e.to_string()),
            }
        }
    }
    if added > 0 {
        events::main_empty("library:changed");
    }
}

/// Şarkıyı dosyalarıyla birlikte kütüphaneden ve tüm listelerden kaldırır.
pub fn remove_track_completely(id: &str) {
    let Some(track) = library::get_by_id(id) else { return };
    for field in ["filePath", "filePath8D", "videoPath"] {
        let file = text(&track, field);
        safe_unlink(file);
        maintenance::invalidate_verify(file);
    }
    library::remove(id);
    playlists::remove_track_from_all(id);
    history::remove_track(id);
    stats::remove_track(id);
}

/// Çalma sırasında dosyası bulunamayan şarkı için karar verir. Eskiden her durumda şarkı
/// kütüphaneden, listelerden, geçmişten ve istatistiklerden siliniyordu; harici disk takılı
/// değilken ya da Müzik klasörü taşındığında bu, kullanıcının verisini kalıcı olarak yok ediyordu.
/// `remove_deleted` yalnızca sıradaki şarkının otomatik denetiminde verilir; kullanıcının
/// tıkladığı şarkı hiçbir durumda silinmez.
pub fn handle_missing_track(id: &str, remove_deleted: bool) -> J {
    let Some(track) = library::get_by_id(id) else {
        return json!({"status": "unknown"});
    };
    let path = text(&track, "filePath").to_string();
    maintenance::invalidate_verify(&path);
    let search = [paths::music_dir(), paths::playlists_music_dir()];
    match maintenance::classify_missing_file(&path, &search) {
        maintenance::MissingFile::Present => json!({"status": "present", "filePath": path}),
        maintenance::MissingFile::Relocated(found) => {
            let mut patch = json!({"filePath": found});
            // Türetilmiş dosyalar aynı klasöre taşınmış olabilir; bulunamayanlar zaten dakikalık
            // eşitlemede boşaltılır.
            for field in ["filePath8D", "videoPath"] {
                if let Some(old) = opt_text(&track, field) {
                    if let maintenance::MissingFile::Relocated(p) = maintenance::classify_missing_file(&old, &search) {
                        patch[field] = json!(p);
                    }
                }
            }
            crate::records::update_everywhere(id, &patch);
            // Sessiz: arayüzün genel "dosyalar bulunamadığı için kaldırıldı" bildirimi burada yanlış olur.
            events::main("library:changed", json!({"silent": true}));
            log::info!("[kütüphane] taşınmış dosya yeniden bağlandı: {path} -> {}", found.display());
            let mut out = patch;
            out["status"] = json!("relocated");
            out
        }
        maintenance::MissingFile::Unreachable => {
            log::warn!("[kütüphane] dosyaya ulaşılamıyor, şarkı silinmedi: {path}");
            json!({"status": "unreachable"})
        }
        maintenance::MissingFile::Deleted if remove_deleted => {
            remove_track_completely(id);
            json!({"status": "deleted", "removed": true})
        }
        maintenance::MissingFile::Deleted => json!({"status": "deleted", "removed": false}),
    }
}

pub fn invalidate_all_8d_files() {
    for t in library::get_all() {
        if let Some(path) = opt_text(&t, "filePath8D") {
            safe_unlink(&path);
            library::update(text(&t, "id"), &json!({"filePath8D": null}));
        }
    }
    for p in playlists::get_all() {
        for t in p["tracks"].as_array().unwrap() {
            if let Some(path) = opt_text(t, "filePath8D") {
                safe_unlink(&path);
                playlists::update_track(text(&p, "id"), text(t, "id"), &json!({"filePath8D": null}));
            }
        }
    }
}

// ---- İndirme görevleri -----------------------------------------------------------------
struct Task {
    data: J,
    handle: ProcessHandle,
}

static TASKS: LazyLock<Mutex<Vec<Task>>> = LazyLock::new(Default::default);
static VIDEO_DOWNLOADS: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Default::default);
static RECOMMENDATION_DOWNLOADS: LazyLock<Mutex<HashMap<String, (String, tokio::sync::watch::Receiver<Option<Result<J, String>>>)>>> = LazyLock::new(Default::default);

fn terminal(status: &str) -> bool {
    ["completed", "failed", "paused", "cancelled"].contains(&status)
}

fn prune_tasks(tasks: &mut Vec<Task>) {
    let now = now_ms();
    tasks.retain(|t| !(terminal(text(&t.data, "status")) && now - t.data["createdAt"].as_i64().unwrap_or(0) > DOWNLOAD_RETENTION_MS));
    while tasks.len() > DOWNLOAD_HISTORY_LIMIT {
        match tasks.iter().position(|t| terminal(text(&t.data, "status"))) {
            Some(i) => {
                tasks.remove(i);
            }
            None => break,
        }
    }
}

fn safe_view(t: &J) -> J {
    let eta = opt_text(t, "etaText").map(|e| json!(e)).or_else(|| t.get("etaSeconds").filter(|e| truthy(e)).cloned()).unwrap_or(J::Null);
    let or_null = |k: &str| t.get(k).filter(|v| truthy(v)).cloned().unwrap_or(J::Null);
    json!({
        "id": t.get("id"), "url": t.get("url"), "kind": t.get("kind"), "status": t.get("status"), "phase": or_null("phase"),
        "percent": t.get("percent").filter(|v| truthy(v)).cloned().unwrap_or(json!(0)), "speed": or_null("speedText"), "percentPerSecond": t.get("speed").filter(|v| truthy(v)).cloned().unwrap_or(json!(0)),
        "eta": eta, "error": or_null("error"), "warning": or_null("warning"), "createdAt": t.get("createdAt"), "playlistId": or_null("playlistId"), "trackInfo": or_null("trackInfo"), "trackId": or_null("trackId"), "format": or_null("format"),
    })
}

fn publish(id: &str) {
    let mut tasks = TASKS.lock();
    prune_tasks(&mut tasks);
    let Some(task) = tasks.iter_mut().find(|t| text(&t.data, "id") == id) else { return };
    let view = safe_view(&task.data);
    if !flag(&task.data, "historyRecorded") || terminal(text(&task.data, "status")) {
        task.data["historyRecorded"] = json!(true);
        download_history::record(&view);
    }
    drop(tasks);
    events::main("download:progress", view.clone());
    crate::api_server::broadcast("download:progress", view);
}

fn with_task<T>(id: &str, f: impl FnOnce(&mut Task) -> T) -> Option<T> {
    TASKS.lock().iter_mut().find(|t| text(&t.data, "id") == id).map(f)
}

fn task_status(id: &str) -> String {
    with_task(id, |t| text(&t.data, "status").to_string()).unwrap_or_default()
}

fn new_task(data: J) -> (String, ProcessHandle) {
    let id = text(&data, "id").to_string();
    let handle = ProcessHandle::default();
    TASKS.lock().push(Task { data, handle: handle.clone() });
    publish(&id);
    (id, handle)
}

fn make_task(url: &str, kind: &str, details: J) -> (String, ProcessHandle) {
    let mut data = json!({"id": uuid(), "url": url, "kind": kind, "status": "running", "percent": 0, "createdAt": now_ms(), "lastAt": now_ms(), "lastPercent": 0});
    assign(&mut data, &details);
    new_task(data)
}

fn update_progress(id: &str, percent: f64, m: &J) {
    let running = with_task(id, |task| {
        let t = &mut task.data;
        if text(t, "status") != "running" {
            return false;
        }
        let now = now_ms();
        let delta = (percent - t["lastPercent"].as_f64().unwrap_or(0.0)).max(0.0);
        let elapsed = (now - t["lastAt"].as_i64().unwrap_or(now)).max(1) as f64;
        let speed = delta / elapsed * 1000.0;
        t["speed"] = json!(speed);
        t["etaSeconds"] = if speed > 0.0 { json!(((100.0 - percent) / speed).round() as i64) } else { J::Null };
        t["speedText"] = m.get("speedText").cloned().unwrap_or(J::Null);
        t["etaText"] = m.get("etaText").cloned().unwrap_or(J::Null);
        t["percent"] = json!(percent);
        t["lastAt"] = json!(now);
        t["lastPercent"] = json!(percent);
        true
    })
    .unwrap_or(false);
    if running {
        publish(id);
    }
}

fn task_progress(id: &str, scale: f64) -> Progress {
    let id = id.to_string();
    Arc::new(move |percent, m| update_progress(&id, percent * scale, &m))
}

/// Görevi tamamlandı veya başarısız olarak işaretler.
fn finish_task(id: &str, result: &Result<J>) {
    with_task(id, |task| {
        let t = &mut task.data;
        task.handle.clear();
        match result {
            Ok(_) if text(t, "status") == "running" => {
                t["status"] = json!("completed");
                t["percent"] = json!(100);
            }
            Ok(_) => {
                t["error"] = json!("İndirme durduruldu.");
            }
            Err(e) => {
                let status = text(t, "status");
                if status != "paused" && status != "cancelled" {
                    t["status"] = json!("failed");
                }
                t["error"] = json!(e.to_string());
            }
        }
    });
    publish(id);
}

async fn track_download(id: &str, action: impl std::future::Future<Output = Result<J>>) -> Result<J> {
    let mut result = action.await;
    if result.is_ok() && task_status(id) != "running" {
        result = Err(anyhow!("İndirme durduruldu."));
    }
    finish_task(id, &result);
    result
}

pub fn download_snapshot() -> J {
    let mut tasks = TASKS.lock();
    prune_tasks(&mut tasks);
    let active: Vec<J> = tasks.iter().map(|t| safe_view(&t.data)).collect();
    drop(tasks);
    let ids: HashSet<String> = active.iter().map(|t| text(t, "id").to_string()).collect();
    let mut all = active;
    all.extend(download_history::get_all().into_iter().filter(|t| !ids.contains(text(t, "id"))));
    all.into_iter()
        .map(|t| {
            let can = text(&t, "kind") != "playlist-track" || (truthy(t.get("playlistId").unwrap_or(&J::Null)) && truthy(t.get("trackInfo").unwrap_or(&J::Null)) && truthy(t.get("trackId").unwrap_or(&J::Null)));
            merged(&t, &json!({"canRetry": can}))
        })
        .collect()
}

pub fn pause_download(id: &J) -> Result<J> {
    let id = crate::util::valid_id(id, "Kimlik")?;
    let ok = with_task(&id, |t| {
        if text(&t.data, "status") != "running" {
            return false;
        }
        t.data["status"] = json!("paused");
        t.handle.kill();
        true
    })
    .unwrap_or(false);
    if ok {
        publish(&id);
    }
    Ok(json!(ok))
}

pub fn cancel_download(id: &J) -> Result<J> {
    let id = crate::util::valid_id(id, "Kimlik")?;
    let ok = with_task(&id, |t| {
        if !["running", "paused"].contains(&text(&t.data, "status")) {
            return false;
        }
        t.data["status"] = json!("cancelled");
        t.handle.kill();
        true
    })
    .unwrap_or(false);
    if ok {
        publish(&id);
    }
    Ok(json!(ok))
}

pub async fn retry_download(id: &J) -> Result<J> {
    let id = crate::util::valid_id(id, "Kimlik")?;
    let old = with_task(&id, |t| t.data.clone()).or_else(|| download_history::get_all().into_iter().find(|i| text(i, "id") == id)).filter(|o| ["failed", "paused", "cancelled"].contains(&text(o, "status")));
    let Some(old) = old else { bail!("Yeniden denenebilecek indirme bulunamadı.") };
    let kind = text(&old, "kind").to_string();
    if kind == "playlist-track" {
        if opt_text(&old, "playlistId").is_none() || opt_text(&old, "trackId").is_none() || !old.get("trackInfo").map(truthy).unwrap_or(false) {
            bail!("Eski indirme kaydında çalma listesi bilgisi yok; listeyi yeniden içe aktarın.");
        }
        if playlists::get_by_id(text(&old, "playlistId")).is_none() {
            bail!("Çalma listesi artık bulunmuyor.");
        }
    }
    let data = merged(&old, &json!({"status": "running", "phase": "audio", "percent": 0, "speed": 0, "speedText": null, "etaText": null, "etaSeconds": null, "error": null, "warning": null, "createdAt": now_ms(), "lastAt": now_ms(), "lastPercent": 0, "historyRecorded": false}));
    TASKS.lock().retain(|t| text(&t.data, "id") != id);
    let (_, handle) = new_task(data.clone());
    if kind == "playlist-track" {
        return track_download(&id, download_playlist_track(&id, &data, handle, true)).await;
    }
    let url = text(&data, "url").to_string();
    let options = AddOptions {
        id: Some(opt_text(&data, "trackId").unwrap_or_else(uuid)),
        format_override: Some(opt_text(&data, "format").unwrap_or_else(|| text(&settings::get_all(), "format").to_string())),
        task_id: Some(id.clone()),
        ..Default::default()
    };
    track_download(&id, add_track_from_url(&url, Some(task_progress(&id, 1.0)), Some(handle), options)).await
}

// ---- Şarkı ekleme ----------------------------------------------------------------------
#[derive(Default)]
pub struct AddOptions {
    pub id: Option<String>,
    pub metadata: Option<J>,
    pub format_override: Option<String>,
    pub skip_video: bool,
    pub stream_safe: bool,
    pub task_id: Option<String>,
}

impl AddOptions {
    fn ensure_active(&self) -> Result<()> {
        if let Some(id) = &self.task_id {
            if task_status(id) != "running" {
                bail!("İndirme durduruldu.");
            }
        }
        Ok(())
    }
}

pub fn queue_background_video(url: String, dir: std::path::PathBuf, id: String, quality: String, handle: Option<ProcessHandle>) {
    if !VIDEO_DOWNLOADS.lock().insert(id.clone()) {
        return;
    }
    tauri::async_runtime::spawn(async move {
        let result = ytdlp::download_background_video(&url, &dir, &id, &quality, handle, None).await;
        VIDEO_DOWNLOADS.lock().remove(&id);
        match result {
            Ok(path) => {
                let patch = json!({"videoPath": path});
                crate::records::update_everywhere(&id, &patch);
                events::main("track:videoReady", json!({"trackId": id, "videoPath": path}));
            }
            Err(e) => report_app_error("Video indirme", &e.to_string()),
        }
    });
}

fn video_enabled() -> Option<String> {
    let s = settings::get_all();
    (s["trackVideoDownload"] != json!(false) && s["trackVideoAutoDownload"] != json!(false)).then(|| text(&s, "trackVideoQuality").to_string())
}

fn warm_lyrics(track: &J) {
    let (title, artist) = (text(track, "title").to_string(), text(track, "artist").to_string());
    tauri::async_runtime::spawn(async move {
        crate::lyrics::get_lyrics(&title, &artist).await;
    });
}

async fn maybe_normalize(path: &str, format: &str) -> Result<()> {
    if settings::get_flag("loudnessNormalization") {
        ytdlp::normalize_loudness(path, format).await?;
    }
    Ok(())
}

pub async fn add_track_from_url(url: &str, progress: Option<Progress>, handle: Option<ProcessHandle>, options: AddOptions) -> Result<J> {
    let id = options.id.clone().unwrap_or_else(uuid);
    let mut ytdlp_url = url.to_string();
    let source;
    let meta;
    if spotify::is_spotify_url(url) {
        source = "spotify";
        meta = spotify::resolve_track(url).await?;
        ytdlp_url = format!("ytsearch1:{} - {} audio", text(&meta, "artist"), text(&meta, "title"));
    } else if deezer::is_deezer_url(url) {
        source = "deezer";
        meta = deezer::resolve_track(url).await?;
        ytdlp_url = format!("ytsearch1:{} - {} audio", text(&meta, "artist"), text(&meta, "title"));
    } else if spotify::is_youtube_url(url) {
        source = "youtube";
        meta = match &options.metadata {
            Some(m) => m.clone(),
            None => ytdlp::get_metadata(url).await?,
        };
    } else {
        bail!("Sadece YouTube, Spotify veya Deezer linkleri destekleniyor.");
    }
    let s = settings::get_all();
    let mut title = text(&meta, "title").to_string();
    let artist = text(&meta, "artist").to_string();
    if flag(&s, "smartTitleClean") && !title.is_empty() {
        title = clean_track_title(&title);
    }
    options.ensure_active()?;
    let known = all_known_tracks();
    if let Some(existing) = find_existing_track(&known, &title, &artist, None, Some(url)) {
        if value_exists(existing, "filePath") {
            if let Some(found) = library::get_by_id(text(existing, "id")) {
                return Ok(found);
            }
            library::add(existing.clone());
            return Ok(existing.clone());
        }
    }
    let format = options.format_override.clone().unwrap_or_else(|| text(&s, "format").to_string());
    options.ensure_active()?;
    let audio_options = AudioOptions { download_quality: opt_text(&s, "downloadQuality"), stream_safe: options.stream_safe };
    let music = paths::music_dir();
    let file_path = ytdlp::download_audio(&ytdlp_url, &music, &id, &format, progress, handle.clone(), audio_options).await?;
    options.ensure_active()?;
    if let Err(e) = maybe_normalize(&file_path, &format).await {
        log::warn!("[loudnorm] başarısız, orijinal dosya korunuyor: {e}");
    }
    options.ensure_active()?;
    let cover_fields = covers::cache_cover(meta.get("cover").unwrap_or(&J::Null)).await;
    let mut track = json!({"id": id, "title": title, "artist": if artist.is_empty() { "Bilinmeyen Sanatçı".to_string() } else { artist }});
    assign(&mut track, &cover_fields);
    assign(&mut track, &json!({"source": source, "sourceUrl": url, "format": format, "filePath": file_path, "filePath8D": null, "videoPath": null, "addedAt": now_ms()}));
    library::add(track.clone());
    warm_lyrics(&track);
    if !options.skip_video {
        if let Some(quality) = video_enabled() {
            queue_background_video(ytdlp_url, music, id, quality, handle);
        }
    }
    Ok(track)
}

pub async fn add_track_by_title_artist(title: &str, artist: &str, progress: Option<Progress>) -> Result<J> {
    let id = uuid();
    let known = all_known_tracks();
    if let Some(existing) = find_existing_track(&known, title, artist, None, None) {
        if let Some(found) = library::get_by_id(text(existing, "id")) {
            return Ok(found);
        }
        library::add(existing.clone());
        return Ok(existing.clone());
    }
    let ytdlp_url = format!("ytsearch1:{artist} - {title} audio");
    let cover = ytdlp::get_metadata(&ytdlp_url).await.ok().and_then(|m| m.get("cover").cloned()).unwrap_or(J::Null);
    let format = text(&settings::get_all(), "format").to_string();
    let music = paths::music_dir();
    let file_path = ytdlp::download_audio(&ytdlp_url, &music, &id, &format, progress, None, AudioOptions::default()).await?;
    if let Err(e) = maybe_normalize(&file_path, &format).await {
        log::warn!("[loudnorm] başarısız, orijinal dosya korunuyor: {e}");
    }
    let cover_fields = covers::cache_cover(&cover).await;
    let mut track = json!({"id": id, "title": title, "artist": if artist.is_empty() { "Bilinmeyen Sanatçı" } else { artist }});
    assign(&mut track, &cover_fields);
    assign(&mut track, &json!({"source": "youtube", "sourceUrl": null, "format": format, "filePath": file_path, "filePath8D": null, "videoPath": null, "addedAt": now_ms()}));
    library::add(track.clone());
    warm_lyrics(&track);
    if let Some(quality) = video_enabled() {
        queue_background_video(ytdlp_url, music, id, quality, None);
    }
    Ok(track)
}

pub async fn add_url_with_task(url: String) -> Result<J> {
    let format = text(&settings::get_all(), "format").to_string();
    let track_id = uuid();
    let (task_id, handle) = new_task(json!({"id": uuid(), "trackId": track_id, "format": format, "url": url, "kind": "track", "status": "running", "percent": 0, "createdAt": now_ms(), "lastAt": now_ms(), "lastPercent": 0}));
    let options = AddOptions { id: Some(track_id), format_override: Some(format), task_id: Some(task_id.clone()), ..Default::default() };
    let result = track_download(&task_id, add_track_from_url(&url, Some(task_progress(&task_id, 1.0)), Some(handle), options)).await;
    if let Err(e) = &result {
        let status = task_status(&task_id);
        if status != "paused" && status != "cancelled" {
            report_app_error("Şarkı indirme", &e.to_string());
        }
    }
    result
}

pub async fn add_batch(urls: Vec<String>) -> Result<J> {
    let total = urls.len();
    let done = Arc::new(Mutex::new(0usize));
    let results: Vec<(usize, J)> = stream::iter(urls.into_iter().enumerate())
        .map(|(i, url)| {
            let done = done.clone();
            async move {
                events::main("batch:progress", json!({"done": *done.lock(), "total": total, "current": url, "status": "downloading"}));
                let out = match add_track_from_url(&url, None, None, AddOptions::default()).await {
                    Ok(track) => json!({"url": url, "ok": true, "track": track}),
                    Err(e) => json!({"url": url, "ok": false, "error": e.to_string()}),
                };
                let value = {
                    let mut d = done.lock();
                    *d += 1;
                    *d
                };
                events::main("batch:progress", json!({"done": value, "total": total, "current": url, "status": "downloading"}));
                (i, out)
            }
        })
        .buffer_unordered(3)
        .collect()
        .await;
    events::main("batch:progress", json!({"done": total, "total": total, "current": null, "status": "done"}));
    let mut results = results;
    results.sort_by_key(|r| r.0);
    Ok(J::Array(results.into_iter().map(|r| r.1).collect()))
}

/// Çalan şarkının arka plan videosunu hazırlar; zaten iniyorsa bitmesini bekler.
pub async fn ensure_track_video(id: &str) -> Result<J> {
    let Some(track) = find_track_anywhere(id) else { return Ok(J::Null) };
    if value_exists(&track, "videoPath") {
        return Ok(track["videoPath"].clone());
    }
    let s = settings::get_all();
    if s["trackVideoDownload"] == json!(false) || s["trackVideoAutoDownload"] == json!(false) {
        return Ok(J::Null);
    }
    let url = opt_text(&track, "sourceUrl").or_else(|| opt_text(&track, "videoId").map(|v| format!("https://www.youtube.com/watch?v={v}")));
    let Some(url) = url else { return Ok(J::Null) };
    if !VIDEO_DOWNLOADS.lock().insert(id.to_string()) {
        while VIDEO_DOWNLOADS.lock().contains(id) {
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        }
        return Ok(find_track_anywhere(id).and_then(|t| t.get("videoPath").cloned()).unwrap_or(J::Null));
    }
    let dir = Path::new(text(&track, "filePath")).parent().map(Path::to_path_buf).unwrap_or_else(paths::music_dir);
    let result = ytdlp::download_background_video(&url, &dir, id, text(&s, "trackVideoQuality"), None, None).await;
    VIDEO_DOWNLOADS.lock().remove(id);
    match result {
        Ok(path) => {
            library::update(id, &json!({"videoPath": path}));
            Ok(json!(path))
        }
        Err(e) => {
            report_app_error("Video arka planı", &e.to_string());
            Ok(J::Null)
        }
    }
}

async fn download_playlist_track(task_id: &str, task: &J, handle: ProcessHandle, add_to_playlist: bool) -> Result<J> {
    let (playlist_id, track_id) = (text(task, "playlistId"), text(task, "trackId"));
    let info = task.get("trackInfo").filter(|i| truthy(i));
    let Some(info) = info.filter(|_| !playlist_id.is_empty() && !track_id.is_empty() && playlists::get_by_id(playlist_id).is_some()) else {
        bail!("Çalma listesi bulunamadı; indirme yeniden başlatılamıyor.");
    };
    let format = text(info, "format").to_string();
    with_task(task_id, |t| t.data["phase"] = json!("audio"));
    publish(task_id);
    let music = paths::music_dir();
    let file_path = ytdlp::download_audio(text(task, "url"), &music, track_id, &format, Some(task_progress(task_id, 0.95)), Some(handle), AudioOptions::default()).await?;
    if task_status(task_id) != "running" {
        bail!("İndirme durduruldu.");
    }
    if let Some(quality) = video_enabled() {
        queue_background_video(text(task, "url").to_string(), music.clone(), track_id.to_string(), quality, None);
    }
    with_task(task_id, |t| {
        t.data["phase"] = json!("processing");
        t.data["percent"] = json!(98);
        t.data["speedText"] = J::Null;
    });
    publish(task_id);
    if let Err(e) = maybe_normalize(&file_path, &format).await {
        with_task(task_id, |t| t.data["warning"] = json!(format!("Ses normalleştirilemedi: {e}")));
        report_app_error("Liste sesi normalleştirme", &e.to_string());
    }
    let cover_fields = covers::cache_cover(info.get("cover").unwrap_or(&J::Null)).await;
    let mut title = text(info, "title").to_string();
    if settings::get_flag("smartTitleClean") && !title.is_empty() {
        title = clean_track_title(&title);
    }
    let mut track = json!({"id": track_id, "title": title, "artist": opt_text(info, "artist").unwrap_or_else(|| "Bilinmeyen Sanatçı".into())});
    assign(&mut track, &cover_fields);
    assign(&mut track, &json!({"source": info.get("source"), "sourceUrl": info.get("sourceUrl"), "format": format, "filePath": file_path, "filePath8D": null, "videoPath": null, "addedAt": now_ms()}));
    let mut saved = library::add(track.clone());
    if text(&saved, "id") != track_id {
        if !value_exists(&saved, "filePath") {
            let saved_id = text(&saved, "id").to_string();
            saved = library::update(&saved_id, &merged(&track, &json!({"id": saved_id}))).unwrap_or(saved);
            playlists::update_track_in_all(&saved_id, &json!({"filePath": saved.get("filePath"), "filePath8D": null, "videoPath": saved.get("videoPath")}));
        } else if file_path != text(&saved, "filePath") && file_path != text(&saved, "videoPath") {
            safe_unlink(&file_path);
        }
    }
    if add_to_playlist && playlists::add_track(playlist_id, &saved).is_none() {
        bail!("Çalma listesi silinmiş; şarkı kütüphaneye kaydedildi.");
    }
    events::main_empty("library:changed");
    Ok(saved)
}

// ---- Liste içe aktarma -----------------------------------------------------------------
type KnownTracks = Arc<Mutex<Vec<J>>>;

fn import_key(playlist_id: &str, track: &J, index: usize) -> String {
    let normalized = normalize_for_match(&format!("{} {}", text(track, "artist"), text(track, "title")));
    let identity = ["id", "uri", "url", "videoId"].iter().find_map(|k| opt_text(track, k)).unwrap_or_else(|| {
        let field = |k: &str| track.get(k).filter(|v| truthy(v)).map(crate::records::js_string).unwrap_or_default();
        let duration = track.get("duration").filter(|v| truthy(v)).or_else(|| track.get("duration_ms").filter(|v| truthy(v))).map(crate::records::js_string).unwrap_or_default();
        format!("{normalized}:{}:{duration}:{}:{}", field("album"), field("discNumber"), field("trackNumber"))
    });
    format!("{playlist_id}:{}", if identity.is_empty() { index.to_string() } else { identity })
}

/// Listeyi eşzamanlı iki işçiyle içe aktarır. Aynı kimlikli girdiler tek kez işlenir, listede
/// bilinçli tekrarlar yeni kimlikle korunur. Başarısız şarkılar atlanır.
async fn import_playlist_items<F, Fut>(playlist_id: &str, tracks: Vec<J>, worker: F) -> Option<J>
where
    F: Fn(J) -> Fut + Clone,
    Fut: std::future::Future<Output = Result<J>>,
{
    let total = tracks.len();
    let send_progress = |done: usize, current: J| events::main("playlist:import-progress", json!({"playlistId": playlist_id, "done": done, "total": total, "current": current}));
    let mut first_for_key: HashMap<String, usize> = HashMap::new();
    let mut unique: Vec<(usize, J)> = Vec::new();
    let mut alias: Vec<usize> = Vec::with_capacity(total);
    for (i, track) in tracks.iter().enumerate() {
        let key = import_key(playlist_id, track, i);
        let first = *first_for_key.entry(key).or_insert_with(|| {
            unique.push((i, track.clone()));
            i
        });
        alias.push(first);
    }
    let done = Arc::new(Mutex::new(0usize));
    let label = |t: &J| format!("{} - {}", opt_text(t, "artist").unwrap_or_else(|| "Bilinmeyen Sanatçı".into()), opt_text(t, "title").unwrap_or_else(|| "Bilinmeyen Şarkı".into()));
    let results: Vec<(usize, Option<J>)> = stream::iter(unique)
        .map(|(i, track)| {
            let (worker, done, name) = (worker.clone(), done.clone(), label(&track));
            let title = text(&track, "title").to_string();
            let duplicates = alias.iter().filter(|a| **a == i).count();
            let send = &send_progress;
            async move {
                let imported = match worker(track).await {
                    Ok(t) => Some(t),
                    Err(e) => {
                        log::warn!("İçe aktarma sırasında bir şarkı atlandı: {title} {e}");
                        None
                    }
                };
                let value = {
                    let mut d = done.lock();
                    *d += duplicates;
                    *d
                };
                send(value, json!(name));
                (i, imported)
            }
        })
        .buffer_unordered(2)
        .collect()
        .await;
    let by_index: HashMap<usize, Option<J>> = results.into_iter().collect();
    let existing: HashSet<String> = playlists::get_by_id(playlist_id).map(|p| p["tracks"].as_array().unwrap().iter().map(|t| text(t, "id").to_string()).collect()).unwrap_or_default();
    let mut seen = HashSet::new();
    let mut ordered: Vec<String> = Vec::new();
    let mut imported_tracks = Vec::new();
    for first in &alias {
        let Some(Some(track)) = by_index.get(first) else { continue };
        let mut track = track.clone();
        let mut id = text(&track, "id").to_string();
        if id.is_empty() {
            continue;
        }
        if seen.contains(&id) || existing.contains(&id) {
            id = uuid();
            track["id"] = json!(id);
        }
        seen.insert(id.clone());
        imported_tracks.push(track);
        ordered.push(id);
    }
    if let Some(current) = playlists::get_by_id(playlist_id) {
        ordered.extend(current["tracks"].as_array().unwrap().iter().map(|t| text(t, "id").to_string()));
        if !imported_tracks.is_empty() {
            playlists::add_tracks(playlist_id, &imported_tracks);
            playlists::reorder_tracks(playlist_id, &json!(ordered));
        }
    }
    send_progress(total, J::Null);
    playlists::get_by_id(playlist_id)
}

async fn import_item(t: J, known: KnownTracks, playlist_id: String, format: String, kind: ImportKind) -> Result<J> {
    let (title, artist) = (text(&t, "title").to_string(), text(&t, "artist").to_string());
    let source_url = match kind {
        ImportKind::Youtube => opt_text(&t, "url"),
        _ => None,
    };
    let existing = {
        let list = known.lock();
        find_existing_track(&list, &title, &artist, None, source_url.as_deref()).cloned()
    };
    if let Some(existing) = existing.filter(|e| value_exists(e, "filePath")) {
        match adopt_playlist_track(&existing).await? {
            Some(adopted) => return Ok(adopted),
            None if !matches!(kind, ImportKind::ShareCode) => bail!("Var olan şarkı kütüphaneye aktarılamadı."),
            None => {}
        }
    }
    let id = uuid();
    let (download_url, cover, info) = match &kind {
        ImportKind::Youtube => (text(&t, "url").to_string(), t.get("cover").cloned().unwrap_or(J::Null), json!({"source": "youtube", "sourceUrl": t.get("url")})),
        other => {
            let search = format!("ytsearch1:{artist} - {title} audio");
            let mut url = search.clone();
            let mut cover = if matches!(other, ImportKind::Spotify(_) | ImportKind::Deezer(_)) { t.get("cover").cloned().unwrap_or(J::Null) } else { J::Null };
            if let Ok(meta) = ytdlp::get_metadata(&search).await {
                if meta.get("cover").map(truthy).unwrap_or(false) {
                    cover = meta["cover"].clone();
                }
                if let Some(u) = opt_text(&meta, "sourceUrl").filter(|u| spotify::is_youtube_url(u)) {
                    url = u;
                }
            }
            let info = match other {
                ImportKind::Spotify(source) => json!({"source": "spotify", "sourceUrl": source}),
                ImportKind::Deezer(source) => json!({"source": "deezer", "sourceUrl": source}),
                _ => json!({"source": "share-code"}),
            };
            (url, cover, info)
        }
    };
    let mut track_info = json!({"title": title, "artist": artist, "cover": cover, "format": format});
    assign(&mut track_info, &info);
    let (task_id, handle) = make_task(&download_url, "playlist-track", json!({"phase": "audio", "playlistId": playlist_id, "trackId": id, "trackInfo": track_info}));
    let snapshot = with_task(&task_id, |t| t.data.clone()).unwrap();
    let track = track_download(&task_id, download_playlist_track(&task_id, &snapshot, handle, false)).await?;
    known.lock().push(track.clone());
    Ok(track)
}

#[derive(Clone)]
enum ImportKind {
    Spotify(String),
    Deezer(String),
    Youtube,
    ShareCode,
}

pub async fn import_spotify_playlist(url: &str, existing: Option<J>, fetched: Option<J>) -> Result<J> {
    // Link kutusu tek bir içe aktarma kanalı kullanır; Deezer bağlantıları buradan Deezer koluna gider.
    if deezer::is_deezer_playlist_url(url) {
        return import_deezer_playlist(url, existing, fetched).await;
    }
    if deezer::is_deezer_url(url) {
        bail!("Bu bir Deezer şarkısı; tek şarkı eklemek için \"Link ile ekle\" kutusunu kullan. Liste veya albüm linki gerekli.");
    }
    if !spotify::is_spotify_playlist_url(url) {
        bail!("Bu bir Spotify veya Deezer çalma listesi/albüm linki değil.");
    }
    let remote = match fetched {
        Some(f) => f,
        None => spotify::get_playlist_tracks(url).await?,
    };
    run_import(remote, existing, json!({"type": "spotify", "url": url}), ImportKind::Spotify(url.to_string())).await
}

pub async fn import_deezer_playlist(url: &str, existing: Option<J>, fetched: Option<J>) -> Result<J> {
    let url = deezer::canonical(url).await?;
    let remote = match fetched {
        Some(f) => f,
        None => deezer::get_playlist_tracks(&url).await?,
    };
    run_import(remote, existing, json!({"type": "deezer", "url": url}), ImportKind::Deezer(url.clone())).await
}

pub async fn import_youtube_playlist(id: &str, existing: Option<J>, fetched: Option<J>) -> Result<J> {
    let remote = match fetched {
        Some(f) => f,
        None => ytdlp::get_youtube_playlist_tracks(id).await?,
    };
    run_import(remote, existing, json!({"type": "youtube", "url": id}), ImportKind::Youtube).await
}

async fn run_import(remote: J, existing: Option<J>, source: J, kind: ImportKind) -> Result<J> {
    let remote_tracks = remote["tracks"].as_array().cloned().unwrap_or_default();
    let target = existing.clone().unwrap_or_else(|| playlists::create(text(&remote, "name"), Some(&source)));
    let tracks = if existing.is_some() { maintenance::preview_sync(target["tracks"].as_array().unwrap_or(&Vec::new()), &remote_tracks).added } else { remote_tracks };
    let format = text(&settings::get_all(), "format").to_string();
    let known: KnownTracks = Arc::new(Mutex::new(all_known_tracks()));
    let playlist_id = text(&target, "id").to_string();
    let worker = {
        let (known, playlist_id, format, kind) = (known.clone(), playlist_id.clone(), format.clone(), kind.clone());
        move |t: J| import_item(t, known.clone(), playlist_id.clone(), format.clone(), kind.clone())
    };
    Ok(import_playlist_items(&playlist_id, tracks, worker).await.unwrap_or(J::Null))
}

pub async fn get_sync_preview(id: &J) -> Result<(J, J, maintenance::SyncPreview)> {
    let id = crate::util::valid_id(id, "Kimlik")?;
    let playlist = playlists::get_by_id(&id).filter(|p| p.get("importSource").map(truthy).unwrap_or(false)).ok_or_else(|| anyhow!("Bu liste Spotify, Deezer veya YouTube bağlantısından içe aktarılmamış."))?;
    let source = &playlist["importSource"];
    let (kind, url) = (text(source, "type"), text(source, "url"));
    if !["spotify", "deezer", "youtube"].contains(&kind) || url.is_empty() {
        bail!("Çalma listesi kaynak bilgisi geçersiz.");
    }
    let remote = if kind == "deezer" {
        if !deezer::is_deezer_playlist_url(url) {
            bail!("Deezer liste bağlantısı geçersiz.");
        }
        deezer::get_playlist_tracks(url).await?
    } else if kind == "spotify" {
        if !spotify::is_spotify_playlist_url(url) {
            bail!("Spotify liste bağlantısı geçersiz.");
        }
        spotify::get_playlist_tracks(url).await?
    } else {
        crate::util::valid_id(&json!(url), "YouTube liste kimliği")?;
        ytdlp::get_youtube_playlist_tracks(url).await?
    };
    let preview = maintenance::preview_sync(playlist["tracks"].as_array().unwrap(), remote["tracks"].as_array().unwrap());
    Ok((playlist, remote, preview))
}

pub async fn apply_sync(id: &J, remove_ids: &J) -> Result<J> {
    let (playlist, remote, preview) = get_sync_preview(id).await?;
    let allowed: HashSet<&str> = preview.removed.iter().map(|t| text(t, "id")).collect();
    let Some(removals) = remove_ids.as_array().filter(|r| r.iter().all(|i| i.as_str().map(|s| allowed.contains(s)).unwrap_or(false))) else { bail!("Geçersiz kaldırılacak şarkı listesi.") };
    let source = &playlist["importSource"];
    let url = text(source, "url").to_string();
    let updated = match text(source, "type") {
        "spotify" => import_spotify_playlist(&url, Some(playlist.clone()), Some(remote.clone())).await?,
        "deezer" => import_deezer_playlist(&url, Some(playlist.clone()), Some(remote.clone())).await?,
        _ => import_youtube_playlist(&url, Some(playlist.clone()), Some(remote.clone())).await?,
    };
    let remote_tracks = remote["tracks"].as_array().unwrap();
    if !maintenance::preview_sync(updated["tracks"].as_array().unwrap(), remote_tracks).added.is_empty() {
        bail!("Bazı yeni şarkılar indirilemedi. Mevcut şarkılar korunuyor; yeniden deneyebilirsin.");
    }
    let playlist_id = text(&playlist, "id");
    for track_id in removals {
        playlists::remove_track(playlist_id, track_id.as_str().unwrap());
    }
    let remaining = playlists::get_by_id(text(&updated, "id")).unwrap();
    let ordered: Vec<J> = maintenance::order_synced_tracks(remaining["tracks"].as_array().unwrap(), remote_tracks).iter().map(|t| t["id"].clone()).collect();
    let finished = playlists::reorder_tracks(text(&updated, "id"), &J::Array(ordered));
    notify_playlists_changed(json!({"action": "syncApply", "playlistId": updated.get("id")}));
    Ok(finished.unwrap_or(J::Null))
}

pub async fn import_share_code(code: &J, options: &J) -> Result<J> {
    let data = crate::share_center::validate_and_parse(code)?;
    let mut tracks = data["tracks"].as_array().cloned().unwrap_or_default();
    if let Some(selected) = options.get("selectedIndices").and_then(J::as_array).filter(|s| !s.is_empty()) {
        let set: HashSet<usize> = selected.iter().filter_map(|v| v.as_u64().map(|n| n as usize)).collect();
        tracks = tracks.into_iter().enumerate().filter(|(i, _)| set.contains(i)).map(|(_, t)| t).collect();
    }
    if tracks.is_empty() {
        bail!("İçe aktarılacak geçerli şarkı bulunamadı.");
    }
    let target_id = text(options, "targetPlaylistId");
    let target = if !target_id.is_empty() && target_id != "new" {
        playlists::get_by_id(target_id).ok_or_else(|| anyhow!("Seçilen hedef çalma listesi bulunamadı."))?
    } else {
        let name = opt_text(options, "newPlaylistName").unwrap_or_else(|| text(&data, "title").to_string());
        let trimmed = name.trim();
        let created = playlists::create(if trimmed.is_empty() { "İçe Aktarılan Liste" } else { trimmed }, None);
        std::fs::create_dir_all(paths::playlists_music_dir().join(text(&created, "folder")))?;
        created
    };
    let playlist_id = text(&target, "id").to_string();
    let result = json!({"id": playlist_id, "name": target.get("name"), "trackCount": tracks.len(), "type": opt_text(&data, "type").unwrap_or_else(|| "playlist".into())});
    let known: KnownTracks = Arc::new(Mutex::new(all_known_tracks()));
    let format = text(&settings::get_all(), "format").to_string();
    let background_id = playlist_id.clone();
    tauri::async_runtime::spawn(async move {
        let worker = {
            let (known, id) = (known.clone(), background_id.clone());
            move |t: J| import_item(t, known.clone(), id.clone(), format.clone(), ImportKind::ShareCode)
        };
        import_playlist_items(&background_id, tracks, worker).await;
        notify_library_changed();
        notify_playlists_changed(json!({"action": "shareCenterImportComplete", "playlistId": background_id}));
    });
    notify_library_changed();
    notify_playlists_changed(json!({"action": "shareCenterImport", "playlistId": playlist_id}));
    Ok(result)
}

/// Liste silinmeden önce aynı dosyayı kullanan kayıtlar güvenli konuma alınır.
pub async fn remove_playlist_completely(id: &str) -> Result<bool> {
    let Some(playlist) = playlists::get_by_id(id) else { return Ok(false) };
    for track in playlist["tracks"].as_array().unwrap() {
        if !value_exists(track, "filePath") {
            continue;
        }
        if adopt_playlist_track(track).await?.is_none() {
            bail!("Liste şarkısı kütüphaneye korunamadı; liste silinmedi.");
        }
    }
    if let Some(folder) = opt_text(&playlist, "folder") {
        let root = paths::playlists_music_dir();
        let dir = root.join(&folder);
        if dir.parent() != Some(root.as_path()) || folder.contains("..") || folder.contains(['/', '\\']) {
            bail!("Çalma listesi klasör yolu güvenli değil.");
        }
        let in_dir = |t: &J| ["filePath", "filePath8D", "videoPath"].iter().any(|f| inside_playlist_folder(text(t, f), &dir));
        let others = |id: &str| -> Vec<J> {
            let mut all = library::get_all();
            all.extend(playlists::get_all().into_iter().filter(|p| text(p, "id") != id).flat_map(|p| p["tracks"].as_array().cloned().unwrap_or_default()));
            all
        };
        for track in others(id) {
            if in_dir(&track) {
                adopt_playlist_track(&track).await?;
            }
        }
        if others(id).iter().any(in_dir) {
            bail!("Şarkı dosyası başka bir yerde kullanılıyor; liste silinmedi.");
        }
        if dir.exists() {
            tokio::fs::remove_dir_all(&dir).await?;
        }
    }
    safe_unlink(text(&playlist, "cover"));
    playlists::remove(id);
    Ok(true)
}

// ---- Yerel dosyalar --------------------------------------------------------------------
pub fn validate_audio_header(path: &str) -> Result<()> {
    use std::io::Read;
    let mut buf = [0u8; 64];
    let Ok(read) = std::fs::File::open(path).and_then(|mut f| f.read(&mut buf)) else { return Ok(()) };
    check_audio_header(&buf[..read])
}

pub fn check_audio_header(buf: &[u8]) -> Result<()> {
    if buf.starts_with(b"MZ") {
        bail!("Güvenlik ihlali: Bu dosya ses dosyası değil, gizlenmiş çalıştırılabilir program (.exe) dosyasıdır.");
    }
    if buf.starts_with(&[0x7F, b'E', b'L', b'F']) {
        bail!("Güvenlik ihlali: Bu dosya ses dosyası değil, çalıştırılabilir ikili dosyadır.");
    }
    let head = String::from_utf8_lossy(&buf[..buf.len().min(32)]).to_lowercase();
    let head = head.trim();
    if head.starts_with("#!") || head.starts_with("@echo") || head.starts_with("rem ") || head.starts_with("<script") || head.starts_with("powershell") {
        bail!("Güvenlik ihlali: Bu dosya ses dosyası değil, bir komut betiğidir.");
    }
    Ok(())
}

pub fn split_file_title(base: &str) -> (String, String) {
    match base.find(" - ") {
        Some(i) if i > 0 => (base[i + 3..].trim().to_string(), base[..i].trim().to_string()),
        _ => (base.to_string(), "Bilinmeyen Sanatçı".to_string()),
    }
}

pub async fn add_local_file(source: &str) -> Result<J> {
    let ext = crate::util::ext_of(source).to_lowercase();
    if !LOCAL_AUDIO_EXTENSIONS.contains(&ext.as_str()) {
        bail!("Desteklenmeyen dosya biçimi: \"{}\". Yalnızca desteklenen ses dosyaları (MP3, OGG, WAV, FLAC, M4A, AAC, OPUS, WMA, WEBM) açılabilir.", if ext.is_empty() { "uzantısız" } else { &ext });
    }
    validate_audio_header(source)?;
    let (mut title, artist) = split_file_title(&crate::util::stem_of(source));
    if settings::get("smartTitleClean") != json!(false) {
        title = clean_track_title(&title);
    }
    let known = all_known_tracks();
    if let Some(existing) = find_existing_track(&known, &title, &artist, None, None) {
        if !library::has(text(existing, "id")) {
            library::add(existing.clone());
        }
        return Ok(existing.clone());
    }
    let id = uuid();
    let dest = paths::music_dir().join(format!("{id}{ext}"));
    tokio::fs::copy(source, &dest).await.map_err(|e| crate::util::io_message(&e, Path::new(source)))?;
    let track = json!({"id": id, "title": title, "artist": artist, "cover": null, "source": "local", "sourceUrl": null, "format": &ext[1..], "filePath": dest, "filePath8D": null, "addedAt": now_ms()});
    library::add(track.clone());
    Ok(track)
}

pub async fn add_local_files(paths_list: Vec<String>) -> J {
    let results: Vec<(usize, J)> = stream::iter(paths_list.into_iter().enumerate())
        .map(|(i, path)| async move {
            let out = match add_local_file(&path).await {
                Ok(track) => json!({"path": path, "ok": true, "track": track}),
                Err(e) => json!({"path": path, "ok": false, "error": e.to_string()}),
            };
            (i, out)
        })
        .buffer_unordered(4)
        .collect()
        .await;
    let mut results = results;
    results.sort_by_key(|r| r.0);
    J::Array(results.into_iter().map(|r| r.1).collect())
}

pub async fn handle_command_line_files(args: Vec<String>) {
    for arg in args {
        if arg.is_empty() || arg.starts_with('-') {
            continue;
        }
        let lower = arg.to_lowercase();
        if [".exe", ".js", ".mjs", ".cjs"].iter().any(|e| lower.ends_with(e)) || !Path::new(&arg).is_file() {
            continue;
        }
        if LOCAL_AUDIO_EXTENSIONS.contains(&crate::util::ext_of(&arg).to_lowercase().as_str()) {
            match add_local_file(&arg).await {
                Ok(_) => events::main_empty("library:changed"),
                Err(e) => log::warn!("[open] Dosya işlenemedi: {arg} {e}"),
            }
        } else {
            log::warn!("[open] Desteklenmeyen dosya açılması engellendi: {arg}");
        }
    }
}

// ---- Akış önerisi ----------------------------------------------------------------------
pub async fn stream_recommendation(item: &J) -> Result<J> {
    crate::util::plain_object(item, "Öneri")?;
    let url = crate::util::http_url(item.get("url").unwrap_or(&J::Null), "Öneri URL’si")?;
    if !spotify::is_youtube_url(&url) {
        bail!("Bu öneri anında oynatılamıyor.");
    }
    let video_id = opt_text(item, "videoId").or_else(|| extract_youtube_id(&url));
    let (title, artist) = (text(item, "title").to_string(), text(item, "artist").to_string());
    let existing = all_known_tracks().into_iter().find(|t| {
        if !value_exists(t, "filePath") || flag(t, "streaming") {
            return false;
        }
        if video_id.is_some() && extract_youtube_id(text(t, "sourceUrl")) == video_id {
            return true;
        }
        find_existing_track(std::slice::from_ref(t), &title, &artist, None, None).is_some()
    });
    if let Some(found) = existing {
        if !library::has(text(&found, "id")) {
            library::add(found.clone());
        }
        return Ok(json!({"track": found, "local": true}));
    }
    let previous = RECOMMENDATION_DOWNLOADS.lock().get(&url).cloned();
    let id = previous.as_ref().map(|p| p.0.clone()).unwrap_or_else(|| video_id.as_ref().map(|v| format!("yt-{v}")).unwrap_or_else(uuid));
    let mut audio_rx = match previous {
        Some((_, rx)) => rx,
        None => {
            let track_id = uuid();
            let (task_id, handle) = new_task(json!({"id": uuid(), "trackId": track_id, "url": url, "kind": "track", "status": "running", "percent": 0, "createdAt": now_ms(), "lastAt": now_ms(), "lastPercent": 0}));
            let (tx, rx) = tokio::sync::watch::channel(None);
            RECOMMENDATION_DOWNLOADS.lock().insert(url.clone(), (id.clone(), rx.clone()));
            let (bg_url, temp_id) = (url.clone(), id.clone());
            let metadata = json!({"title": item.get("title"), "artist": item.get("artist"), "cover": item.get("cover")});
            tauri::async_runtime::spawn(async move {
                let options = AddOptions { id: Some(track_id), metadata: Some(metadata), skip_video: true, stream_safe: true, task_id: Some(task_id.clone()), ..Default::default() };
                let result = track_download(&task_id, add_track_from_url(&bg_url, Some(task_progress(&task_id, 1.0)), Some(handle), options)).await;
                RECOMMENDATION_DOWNLOADS.lock().remove(&bg_url);
                match result {
                    Ok(track) => {
                        events::main("track:streamDownloaded", json!({"tempId": temp_id, "track": track}));
                        events::main_empty("library:changed");
                        let _ = tx.send(Some(Ok(track)));
                    }
                    Err(e) => {
                        if task_status(&task_id) == "failed" {
                            report_app_error("Arka planda şarkı indirme", &e.to_string());
                        }
                        let _ = tx.send(Some(Err(e.to_string())));
                    }
                }
            });
            rx
        }
    };
    let audio = async move {
        loop {
            if let Some(result) = audio_rx.borrow().clone() {
                return result.map(|track| json!({"track": track, "local": true}));
            }
            if audio_rx.changed().await.is_err() {
                return Err("İndirme durduruldu.".to_string());
            }
        }
    };
    let stream_ready = async {
        let source = ytdlp::get_stream_source(&url).await.map_err(|e| e.to_string())?;
        let proxy = crate::stream_proxy::register(text(&source, "url"), &source["headers"], opt_text(&source, "contentType")).await.map_err(|e| e.to_string())?;
        let pick = |key: &str, fallback: &str| opt_text(item, key).or_else(|| opt_text(&source, key)).unwrap_or_else(|| fallback.to_string());
        let duration = source.get("duration").filter(|d| truthy(d)).or_else(|| item.get("duration").filter(|d| truthy(d))).cloned().unwrap_or(json!(0));
        Ok::<J, String>(json!({"track": {
            "id": id, "title": pick("title", "Bilinmeyen Şarkı"), "artist": pick("artist", "Bilinmeyen Sanatçı"), "cover": opt_text(item, "cover").or_else(|| opt_text(&source, "cover")), "source": "youtube", "sourceUrl": url,
            "format": "stream", "filePath": proxy, "filePath8D": null, "videoPath": null, "duration": duration, "streaming": true, "addedAt": now_ms(),
        }, "local": false}))
    };
    tokio::pin!(audio);
    tokio::pin!(stream_ready);
    // Promise.any: hangisi önce başarılı olursa; ikisi de başarısızsa ilk hata.
    let (first, second_is_audio) = tokio::select! {
        r = &mut audio => (r, false),
        r = &mut stream_ready => (r, true),
    };
    match first {
        Ok(v) => Ok(v),
        Err(first_error) => {
            let second = if second_is_audio { audio.await } else { stream_ready.await };
            second.map_err(|_| anyhow!(first_error))
        }
    }
}

// ---- Akıllı listeler -------------------------------------------------------------------
pub fn compute_smart_playlists() -> J {
    let mut seen = HashSet::new();
    let all: Vec<J> = all_known_tracks().into_iter().filter(|t| seen.insert(text(t, "id").to_string())).collect();
    let seconds = stats::track_seconds_map();
    let sec = |t: &J| seconds.get(text(t, "id")).and_then(J::as_f64).unwrap_or(0.0);
    let mut most: Vec<&J> = all.iter().filter(|t| sec(t) > 0.0).collect();
    most.sort_by(|a, b| sec(b).partial_cmp(&sec(a)).unwrap_or(std::cmp::Ordering::Equal));
    let mut recent: Vec<&J> = all.iter().collect();
    recent.sort_by_key(|t| std::cmp::Reverse(t.get("addedAt").and_then(J::as_i64).unwrap_or(0)));
    let last: HashMap<String, i64> = history::get_all().iter().map(|e| (text(e, "trackId").to_string(), e["playedAt"].as_i64().unwrap_or(0))).collect();
    let now = now_ms();
    json!({
        "mostPlayed": most.into_iter().take(50).collect::<Vec<_>>(),
        "recentlyAdded": recent.into_iter().take(50).collect::<Vec<_>>(),
        "neverPlayed": all.iter().filter(|t| sec(t) == 0.0).collect::<Vec<_>>(),
        "longUnplayed": all.iter().filter(|t| last.get(text(t, "id")).map(|p| now - p > 30 * 86_400_000).unwrap_or(false)).collect::<Vec<_>>(),
        "custom": smart_rules::get_all().into_iter().map(|rule| merged(&rule, &json!({"tracks": smart_rules::apply(&rule, &all)}))).collect::<Vec<_>>(),
    })
}

pub fn history_with_tracks() -> J {
    history::get_all().into_iter().filter_map(|e| find_track_anywhere(text(&e, "trackId")).map(|t| merged(&e, &json!({"track": t})))).collect()
}

pub fn resume_state() -> J {
    let resume = history::get_resume_state();
    if !truthy(&resume) {
        return J::Null;
    }
    find_track_anywhere(text(&resume, "trackId")).map(|t| merged(&resume, &json!({"track": t}))).unwrap_or(J::Null)
}

pub fn resolved_stats() -> J {
    stats::get_stats(&|id| find_track_anywhere(id).map(|t| crate::util::pick(&t, &["title", "artist", "cover"])))
}

fn stats_track_info(id: &str) -> Option<J> {
    find_track_anywhere(id).map(|t| crate::util::pick(&t, &["title", "artist"]))
}

/// `2026`, `"2026"` ya da `{year: 2026}`; boşsa `None` (tüm zamanlar).
pub fn stats_year(value: &J) -> Result<Option<i32>> {
    let raw = if value.is_object() { value.get("year").unwrap_or(&J::Null) } else { value };
    let year = match raw {
        J::Null => return Ok(None),
        J::Number(n) => n.as_i64(),
        J::String(s) if s.trim().is_empty() => return Ok(None),
        J::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    };
    match year {
        Some(y) if (1970..=2200).contains(&y) => Ok(Some(y as i32)),
        _ => bail!("Yıl 1970-2200 arasında bir sayı olmalı."),
    }
}

pub fn resolved_year_summary(year: Option<i32>) -> J {
    use chrono::Datelike;
    stats::year_summary(year.unwrap_or_else(|| chrono::Local::now().year()), &stats_track_info)
}

/// (içerik, önerilen dosya adı). `format`: `csv` veya `json`.
pub fn export_stats(format: &str, kind: &str, year: Option<i32>) -> Result<(String, String)> {
    let suffix = year.map(|y| y.to_string()).unwrap_or_else(|| "tum-zamanlar".to_string());
    match format {
        "csv" => Ok((stats::export_csv(kind, year, &stats_track_info)?, format!("neptune-dinleme-{kind}-{suffix}.csv"))),
        "json" => Ok((serde_json::to_string_pretty(&stats::export_json(year, &stats_track_info))?, format!("neptune-dinleme-{suffix}.json"))),
        _ => bail!("Biçim `csv` veya `json` olmalı."),
    }
}

pub fn set_track_favorite(id: &str, desired: Option<bool>) -> Option<J> {
    let track = find_track_anywhere(id)?;
    let favorite = desired.unwrap_or_else(|| !flag(&track, "favorite"));
    crate::records::update_everywhere(id, &json!({"favorite": favorite}));
    Some(merged(&track, &json!({"favorite": favorite})))
}

// ---- Ayar yan etkileri -----------------------------------------------------------------
const PRESENCE_KEYS: [&str; 7] = ["discordShowLyrics", "discordShowAiLyrics", "discordShowApp", "discordShowElapsed", "discordShowCover", "discordShowServerButton", "discordShowPlaylist"];

pub fn apply_settings_patch(patch: &J) -> J {
    let before = settings::get_all();
    let updated = settings::update(patch);
    let changed_bool = |key: &str| patch.get(key).filter(|v| v.is_boolean()).filter(|v| before.get(key) != Some(*v)).and_then(J::as_bool);
    match changed_bool("discordRpc") {
        Some(true) => crate::presence::connect(),
        Some(false) => crate::presence::shutdown(),
        None => {}
    }
    if PRESENCE_KEYS.iter().any(|k| patch.get(*k).is_some()) {
        crate::presence::refresh();
    }
    if patch.get("lyricsOverlayEnabled").is_some() {
        crate::windows::sync_lyrics_overlay();
    }
    events::send_to(events::OVERLAY, "lyricsOverlay:settings", &updated);
    match changed_bool("mediaKeys") {
        Some(true) => crate::windows::register_media_keys(),
        Some(false) => crate::windows::unregister_media_keys(),
        None => {}
    }
    if let Some(style) = patch.get("eightDStyle").filter(|s| truthy(s)) {
        if before.get("eightDStyle") != Some(style) {
            invalidate_all_8d_files();
        }
    }
    if let Some(enable) = changed_bool("startOnBoot") {
        crate::windows::apply_auto_start(enable);
    }
    if let Some(enabled) = patch.get("backgroundGpuSaver").and_then(J::as_bool) {
        crate::windows::evaluate_occlusion();
        events::main("app:gpu-saver-changed", json!({"enabled": enabled}));
    }
    let api_toggled = changed_bool("localApi").is_some();
    let port_changed = patch.get("localApiPort").filter(|v| v.is_number()).map(|v| before.get("localApiPort") != Some(v)).unwrap_or(false);
    if api_toggled || (port_changed && flag(&updated, "localApi")) {
        tauri::async_runtime::spawn(crate::api_server::sync());
    }
    updated
}

pub fn apply_settings_patch_external(patch: &J) -> J {
    let updated = apply_settings_patch(patch);
    events::main("settings:changed", updated.clone());
    updated
}

// ---- Çalan şarkı -----------------------------------------------------------------------
static NOW_PLAYING: LazyLock<Mutex<J>> = LazyLock::new(|| Mutex::new(J::Null));
static NOW_PLAYING_AT: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

pub fn last_now_playing() -> J {
    NOW_PLAYING.lock().clone()
}

/// Çalan şarkı bilgisinin arayüzden en son alındığı an (Unix ms); hiç alınmadıysa 0.
pub fn now_playing_updated_at() -> i64 {
    NOW_PLAYING_AT.load(std::sync::atomic::Ordering::SeqCst)
}

pub fn public_cover(cover: &J) -> J {
    covers::find_public(cover, &all_known_tracks())
}

pub fn now_playing(info: J) {
    NOW_PLAYING_AT.store(crate::util::now_ms(), std::sync::atomic::Ordering::SeqCst);
    let previous = std::mem::replace(&mut *NOW_PLAYING.lock(), info.clone());
    crate::thumbbar::set_playing(truthy(&info) && !flag(&info, "isPaused"));
    events::send_to(events::MAIN, "miniPlayer:update", &info);
    if settings::get_flag("discordRpc") {
        crate::presence::now_playing(merged(&info, &json!({"cover": public_cover(info.get("cover").unwrap_or(&J::Null))})));
    }
    events::send_to(events::MINI, "miniPlayer:update", &info);
    events::send_to(events::OVERLAY, "miniPlayer:update", &info);
    crate::scrobble::on_now_playing(&info);
    if crate::api_server::is_running() {
        let state = playback_state();
        if previous.get("id") != info.get("id") {
            crate::api_server::broadcast("track-changed", state);
        } else if previous.get("isPaused") != info.get("isPaused") {
            crate::api_server::broadcast("playback-changed", state);
        } else {
            crate::api_server::broadcast("progress", state);
        }
    }
}

pub fn progress(current_time: &J) {
    if settings::get_flag("discordRpc") {
        crate::presence::progress(current_time);
    }
    events::send_to(events::OVERLAY, "lyricsOverlay:progress", current_time);
}

pub fn cleared() {
    *NOW_PLAYING.lock() = J::Null;
    crate::thumbbar::set_playing(false);
    crate::scrobble::on_cleared();
    events::send_to(events::OVERLAY, "lyricsOverlay:clear", &J::Null);
    crate::presence::cleared();
}

pub fn playback_state() -> J {
    let info = last_now_playing();
    if !truthy(&info) {
        return json!({"playing": false, "paused": true, "track": null, "position": 0, "duration": 0});
    }
    let paused = flag(&info, "isPaused");
    json!({
        "playing": !paused, "paused": paused,
        "position": info.get("currentTime").filter(|v| truthy(v)).cloned().unwrap_or(json!(0)),
        "duration": info.get("duration").filter(|v| truthy(v)).cloned().unwrap_or(json!(0)),
        "volume": info.get("volume").filter(|v| v.is_number()).cloned().unwrap_or(J::Null),
        "shuffle": flag(&info, "shuffleOn"),
        "repeat": opt_text(&info, "repeatMode").unwrap_or_else(|| "off".into()),
        "eightD": flag(&info, "use8D"),
        "playbackRate": info.get("playbackRate").filter(|v| truthy(v)).cloned().unwrap_or(json!(1)),
        "playlist": opt_text(&info, "playlistName"),
        "track": {"id": info.get("id"), "title": info.get("title"), "artist": info.get("artist"), "cover": public_cover(info.get("cover").unwrap_or(&J::Null)), "filePath": opt_text(&info, "filePath")},
    })
}

// ---- Çevrimdışı arşiv -------------------------------------------------------------------
static OFFLINE_REPAIRING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn offline_store() -> parking_lot::MutexGuard<'static, crate::store::Store> {
    crate::records::OFFLINE_STORE.lock()
}

pub async fn offline_status() -> J {
    let pinned: Vec<String> = offline_store().array("pinnedIds").iter().filter_map(|v| v.as_str().map(str::to_string)).filter(|id| playlists::get_by_id(id).is_some()).collect();
    let missing = crate::records::missing_pinned_tracks(&playlists::get_all(), &pinned);
    let usage = tokio::task::spawn_blocking(|| maintenance::scan_storage(&paths::music_dir(), &paths::user_data(), None)).await.unwrap_or(J::Null);
    let store = offline_store();
    json!({"pinnedIds": pinned, "missing": missing.iter().map(|t| crate::util::pick(t, &["id", "title", "artist", "source"])).collect::<Vec<_>>(), "usedBytes": usage["music"], "capGb": store.get_or_null("capGb"), "autoRepair": store.get_or_null("autoRepair")})
}

pub async fn repair_offline_archive() -> J {
    use std::sync::atomic::Ordering;
    if OFFLINE_REPAIRING.swap(true, Ordering::SeqCst) {
        return offline_status().await;
    }
    let state = offline_status().await;
    let mut used = state["usedBytes"].as_f64().unwrap_or(0.0);
    let cap = state["capGb"].as_f64().unwrap_or(10.0) * 1024f64.powi(3);
    let pinned: Vec<String> = state["pinnedIds"].as_array().unwrap().iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
    for track in crate::records::missing_pinned_tracks(&playlists::get_all(), &pinned) {
        if text(&track, "source") == "local" {
            continue;
        }
        if cap - used < 128.0 * 1024.0 * 1024.0 {
            break;
        }
        if crate::util::valid_id(&track["id"], "Kimlik").is_err() {
            continue;
        }
        let id = text(&track, "id").to_string();
        let format = if settings::SUPPORTED_FORMATS.contains(&text(&track, "format")) { text(&track, "format").to_string() } else { text(&settings::get_all(), "format").to_string() };
        let source = text(&track, "sourceUrl");
        let url = if spotify::is_youtube_url(source) { source.to_string() } else { format!("ytsearch1:{} - {} audio", text(&track, "artist"), text(&track, "title")) };
        let result: Result<()> = async {
            let path = ytdlp::download_audio(&url, &paths::music_dir(), &id, &format, None, None, AudioOptions::default()).await?;
            let size = std::fs::metadata(&path)?.len();
            if size == 0 {
                bail!("İndirilen ses dosyası boş.");
            }
            used += size as f64;
            crate::records::update_everywhere(&id, &json!({"filePath": path, "format": format}));
            events::main_empty("library:changed");
            Ok(())
        }
        .await;
        if let Err(e) = result {
            report_app_error("Çevrimdışı şarkı onarma", &e.to_string());
        }
    }
    OFFLINE_REPAIRING.store(false, Ordering::SeqCst);
    offline_status().await
}

// ---- Tanılama ---------------------------------------------------------------------------
pub async fn diagnostic_snapshot() -> J {
    json!({
        "app": {"version": crate::APP_VERSION, "packaged": !cfg!(debug_assertions), "executable": std::env::current_exe().ok(), "userData": paths::user_data(), "musicDir": paths::music_dir()},
        "runtime": crate::runtime_status(),
        "ytDlp": crate::ytdlp_update::status_payload(),
        "api": {"running": crate::api_server::is_running(), "port": crate::api_server::port()},
        "performance": {"memory": process_memory(), "metrics": metrics::snapshot()},
        "models": diagnostics::model_status(false).await,
        "errors": session_errors(),
    })
}

fn process_memory() -> J {
    let mut sys = sysinfo::System::new();
    let pid = sysinfo::get_current_pid().ok();
    if let Some(pid) = pid {
        sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
        if let Some(p) = sys.process(pid) {
            return json!({"rss": p.memory(), "virtual": p.virtual_memory()});
        }
    }
    J::Null
}

pub fn storage_usage_sync() -> J {
    let install = if cfg!(debug_assertions) { None } else { std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) };
    maintenance::scan_storage(&paths::music_dir(), &paths::user_data(), install.as_deref())
}

pub async fn cache_existing_covers() {
    let apply: Arc<dyn Fn(HashMap<String, J>) + Send + Sync> = Arc::new(|changes| {
        if library::replace_covers(&changes) > 0 {
            notify_library_changed();
        }
        if playlists::replace_covers(&changes) > 0 {
            notify_playlists_changed(json!({"action": "coversUpdated"}));
        }
    });
    covers::migrate_tracks(all_known_tracks(), apply).await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calistirilabilir_baslik_reddedilir() {
        assert!(check_audio_header(b"MZ\x90\x00").is_err());
        assert!(check_audio_header(&[0x7F, b'E', b'L', b'F', 1]).is_err());
        assert!(check_audio_header(b"#!/bin/sh\necho").is_err());
        assert!(check_audio_header(b"@ECHO off").is_err());
        assert!(check_audio_header(b"OggS\x00\x02").is_ok());
        assert!(check_audio_header(b"ID3\x04").is_ok());
    }

    #[test]
    fn dosya_adindan_baslik_ve_sanatci() {
        assert_eq!(split_file_title("Sezen Aksu - Yalan"), ("Yalan".to_string(), "Sezen Aksu".to_string()));
        assert_eq!(split_file_title("Yalan"), ("Yalan".to_string(), "Bilinmeyen Sanatçı".to_string()));
    }

    #[test]
    fn indirme_gorunumu_alanlari() {
        let view = safe_view(&json!({"id": "a", "url": "u", "kind": "track", "status": "running", "percent": 40, "speedText": "1MiB/s", "speed": 2.5, "etaText": null, "etaSeconds": 24, "createdAt": 5}));
        assert_eq!(view["speed"], "1MiB/s");
        assert_eq!(view["percentPerSecond"], 2.5);
        assert_eq!(view["eta"], 24);
        assert!(view["error"].is_null());
    }

    #[test]
    fn liste_anahtari_kimlik_oncelikli() {
        assert_eq!(import_key("p", &json!({"url": "u1", "title": "t"}), 0), "p:u1");
        let a = import_key("p", &json!({"title": "T", "artist": "A"}), 0);
        let b = import_key("p", &json!({"title": "T", "artist": "A"}), 1);
        assert_eq!(a, b);
    }
}
