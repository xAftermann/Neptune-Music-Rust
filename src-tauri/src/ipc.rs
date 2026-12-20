//! Arayüzden gelen tüm kanalların yönlendirmesi. Kanal adları eski preload ile birebir aynıdır.
use crate::core::*;
use crate::dialogs::{open_dir, open_file, open_files, save_file};
use crate::events;
use crate::maintenance::{self, safe_unlink, translation_cache};
use crate::misc::{backgrounds, capture_guard, diagnostics, metrics, updater, watched_folder};
use crate::records::{feedback_normalize, history, live_lyrics, lyric_edits, smart_rules, track_key, RECOMMENDATION_STORE, WATCH_STORE};
use crate::util::{arg, bounded_string, flag, http_url, merged, now_ms, opt_text, path_string, plain_object, text, truthy, valid_id, value_exists, J};
use crate::{ai_lyrics, library, lyrics, ml, paths, playlists, plugins, recommendations, settings, share_center, stats, toolkit, windows, ytdlp};
use anyhow::{anyhow, bail, Result};
use parking_lot::Mutex;
use regex::Regex;
use serde_json::json;
use std::path::Path;
use std::sync::LazyLock;

#[tauri::command]
pub async fn ipc_invoke(window: tauri::WebviewWindow, channel: String, args: Vec<J>) -> Result<J, String> {
    let label = window.label().to_string();
    let future = Box::pin(dispatch(&channel, args, &label));
    future.await.map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn ipc_send(window: tauri::WebviewWindow, channel: String, args: Vec<J>) -> Result<(), String> {
    let label = window.label().to_string();
    if let Err(e) = Box::pin(dispatch(&channel, args, &label)).await {
        log::warn!("[ipc] {channel}: {e}");
    }
    Ok(())
}

fn require_swiss_knife() -> Result<()> {
    if !settings::get_flag("swissKnife") {
        bail!("İsveç Çakısı ayarlardan etkinleştirilmemiş.");
    }
    Ok(())
}

fn exe_suggestion(input: &str, suffix: &str) -> String {
    let path = Path::new(input);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("cikti");
    path.parent().map(|p| path_string(&p.join(format!("{stem}{suffix}")))).unwrap_or_else(|| format!("{stem}{suffix}"))
}

async fn pick_io(in_name: &str, in_ext: &[&str], suffix: &str, out_name: &str, out_ext: &[&str]) -> Option<(String, String)> {
    let input = open_file(None, &[(in_name, in_ext)]).await?;
    let suggested = exe_suggestion(&input, suffix);
    let output = save_file(None, &suggested, &[(out_name, out_ext)]).await?;
    Some((input, output))
}

fn string_array(value: &J) -> Vec<String> {
    value.as_array().map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default()
}

/// Whisper klasörleri ve diğer model önbellekleri.
fn model_folder(key: &str) -> Option<&'static str> {
    Some(match key {
        "whisperBase" => "whisper-models",
        "whisperMedium" => "whisper-models-medium",
        "whisperLarge" => "whisper-models-large-v3",
        "translate" => "translate-models",
        "voiceIntent" => "voice-intent-models",
        "rhythm" => "rhythm-models",
        _ => return None,
    })
}

static RECOMMENDATIONS_CACHE: LazyLock<Mutex<Option<(i64, Vec<J>)>>> = LazyLock::new(|| Mutex::new(None));

fn recommendations_file() -> std::path::PathBuf {
    paths::user_data().join("recommendations-cache.json")
}

fn load_recommendation_cache() -> Option<(i64, Vec<J>)> {
    let mut guard = RECOMMENDATIONS_CACHE.lock();
    if guard.is_none() {
        if let Ok(bytes) = std::fs::read(recommendations_file()) {
            if let Ok(data) = serde_json::from_slice::<J>(&bytes) {
                if let Some(results) = data.get("results").and_then(J::as_array).filter(|r| !r.is_empty()) {
                    *guard = Some((data.get("savedAt").and_then(J::as_i64).unwrap_or(0), results.clone()));
                }
            }
        }
    }
    guard.clone()
}

fn save_recommendation_cache(results: Vec<J>) {
    let saved = now_ms();
    let body = json!({"savedAt": saved, "results": results});
    *RECOMMENDATIONS_CACHE.lock() = Some((saved, results));
    let _ = crate::util::atomic_write(&recommendations_file(), body.to_string().as_bytes());
}

async fn fresh_recommendations(exclude: &[String]) -> Result<Vec<J>> {
    let known = all_known_tracks();
    let candidates = recommendations::get_recommendations(&known, 60, exclude).await?;
    let feedback = RECOMMENDATION_STORE.lock().all();
    let mut filtered = crate::records::apply_feedback(candidates, &feedback);
    filtered.truncate(40);
    if !filtered.is_empty() {
        save_recommendation_cache(filtered.clone());
    }
    Ok(filtered)
}

const IMAGE_EXT: [&str; 5] = [".png", ".jpg", ".jpeg", ".webp", ".gif"];
const VIDEO_EXT: [&str; 3] = [".mp4", ".webm", ".mov"];

async fn optimize_background_video(source: &str, destination: &Path) -> Result<()> {
    let result = ytdlp::compress_and_cap_video(Path::new(source), ytdlp::MAX_VIDEO_BYTES, 1080).await?;
    if Path::new(&result) != destination {
        safe_unlink(&path_string(destination));
        std::fs::copy(&result, destination)?;
        safe_unlink(&result);
    }
    Ok(())
}

pub async fn migrate_existing_background_video() {
    let s = settings::get_all();
    let current = text(&s, "backgroundPath").to_string();
    if text(&s, "backgroundType") != "video" || flag(&s, "backgroundVideoOptimized") || !crate::util::file_exists(&current) {
        return;
    }
    let destination = paths::user_data().join("backgrounds").join("custom.mp4");
    match optimize_background_video(&current, &destination).await {
        Ok(()) => {
            if Path::new(&current) != destination {
                safe_unlink(&current);
            }
            settings::set_background(json!(destination), json!("video"));
            settings::update(&json!({"backgroundVideoOptimized": true}));
        }
        Err(e) => log::warn!("[background] mevcut video optimize edilemedi: {e}"),
    }
}

fn set_cover_image(source: &str, dest: &Path) -> Result<()> {
    if !windows::save_scaled_jpeg(source, dest, 800, 800)? {
        std::fs::copy(source, dest)?;
    }
    Ok(())
}

async fn set_custom_background() -> Result<J> {
    let Some(source) = open_file(Some("Arka plan için video veya fotoğraf seç"), &[("Video veya Fotoğraf", &["png", "jpg", "jpeg", "webp", "gif", "mp4", "webm", "mov"])]).await else { return Ok(J::Null) };
    let ext = crate::util::ext_of(&source).to_lowercase();
    let is_image = IMAGE_EXT.contains(&ext.as_str());
    if !is_image && !VIDEO_EXT.contains(&ext.as_str()) {
        bail!("Desteklenmeyen dosya türü.");
    }
    let dir = paths::user_data().join("backgrounds");
    std::fs::create_dir_all(&dir)?;
    let previous = settings::get("backgroundPath");
    let previous = previous.as_str().unwrap_or("");
    if is_image {
        let img = image::open(&source).map_err(|_| anyhow!("Görsel okunamadı."))?;
        let portrait = img.height() > img.width();
        let (max_w, max_h) = if portrait { (1080, 1920) } else { (1920, 1080) };
        let dest = dir.join(format!("custom-{}.jpg", now_ms()));
        windows::save_scaled_jpeg(&source, &dest, max_w, max_h)?;
        let updated = settings::set_background(json!(dest), json!("image"));
        if previous != path_string(&dest) {
            safe_unlink(previous);
        }
        return Ok(updated);
    }
    let dest = dir.join(format!("custom-{}.mp4", now_ms()));
    if let Err(e) = optimize_background_video(&source, &dest).await {
        safe_unlink(&path_string(&dest));
        bail!("Arka plan videosu optimize edilemedi: {e}");
    }
    settings::set_background(json!(dest), json!("video"));
    settings::update(&json!({"backgroundVideoOptimized": true}));
    if previous != path_string(&dest) {
        safe_unlink(previous);
    }
    Ok(settings::get_all())
}

fn bytes_arg(value: &J) -> Option<Vec<u8>> {
    use base64::Engine;
    let encoded = value.get("__neptuneBytes")?.as_str()?;
    base64::engine::general_purpose::STANDARD.decode(encoded).ok()
}

fn export_text_lyrics(title: &str, artist: &str, lines: &[J], ext: &str) -> String {
    if ext == "lrc" {
        let mut out = vec![format!("[ti:{title}]"), format!("[ar:{artist}]")];
        out.extend(lines.iter().map(|l| format!("[{}]{}", lyrics::format_lrc_timestamp(l.get("startMs").and_then(J::as_f64).unwrap_or(0.0)), text(l, "text"))));
        out.join("\n")
    } else {
        lines.iter().map(|l| text(l, "text")).collect::<Vec<_>>().join("\n")
    }
}

pub async fn dispatch(channel: &str, args: Vec<J>, label: &str) -> Result<J> {
    let a0 = arg(&args, 0);
    let a1 = arg(&args, 1);
    match channel {
        // ---- Kütüphane ve şarkılar
        "library:getAll" => Ok(library::get_all().into()),
        "library:addExisting" => {
            if opt_text(&a0, "id").is_some() && opt_text(&a0, "filePath").is_some() && !library::has(text(&a0, "id")) {
                library::add(a0.clone());
            }
            Ok(library::get_all().into())
        }
        "library:maintenanceScan" => {
            let tracks = library::get_all();
            Ok(json!({"missing": maintenance::missing(&tracks), "duplicates": maintenance::duplicate_groups(&tracks)}))
        }
        "library:updateMetadata" => {
            let id = text(&a0, "id").to_string();
            let mut patch = crate::util::pick(a0.get("patch").unwrap_or(&J::Null), &["title", "artist", "cover", "sourceUrl"]);
            let previous = all_known_tracks().into_iter().find(|t| text(t, "id") == id);
            if let Some(cover) = patch.get("cover") {
                if previous.as_ref().and_then(|p| p.get("cover")) != Some(cover) {
                    patch["coverRemote"] = J::Null;
                }
            }
            let updated = library::update(&id, &patch);
            playlists::update_track_in_all(&id, &patch);
            notify_library_changed();
            notify_playlists_changed(json!({"action": "trackUpdated", "trackId": id}));
            Ok(updated.unwrap_or(J::Null))
        }
        "library:mergeDuplicates" => {
            let keep_id = text(&a0, "keepId").to_string();
            let keeper = library::get_by_id(&keep_id).ok_or_else(|| anyhow!("Korunacak şarkı bulunamadı."))?;
            let quarantine = paths::music_dir().join(".duplicate-quarantine");
            std::fs::create_dir_all(&quarantine)?;
            let mut removed = 0;
            for id in string_array(a0.get("removeIds").unwrap_or(&J::Null)) {
                let Some(track) = library::get_by_id(&id).filter(|_| id != keep_id) else { continue };
                for field in ["filePath", "filePath8D", "videoPath"] {
                    let file = text(&track, field);
                    if crate::util::file_exists(file) && file != text(&keeper, "filePath") {
                        let _ = std::fs::rename(file, quarantine.join(format!("{id}-{}", crate::util::basename(file))));
                    }
                }
                library::remove(&id);
                playlists::remove_track_from_all(&id);
                removed += 1;
            }
            if removed > 0 {
                notify_library_changed();
                notify_playlists_changed(json!({"action": "duplicateMerged"}));
            }
            Ok(json!({"keeper": library::get_by_id(&keep_id), "removed": removed, "quarantine": quarantine}))
        }
        "library:relinkFolder" => {
            let Some(folder) = open_dir(Some("Taşınan müzik klasörünü seç")).await else { return Ok(json!({"changed": 0})) };
            let index = maintenance::build_relink_index(Path::new(&folder));
            let mut changed = 0;
            for track in maintenance::missing(&library::get_all()) {
                if let Some(candidate) = maintenance::find_relink_candidate(&track, &index) {
                    library::update(text(&track, "id"), &json!({"filePath": candidate}));
                    changed += 1;
                }
            }
            if changed > 0 {
                events::main_empty("library:changed");
            }
            Ok(json!({"changed": changed}))
        }
        "library:watchedFolderGet" => Ok(watched_folder::get_directory().map(|d| json!(d)).unwrap_or_else(|| WATCH_STORE.lock().get_or_null("directory"))),
        "library:watchedFolderChoose" => {
            let Some(folder) = open_dir(None).await else { return Ok(watched_folder::get_directory().map(|d| json!(d)).unwrap_or(J::Null)) };
            let music = paths::music_dir();
            let chosen = Path::new(&folder);
            if chosen == music || chosen.starts_with(&music) {
                bail!("Uygulamanın müzik klasörü izlenemez; kopyalama döngüsü oluşur.");
            }
            watched_folder::start(&folder)?;
            WATCH_STORE.lock().set("directory", json!(folder));
            Ok(json!(folder))
        }
        "library:watchedFolderStop" => {
            watched_folder::stop();
            WATCH_STORE.lock().set("directory", J::Null);
            Ok(json!(true))
        }
        "libraryDoctor:scan" => {
            let tracks = library::get_all();
            let report = tokio::task::spawn_blocking(move || maintenance::scan_library_health(&tracks)).await?;
            settings::update(&json!({"libraryDoctorLastScan": now_ms()}));
            Ok(report)
        }
        "track:qualityInfo" => {
            let track = find_track_anywhere(&valid_id(&a0, "Kimlik")?).filter(|t| value_exists(t, "filePath")).ok_or_else(|| anyhow!("Ses dosyası bulunamadı."))?;
            ytdlp::inspect_audio(text(&track, "filePath"), &track).await
        }
        "track:add" => {
            let url = http_url(&a0, "Şarkı URL’si")?;
            add_url_with_task(url).await
        }
        "tracks:addBatch" => add_batch(string_array(&a0)).await,
        "track:addBySearch" => {
            let title = bounded_string(a0.get("title").unwrap_or(&J::Null), "Şarkı adı", 1, 300)?;
            let artist_raw = a0.get("artist").filter(|a| truthy(a)).cloned().unwrap_or(json!("Bilinmeyen Sanatçı"));
            let artist = bounded_string(&artist_raw, "Sanatçı", 1, 200)?;
            let progress: ytdlp::Progress = std::sync::Arc::new(|percent, _| events::main("download:progress", json!({"percent": percent})));
            add_track_by_title_artist(&title, &artist, Some(progress)).await.inspect_err(|e| report_app_error("Şarkı arama/indirme", &e.to_string()))
        }
        "track:streamRecommendation" => stream_recommendation(&a0).await,
        "track:ensureVideo" => ensure_track_video(a0.as_str().unwrap_or("")).await,
        "track:make8D" => {
            let id = a0.as_str().unwrap_or("");
            let track = find_track_anywhere(id).ok_or_else(|| anyhow!("Şarkı bulunamadı."))?;
            if value_exists(&track, "filePath8D") {
                return Ok(track);
            }
            let file = text(&track, "filePath");
            let raw_ext = crate::util::ext_of(file);
            let ext = if raw_ext.is_empty() { "mp3".to_string() } else { raw_ext[1..].to_string() };
            let output = format!("{}_8d.{ext}", &file[..file.len() - raw_ext.len()]);
            ytdlp::generate_8d(file, &output, &ext, text(&settings::get_all(), "eightDStyle")).await?;
            crate::records::update_everywhere(id, &json!({"filePath8D": output}));
            Ok(merged(&track, &json!({"filePath8D": output})))
        }
        "track:remove" => {
            remove_track_completely(a0.as_str().unwrap_or(""));
            Ok(json!(true))
        }
        "track:fastCheckExists" => Ok(json!(maintenance::verify_file_exists_fast(a0.as_str().unwrap_or("")))),
        "track:verifyNext" => Ok(maintenance::verify_next_track(&a0, truthy(&a1))),
        "track:notifyDeletedTrack" => {
            if let Some(path) = a1.as_str() {
                maintenance::invalidate_verify(path);
            }
            match a0.as_str().filter(|i| !i.is_empty()) {
                Some(id) => Ok(handle_missing_track(id, true)),
                None => Ok(json!({"status": "unknown"})),
            }
        }
        "track:locateMissing" => {
            let id = valid_id(&a0, "Kimlik")?;
            Ok(handle_missing_track(&id, false))
        }
        "track:prepareCompatible" => {
            let track = find_track_anywhere(&valid_id(&a0, "Kimlik")?).filter(|t| value_exists(t, "filePath")).ok_or_else(|| anyhow!("Oynatma dosyası bulunamadı."))?;
            let cache = paths::music_dir().join(".playback-cache");
            std::fs::create_dir_all(&cache)?;
            let destination = cache.join(format!("{}.m4a", text(&track, "id")));
            if destination.exists() {
                return Ok(json!(destination));
            }
            let temp = cache.join(format!("{}.m4a.tmp", text(&track, "id")));
            let _ = std::fs::remove_file(&temp);
            let temp_text = path_string(&temp);
            ytdlp::ffmpeg_run(&["-hide_banner", "-loglevel", "error", "-y", "-i", text(&track, "filePath"), "-vn", "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart", "-f", "mp4", &temp_text]).await?;
            std::fs::rename(&temp, &destination)?;
            Ok(json!(destination))
        }
        "track:cleanTitle" => Ok(a0.as_str().map(|t| json!(maintenance::clean_track_title(t))).unwrap_or(a0.clone())),
        "track:toggleFavorite" => set_track_favorite(a0.as_str().unwrap_or(""), None).ok_or_else(|| anyhow!("Şarkı bulunamadı.")),
        "track:getWaveform" => {
            let id = a0.as_str().unwrap_or("");
            let track = find_track_anywhere(id).ok_or_else(|| anyhow!("Şarkı bulunamadı."))?;
            if track.get("waveform").map(truthy).unwrap_or(false) {
                return Ok(track["waveform"].clone());
            }
            let waveform = ytdlp::compute_waveform(text(&track, "filePath")).await?;
            crate::records::update_everywhere(id, &json!({"waveform": waveform}));
            Ok(waveform)
        }
        "track:addLocalFiles" => Ok(add_local_files(string_array(&a0)).await),
        "track:chooseLocalFiles" => {
            let files = open_files(Some("Açılacak Ses Dosyalarını Seç"), &[
                ("Desteklenen Ses Dosyaları (*.mp3, *.ogg, *.wav, *.flac, *.m4a, *.aac, *.opus, *.wma, *.webm)", &["mp3", "ogg", "wav", "flac", "m4a", "aac", "opus", "wma", "webm"]),
                ("MP3 Ses (*.mp3)", &["mp3"]), ("OGG Vorbis Ses (*.ogg)", &["ogg"]), ("WAV Ses (*.wav)", &["wav"]), ("FLAC Kayıpsız Ses (*.flac)", &["flac"]), ("M4A / AAC Ses (*.m4a, *.aac)", &["m4a", "aac"]), ("Opus Ses (*.opus)", &["opus"]),
            ]).await;
            if files.is_empty() {
                return Ok(json!([]));
            }
            Ok(add_local_files(files).await)
        }
        "track:write-tags" => {
            let id = text(&a0, "trackId").to_string();
            let tags = a0.get("tags").cloned().unwrap_or(J::Null);
            let result = library::update_track_tags(&id, &tags).await;
            if truthy(&tags) {
                playlists::update_track_in_all(&id, &tags);
            }
            notify_library_changed();
            notify_playlists_changed(json!({"action": "trackUpdated", "trackId": id}));
            Ok(result.unwrap_or(J::Null))
        }
        "toolkit:splitStems" => crate::stems::split_for_track(&a0).await,
        "stats:getWrapped" => Ok(stats::generate_wrapped(&library::get_all(), settings::get("audioFxMode").as_str())),
        "stats:get" => Ok(resolved_stats()),
        "stats:yearSummary" => Ok(resolved_year_summary(stats_year(&a0)?)),
        "stats:export" => {
            let format = opt_text(&a0, "format").unwrap_or_else(|| "csv".into());
            let kind = opt_text(&a0, "kind").unwrap_or_else(|| "days".into());
            let (content, name) = export_stats(&format, &kind, stats_year(&a0)?)?;
            let filter: (&str, &[&str]) = if format == "csv" { ("CSV", &["csv"]) } else { ("JSON", &["json"]) };
            let Some(path) = save_file(Some("Dinleme İstatistiklerini Kaydet"), &name, &[filter]).await else { return Ok(J::Null) };
            std::fs::write(&path, content.as_bytes())?;
            Ok(json!(path))
        }
        "stats:recordChunk" => {
            stats::record_chunk(&a0);
            Ok(J::Null)
        }
        "stats:recordSongStart" => {
            stats::record_song_start();
            Ok(J::Null)
        }
        "mediaSandbox:validate" => Ok(crate::misc::validate_media_url(&a0)),
        "mediaSandbox:getMetrics" => Ok(crate::misc::sandbox_metrics()),
        // ---- Çevrimdışı arşiv
        "offline:getStatus" => Ok(offline_status().await),
        "offline:setPinned" => {
            let id = valid_id(&a0, "Kimlik")?;
            if playlists::get_by_id(&id).is_none() {
                bail!("Çalma listesi bulunamadı.");
            }
            let mut store = crate::records::OFFLINE_STORE.lock();
            let mut ids: Vec<String> = store.array("pinnedIds").iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
            ids.retain(|i| *i != id);
            if truthy(&a1) {
                ids.push(id);
            }
            store.set("pinnedIds", json!(ids));
            Ok(json!(ids))
        }
        "offline:setOptions" => {
            let mut store = crate::records::OFFLINE_STORE.lock();
            if let Some(cap) = a0.get("capGb").and_then(J::as_f64).filter(|c| (1.0..=500.0).contains(c)) {
                store.set("capGb", json!(cap));
            }
            if let Some(auto) = a0.get("autoRepair").and_then(J::as_bool) {
                store.set("autoRepair", json!(auto));
            }
            Ok(store.all())
        }
        "offline:repair" => Ok(repair_offline_archive().await),
        "playbackSpeed:getTrack" => Ok(settings::get_track_playback_rate(a0.as_str().unwrap_or(""))),
        "playbackSpeed:setTrack" => Ok(settings::set_track_playback_rate(text(&a0, "trackId"), a0.get("rate").and_then(J::as_f64).unwrap_or(f64::NAN))),
        "playbackSpeed:recommend" => Ok(crate::util::num(settings::recommend_track_playback_rate(&a0, &library::get_all()))),
        // ---- Tanılama ve AI
        "diagnostics:get" => Ok(diagnostic_snapshot().await),
        "diagnostics:export" => {
            let Some(path) = save_file(None, &format!("NeptuneMusic-diagnostics-{}.json", now_ms()), &[("JSON", &["json"])]).await else { return Ok(json!(false)) };
            std::fs::write(&path, diagnostics::redact(&diagnostic_snapshot().await))?;
            Ok(json!(true))
        }
        "ai:preload" => {
            let s = settings::get_all();
            let (requested, model) = if a0.is_array() { (string_array(&a0), text(&s, "aiModel").to_string()) } else { (a0.get("models").filter(|m| m.is_array()).map(string_array).unwrap_or_else(|| vec!["whisper".into(), "translate".into(), "voiceIntent".into()]), opt_text(&a0, "modelName").unwrap_or_else(|| text(&s, "aiModel").to_string())) };
            let model = if model.is_empty() { "base".to_string() } else { model };
            events::main("ai:modelProgress", json!({"status": "downloading", "models": requested}));
            match ml::preload_models(&requested, &model).await {
                Ok(result) => {
                    ml::shutdown_worker();
                    events::main("ai:modelProgress", json!({"status": "ready", "models": requested, "modelName": model}));
                    Ok(result)
                }
                Err(e) => {
                    ml::shutdown_worker();
                    events::main("ai:modelProgress", json!({"status": "error", "error": e.to_string(), "models": requested}));
                    Err(e)
                }
            }
        }
        "ai:deleteModel" => {
            let folder = model_folder(a0.as_str().unwrap_or("")).ok_or_else(|| anyhow!("Bilinmeyen model."))?;
            ml::shutdown_worker();
            let target = paths::user_data().join(folder);
            if target.exists() {
                std::fs::remove_dir_all(&target)?;
            }
            diagnostics::invalidate();
            Ok(diagnostics::model_status(false).await)
        }
        "gpu:list" => Ok(tokio::task::spawn_blocking(|| crate::gpu::detect_gpus(true)).await?.into()),
        "gpu:getChoice" => {
            let s = settings::get_all();
            Ok(json!({"deviceId": s.get("aiGpuDeviceId"), "name": s.get("aiGpuName"), "chosen": s.get("aiGpuChosen"), "device": s.get("aiDevice")}))
        }
        "gpu:setChoice" => {
            let device = a0.get("deviceId").cloned().unwrap_or(J::Null);
            let is_cpu = device == json!(-1);
            let name = opt_text(&a0, "name").unwrap_or_else(|| if is_cpu { "İşlemci (CPU Modu)".to_string() } else { "DirectML GPU".to_string() });
            let updated = apply_settings_patch(&json!({"aiGpuDeviceId": device, "aiGpuName": name, "aiGpuChosen": true, "aiDevice": if is_cpu { "cpu" } else { "gpu" }}));
            events::main("settings:changed", updated.clone());
            Ok(updated)
        }
        "theme:export" => {
            let Some(path) = save_file(None, "NeptuneMusic-theme.json", &[("Tema", &["json"])]).await else { return Ok(json!(false)) };
            let keys = ["accentColor", "toolkitIconColor", "titleBarColor", "sidebarColor", "sidebarOpacity", "sidebarWidth", "sidebarFontSize", "playerBarColor", "playerBarOpacity", "playerBarVisible", "lyricsPanelOpacity", "themePreset"];
            std::fs::write(&path, serde_json::to_string_pretty(&crate::util::pick(&settings::get_all(), &keys))?)?;
            Ok(json!(true))
        }
        "theme:import" => {
            let Some(path) = open_file(None, &[("Tema", &["json"])]).await else { return Ok(J::Null) };
            let patch: J = serde_json::from_slice(&std::fs::read(&path)?)?;
            let updated = apply_settings_patch(&patch);
            events::main("settings:changed", updated.clone());
            Ok(updated)
        }
        // ---- İndirmeler ve hatalar
        "downloads:get" => Ok(download_snapshot()),
        "downloads:pause" => pause_download(&a0),
        "downloads:cancel" => cancel_download(&a0),
        "downloads:retry" => retry_download(&a0).await,
        "storage:getUsage" => Ok(tokio::task::spawn_blocking(storage_usage_sync).await?),
        "errors:getSession" => Ok(session_errors()),
        "errors:clear" => {
            clear_session_errors();
            Ok(json!(true))
        }
        "errors:renderer" => {
            let message = a0.as_str().unwrap_or("Bilinmeyen renderer hatası");
            report_app_error("Arayüz", &message.chars().take(2000).collect::<String>());
            Ok(J::Null)
        }
        "metrics:renderer" => {
            static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^renderer\.[a-z0-9_.-]{1,80}$").unwrap());
            let name = text(&a0, "name");
            if let Some(value) = a0.get("value").and_then(J::as_f64).filter(|v| (0.0..=300000.0).contains(v) && NAME.is_match(name)) {
                metrics::observe(name, value);
            }
            Ok(J::Null)
        }
        // ---- Ayarlar
        "settings:get" => Ok(settings::get_all()),
        "settings:set" => Ok(apply_settings_patch(plain_object(&a0, "Ayarlar")?)),
        "settings:resetAppearance" => {
            safe_unlink(settings::get("backgroundPath").as_str().unwrap_or(""));
            Ok(settings::reset_appearance())
        }
        "background:setCustom" => set_custom_background().await,
        "background:reset" => {
            safe_unlink(settings::get("backgroundPath").as_str().unwrap_or(""));
            Ok(settings::reset_background())
        }
        "backgrounds:getStatus" => Ok(backgrounds::status_report()),
        "backgrounds:getVideoUrl" => Ok(json!(backgrounds::video_url(a0.as_str().unwrap_or("background.mp4")))),
        "backgrounds:getAllVideoUrls" => Ok(backgrounds::all_urls()),
        "backgrounds:syncNow" => Ok(backgrounds::sync_all().await),
        "backup:export" => {
            let name = format!("neptune-music-yedek-{}.zip", chrono::Utc::now().format("%Y-%m-%d"));
            let Some(path) = save_file(None, &name, &[("Neptune Music Tam Yedeği", &["zip"])]).await else { return Ok(J::Null) };
            let target = path.clone();
            tokio::task::spawn_blocking(move || toolkit::write_backup_archive(&target)).await??;
            Ok(json!(path))
        }
        "backup:import" => {
            let Some(path) = open_file(None, &[("Neptune Music Yedek", &["zip", "json"])]).await else { return Ok(J::Null) };
            if crate::util::ext_of(&path).eq_ignore_ascii_case(".zip") {
                let source = path.clone();
                tokio::task::spawn_blocking(move || toolkit::restore_backup_archive(&source)).await??;
            } else {
                if std::fs::metadata(&path)?.len() > 64 * 1024 * 1024 {
                    bail!("JSON yedek dosyası 64 MB sınırını aşıyor.");
                }
                toolkit::restore_backup(&serde_json::from_slice(&std::fs::read(&path)?).map_err(|e| anyhow!("invalid json: {e}"))?)?;
            }
            windows::relaunch();
            Ok(json!(true))
        }
        // ---- Pencere
        "window:minimize" => {
            windows::main_minimize();
            Ok(J::Null)
        }
        "window:maximizeToggle" => {
            if label == events::MAIN {
                windows::main_toggle_maximize();
            }
            Ok(J::Null)
        }
        "window:startDragging" => {
            windows::start_dragging(label);
            Ok(J::Null)
        }
        "window:close" => {
            if let Some(win) = events::window(events::MAIN) {
                let _ = win.close();
            }
            Ok(J::Null)
        }
        "window:getOcclusionState" => Ok(windows::get_occlusion_state()),
        "window:ready" => {
            if label == events::MAIN {
                windows::main_ready();
            }
            Ok(J::Null)
        }
        "app:quit" => {
            windows::quit_app();
            Ok(J::Null)
        }
        "app:getVersion" => Ok(json!(crate::APP_VERSION)),
        "miniPlayer:open" => Ok(json!(windows::toggle_mini_player())),
        "miniPlayer:close" => {
            windows::close_mini_player();
            Ok(J::Null)
        }
        "miniPlayer:control" => {
            if let Some(action) = a0.as_str().filter(|a| ["playPause", "next", "prev", "volumeUp", "volumeDown", "shuffle", "repeat"].contains(a)) {
                events::main_empty(&format!("tray:{action}"));
            }
            Ok(J::Null)
        }
        "shell:openMusicFolder" => {
            windows::shell_execute(&path_string(&paths::music_dir()));
            Ok(json!(""))
        }
        "shell:openDiscordInvite" => {
            windows::open_external("https://discord.gg/6dAdB9UCun");
            Ok(J::Null)
        }
        "shell:openExternal" => {
            windows::open_external(a0.as_str().unwrap_or(""));
            Ok(J::Null)
        }
        "captureGuard:getState" => Ok(capture_guard::get_state()),
        "captureGuard:setHidden" => Ok(capture_guard::set_hidden(truthy(&a0), true)),
        "captureGuard:scanNow" => Ok(capture_guard::scan_now().await),
        // ---- Öneri ve arama
        "recommendations:get" => {
            let exclude = string_array(&a0);
            if exclude.is_empty() {
                if let Some((saved, cached)) = load_recommendation_cache() {
                    if now_ms() - saved < 30 * 60 * 1000 {
                        tauri::async_runtime::spawn(async {
                            let _ = fresh_recommendations(&[]).await;
                        });
                        return Ok(cached.into());
                    }
                }
            }
            Ok(fresh_recommendations(&exclude).await?.into())
        }
        "recommendations:feedback" => {
            let track = json!({"title": bounded_string(a0.get("title").unwrap_or(&J::Null), "Şarkı adı", 1, 300)?, "artist": bounded_string(a0.get("artist").unwrap_or(&J::Null), "Sanatçı", 1, 200)?});
            let mut store = RECOMMENDATION_STORE.lock();
            let (key, value, limit) = match text(&a0, "action") {
                "block" => ("blocked", track_key(&track), 500),
                "reduceArtist" => ("reducedArtists", feedback_normalize(text(&track, "artist")), 100),
                _ => bail!("Bilinmeyen öneri tercihi."),
            };
            let mut list: Vec<String> = store.array(key).iter().filter_map(|v| v.as_str().map(str::to_string)).collect();
            if !list.contains(&value) {
                list.push(value);
            }
            let start = list.len().saturating_sub(limit);
            store.set(key, json!(list[start..]));
            Ok(json!(true))
        }
        "sounds:discover" => Ok(recommendations::discover_sounds(a0.as_str().unwrap_or(""), &all_known_tracks(), 24).await.into()),
        "search:all" => Ok(recommendations::search_all(a0.as_str().unwrap_or(""), &all_known_tracks(), 18).await),
        "radio:get" => Ok(recommendations::get_song_radio(&a0, &all_known_tracks(), 15).await.into()),
        // ---- Discord
        "discord:now-playing" => {
            now_playing(a0);
            Ok(J::Null)
        }
        "discord:progress" => {
            progress(&a0);
            Ok(J::Null)
        }
        "discord:cleared" => {
            cleared();
            Ok(J::Null)
        }
        "discordAuth:getProfile" | "discordAuth:loginOAuth" | "discordAuth:getOAuthInfo" | "discordAuth:openInvite" | "discordAuth:loginRpc" | "discordAuth:logout" | "discordAuth:updateCustomBio" | "discordAuth:updateCustomStatus" | "discordAuth:updateCustomPronouns" => crate::discord_auth::dispatch(channel, &a0).await,
        // ---- Çalma listeleri
        "playlists:getAll" => Ok(playlists::get_all().into()),
        "playlists:create" => {
            let playlist = playlists::create(a0.as_str().unwrap_or(""), None);
            std::fs::create_dir_all(paths::playlists_music_dir().join(text(&playlist, "folder")))?;
            notify_playlists_changed(json!({"action": "create", "playlistId": playlist.get("id")}));
            Ok(playlist)
        }
        "playlists:rename" => {
            let renamed = playlists::rename(text(&a0, "id"), text(&a0, "name"));
            notify_playlists_changed(json!({"action": "rename", "playlistId": a0.get("id")}));
            Ok(renamed.unwrap_or(J::Null))
        }
        "playlists:remove" => {
            let removed = remove_playlist_completely(a0.as_str().unwrap_or("")).await?;
            notify_playlists_changed(json!({"action": "remove", "playlistId": a0}));
            Ok(json!(removed))
        }
        "playlists:addTrack" => {
            // Arayüzün bazı yerleri şarkı nesnesi yerine yalnızca kimliğini gönderir.
            let track = match a0.get("track") {
                Some(J::String(track_id)) => find_track_anywhere(track_id).ok_or_else(|| anyhow!("Şarkı bulunamadı."))?,
                Some(t) => t.clone(),
                None => J::Null,
            };
            let updated = playlists::add_track(text(&a0, "id"), &track);
            notify_playlists_changed(json!({"action": "addTrack", "playlistId": a0.get("id")}));
            Ok(updated.unwrap_or(J::Null))
        }
        "playlists:removeTrack" => {
            let updated = playlists::remove_track(text(&a0, "id"), text(&a0, "trackId"));
            notify_playlists_changed(json!({"action": "removeTrack", "playlistId": a0.get("id")}));
            Ok(updated.unwrap_or(J::Null))
        }
        "playlists:reorder" => {
            let updated = playlists::reorder_tracks(text(&a0, "id"), a0.get("trackIds").unwrap_or(&J::Null));
            notify_playlists_changed(json!({"action": "reorder", "playlistId": a0.get("id")}));
            Ok(updated.unwrap_or(J::Null))
        }
        "playlists:setCover" => {
            let Some(source) = open_file(Some("Kapak resmi seç"), &[("Resimler", &["png", "jpg", "jpeg", "webp", "gif"])]).await else { return Ok(J::Null) };
            let id = a0.as_str().unwrap_or("");
            let dir = paths::user_data().join("playlist-covers");
            std::fs::create_dir_all(&dir)?;
            if let Some(existing) = playlists::get_by_id(id) {
                safe_unlink(text(&existing, "cover"));
            }
            let dest = dir.join(format!("{id}.jpg"));
            set_cover_image(&source, &dest)?;
            let updated = playlists::set_cover(id, &path_string(&dest));
            notify_playlists_changed(json!({"action": "setCover", "playlistId": id}));
            Ok(updated.unwrap_or(J::Null))
        }
        "playlists:importFromSpotify" => import_spotify_playlist(a0.as_str().unwrap_or(""), None, None).await,
        "playlists:searchYoutube" => ytdlp::search_youtube_playlists(a0.as_str().unwrap_or(""), 20).await,
        "playlists:importFromYoutube" => import_youtube_playlist(a0.as_str().unwrap_or(""), None, None).await,
        "playlists:syncPreview" => {
            let (playlist, remote, p) = get_sync_preview(&a0).await?;
            Ok(json!({"id": playlist.get("id"), "name": remote.get("name"), "added": p.added, "removed": p.removed.iter().map(|t| crate::util::pick(t, &["id", "title", "artist"])).collect::<Vec<_>>(), "unchanged": p.unchanged}))
        }
        "playlists:linkSource" => {
            let source = maintenance::parse_playlist_source(&a1)?;
            let id = valid_id(&a0, "Kimlik")?;
            let playlist = playlists::set_import_source(&id, &source).ok_or_else(|| anyhow!("Çalma listesi bulunamadı."))?;
            notify_playlists_changed(json!({"action": "linkSource", "playlistId": id}));
            Ok(playlist)
        }
        "playlists:syncApply" => apply_sync(&a0, &if a1.is_null() { json!([]) } else { a1 }).await,
        "playlist:export-m3u8" => Ok(json!(playlists::export_to_m3u8(text(&a0, "playlistId"), text(&a0, "targetFilePath"))?)),
        "playlist:import-m3u8" => {
            let imported = playlists::import_from_m3u8(text(&a0, "filePathOrContent"), a0.get("playlistName").and_then(J::as_str));
            notify_playlists_changed(json!({"action": "importM3U8", "playlistId": imported.as_ref().and_then(|p| p.get("id"))}));
            Ok(imported.unwrap_or(J::Null))
        }
        "smartPlaylists:get" => Ok(compute_smart_playlists()),
        "smartPlaylists:saveRule" => Ok(smart_rules::save(&a0)),
        "smartPlaylists:removeRule" => {
            smart_rules::remove(a0.as_str().unwrap_or(""));
            Ok(J::Null)
        }
        // ---- Paylaşım Merkezi
        "shareCenter:generateCode" => {
            let playlist = playlists::get_by_id(&valid_id(&a0, "Kimlik")?).ok_or_else(|| anyhow!("Çalma listesi bulunamadı."))?;
            let options = json!({"author": share_author(&a1), "description": text(&a1, "description"), "genre": text(&a1, "genre"), "tags": a1.get("tags").cloned().unwrap_or(json!([]))});
            Ok(json!(share_center::generate_share_code(&playlist, &options)?))
        }
        "shareCenter:generateTrackCode" => {
            let info = last_now_playing();
            let track = if let Some(id) = a0.as_str() {
                all_known_tracks().into_iter().find(|t| text(t, "id") == id).or_else(|| info.get("track").filter(|t| text(t, "id") == id).cloned())
            } else if truthy(&a0) {
                Some(a0.clone())
            } else {
                info.get("track").filter(|t| truthy(t)).cloned()
            };
            let track = track.filter(J::is_object).ok_or_else(|| anyhow!("Paylaşılacak geçerli şarkı bulunamadı."))?;
            let genre = opt_text(&a1, "genre").unwrap_or_else(|| text(&track, "genre").to_string());
            Ok(json!(share_center::generate_track_share_code(&track, &json!({"author": share_author(&a1), "description": text(&a1, "description"), "genre": genre}))?))
        }
        "shareCenter:parseCode" => share_center::validate_and_parse(&a0),
        "shareCenter:importCode" => import_share_code(&a0, &a1).await,
        "shareCenter:formatSocial" => {
            let parsed = share_center::validate_and_parse(&a0)?;
            Ok(json!(share_center::format_social_template(&parsed, a0.as_str().unwrap_or(""))))
        }
        "shareCenter:exportFile" => {
            let parsed = share_center::validate_and_parse(&a0)?;
            let name = format!("{}.neptuneplay", crate::util::sanitize_filename(&opt_text(&parsed, "title").unwrap_or_else(|| "Paylasim".into())).replace('%', "_"));
            let default = path_string(&paths::downloads_dir().join(name));
            let Some(path) = save_file(Some("Neptune Paylaşım Dosyasını Kaydet"), &default, &[("Neptune Play Dosyası (*.neptuneplay)", &["neptuneplay"]), ("JSON Dosyası (*.json)", &["json"])]).await else { return Ok(json!({"canceled": true})) };
            std::fs::write(&path, share_center::export_share_file(a0.as_str().unwrap_or(""))?)?;
            Ok(json!({"success": true, "filePath": path}))
        }
        "shareCenter:importFileDialog" => {
            let Some(path) = open_file(Some("Neptune Paylaşım Dosyasını Seç"), &[("Neptune Paylaşım Dosyaları (*.neptuneplay, *.json, *.txt)", &["neptuneplay", "json", "txt"]), ("Tüm Dosyalar (*.*)", &["*"])]).await else { return Ok(json!({"canceled": true})) };
            let code = share_center::parse_share_file_content(&std::fs::read_to_string(&path)?)?;
            Ok(json!({"success": true, "code": code, "filePath": path}))
        }
        // ---- Geçmiş
        "history:get" => Ok(history_with_tracks()),
        "history:removeEntry" => {
            history::remove_entry(&valid_id(&a0, "Kimlik")?);
            Ok(json!(true))
        }
        "history:record" => {
            history::record(a0.as_str().unwrap_or(""));
            Ok(J::Null)
        }
        "history:getResumeState" => Ok(resume_state()),
        "history:setResumeState" => {
            history::set_resume_state(a0.get("trackId").unwrap_or(&J::Null), a0.get("positionSeconds").unwrap_or(&J::Null), a0.get("queueSource").unwrap_or(&J::Null), a0.get("playlistId").unwrap_or(&J::Null));
            Ok(J::Null)
        }
        // ---- Sözler
        "lyrics:get" => Ok(lyrics::get_lyrics_with_duration(text(&a0, "title"), text(&a0, "artist"), a0.get("duration").and_then(J::as_f64)).await),
        "lyrics:editorGet" => {
            let id = a0.as_str().unwrap_or("");
            if let Some(edited) = lyric_edits::get(id) {
                return Ok(edited);
            }
            let Some(track) = find_track_anywhere(id) else { return Ok(json!([])) };
            if let Some(cached) = live_lyrics::get(id) {
                return Ok(cached);
            }
            let found = lyrics::get_lyrics(text(&track, "title"), text(&track, "artist")).await;
            Ok(if truthy(&found) { found } else { json!([]) })
        }
        "lyrics:editorSave" => Ok(lyric_edits::save(text(&a0, "trackId"), a0.get("lines").unwrap_or(&J::Null))),
        "lyrics:editorShift" => Ok(lyric_edits::shift(text(&a0, "trackId"), a0.get("milliseconds").and_then(J::as_f64).unwrap_or(0.0))),
        "lyrics:set-offset" => Ok(json!(lyrics::set_offset(text(&a0, "trackId"), a0.get("offsetMs").and_then(J::as_f64).unwrap_or(0.0)))),
        "lyrics:get-offset" => Ok(json!(lyrics::get_offset(a0.as_str().unwrap_or("")))),
        "lyrics:reset-offset" => {
            lyrics::reset_offset(a0.as_str().unwrap_or(""));
            Ok(J::Null)
        }
        "lyrics:export-lrc" => {
            let metadata = a0.get("metadata").cloned().unwrap_or(J::Null);
            let mut dest = text(&a0, "targetPath").to_string();
            if dest.is_empty() {
                let safe = |key: &str, fallback: &str| crate::util::sanitize_filename(&opt_text(&metadata, key).unwrap_or_else(|| fallback.to_string()));
                let default = path_string(&paths::downloads_dir().join(format!("{} - {}.lrc", safe("artist", "Bilinmeyen"), safe("title", "Sözler"))));
                let Some(chosen) = save_file(Some("LRC Şarkı Sözü Dosyasını Kaydet"), &default, &[("LRC Şarkı Sözü (*.lrc)", &["lrc"])]).await else { return Ok(J::Null) };
                dest = chosen;
            }
            Ok(json!(lyrics::export_lrc_file(&dest, a0.get("lines").and_then(J::as_array).map(Vec::as_slice).unwrap_or(&[]), &metadata)?))
        }
        "lyrics:hasTranslation" => Ok(json!(translation_cache::has_translation(a0.as_str().unwrap_or("")))),
        "lyrics:deleteCache" => {
            let id = a0.as_str().unwrap_or("");
            if id.is_empty() {
                return Ok(json!(false));
            }
            lyrics::clear_cache();
            live_lyrics::remove(id);
            lyric_edits::remove(id);
            if let Some(track) = find_track_anywhere(id) {
                let file = text(&track, "filePath");
                if !file.is_empty() {
                    let base = Path::new(file).with_extension("");
                    let _ = std::fs::remove_file(format!("{}.lrc", base.display()));
                    let _ = std::fs::remove_file(format!("{}.txt", base.display()));
                }
            }
            Ok(json!(true))
        }
        "lyrics:forceFetch" => {
            lyrics::clear_cache();
            let id = text(&a0, "trackId");
            if !id.is_empty() {
                live_lyrics::remove(id);
                lyric_edits::remove(id);
            }
            Ok(lyrics::get_lyrics(text(&a0, "title"), text(&a0, "artist")).await)
        }
        "lyrics:retranscribe" => ai_lyrics::retranscribe(&a0).await,
        "lyrics:searchSong" => Ok(lyrics::search_by_lyrics(&bounded_string(&a0, "Söz araması", 1, 300)?).await.into()),
        "identify:fromSocialLink" => crate::ai_lyrics::identify_social_link(&http_url(&a0, "Sosyal medya URL’si")?).await,
        "lyrics:getOrTranscribe" => ai_lyrics::get_or_transcribe(&a0).await,
        "lyrics:getOrTranslate" => ai_lyrics::get_or_translate(&a0).await,
        "voice:recognizeCommand" => {
            let Some(buffer) = a0.get("buffer").and_then(bytes_arg).filter(|_| settings::get_flag("voiceCommands")) else { return Ok(json!({"text": "", "action": null})) };
            match ml::recognize_voice_command(buffer, a0.get("languageCode").and_then(J::as_str)).await {
                Ok(result) => Ok(result),
                Err(e) => {
                    log::warn!("[voice-command] tanıma hatası: {e}");
                    Ok(json!({"text": "", "action": null}))
                }
            }
        }
        "lyrics:exportFile" => {
            let Some(lines) = a0.get("lines").and_then(J::as_array).filter(|l| !l.is_empty()) else { return Ok(J::Null) };
            let ext = if text(&a0, "format") == "txt" { "txt" } else { "lrc" };
            let (title, artist) = (text(&a0, "title"), text(&a0, "artist"));
            let base = format!("{}{}", if artist.is_empty() { String::new() } else { format!("{artist} - ") }, if title.is_empty() { "sözler" } else { title });
            let suggested = format!("{}.{ext}", crate::util::sanitize_filename(&base));
            let Some(path) = save_file(None, &suggested, &[(if ext == "lrc" { "LRC" } else { "Metin" }, &[ext])]).await else { return Ok(J::Null) };
            std::fs::write(&path, export_text_lyrics(title, artist, lines, ext))?;
            Ok(json!(path))
        }
        // ---- İsveç Çakısı
        "toolkit:downloadMedia" => {
            require_swiss_knife()?;
            let url = http_url(&a0, "Medya URL’si")?;
            let Some(dir) = open_dir(None).await else { return Ok(J::Null) };
            let progress: ytdlp::Progress = std::sync::Arc::new(|percent, _| events::main("toolkit:progress", json!({"percent": percent})));
            toolkit::download_media(&url, a1.as_str().unwrap_or(""), &dir, Some(progress)).await?;
            Ok(json!(dir))
        }
        "toolkit:compressVideo" => {
            require_swiss_knife()?;
            let Some((input, output)) = pick_io("Video", &["mp4"], "-sikistirilmis.mp4", "Video", &["mp4"]).await else { return Ok(J::Null) };
            toolkit::compress_video(&input, &output).await?;
            Ok(json!(output))
        }
        "toolkit:videoToGif" => {
            require_swiss_knife()?;
            let Some((input, output)) = pick_io("Video", &["mp4", "webm", "mov", "mkv"], ".gif", "GIF", &["gif"]).await else { return Ok(J::Null) };
            let start = a0.get("startSeconds").and_then(J::as_f64).filter(|v| *v != 0.0).unwrap_or(0.0);
            let duration = a0.get("durationSeconds").and_then(J::as_f64).filter(|v| *v != 0.0).unwrap_or(3.0);
            toolkit::video_to_gif(&input, &output, start, duration).await?;
            Ok(json!(output))
        }
        "toolkit:convertAudio" => {
            require_swiss_knife()?;
            let target = a0.as_str().unwrap_or("mp3").to_string();
            let Some((input, output)) = pick_io("Ses", &["mp3", "ogg", "flac", "wav", "m4a", "opus", "aac"], &format!(".{target}"), "Ses", &[&target]).await else { return Ok(J::Null) };
            toolkit::convert_audio(&input, &output, &target).await?;
            Ok(json!(output))
        }
        "toolkit:mrpackToZip" => {
            require_swiss_knife()?;
            let Some((input, output)) = pick_io("Modrinth Modpack", &["mrpack"], ".zip", "Zip", &["zip"]).await else { return Ok(J::Null) };
            toolkit::mrpack_to_zip(&input, &output)?;
            Ok(json!(output))
        }
        "toolkit:compressImage" => {
            require_swiss_knife()?;
            let Some(input) = open_file(None, &[("Resim", &["jpg", "jpeg", "png", "webp"])]).await else { return Ok(J::Null) };
            let raw = crate::util::ext_of(&input);
            let ext = if raw.is_empty() { ".jpg".to_string() } else { raw };
            let suggested = exe_suggestion(&input, &format!("-sikistirilmis{ext}"));
            let Some(output) = save_file(None, &suggested, &[("Resim", &[&ext[1..]])]).await else { return Ok(J::Null) };
            toolkit::compress_image(&input, &output).await?;
            Ok(json!(output))
        }
        "toolkit:mergePdfs" => {
            require_swiss_knife()?;
            let inputs = open_files(None, &[("PDF", &["pdf"])]).await;
            if inputs.len() < 2 {
                return Ok(J::Null);
            }
            let Some(output) = save_file(None, "birlestirilmis.pdf", &[("PDF", &["pdf"])]).await else { return Ok(J::Null) };
            let target = output.clone();
            tokio::task::spawn_blocking(move || toolkit::merge_pdfs(&inputs, &target)).await??;
            Ok(json!(output))
        }
        "toolkit:compilePython" => {
            require_swiss_knife()?;
            let Some((input, output)) = pick_io("Python", &["py", "pyw"], ".exe", "Uygulama", &["exe"]).await else { return Ok(J::Null) };
            let progress = |line: String| events::main("toolkit:progress", json!({"line": line}));
            toolkit::compile_python(&input, &output, flag(&a0, "showConsole"), Some(&progress)).await?;
            Ok(json!(output))
        }
        "toolkit:compileBat" => {
            require_swiss_knife()?;
            let Some((input, output)) = pick_io("Batch", &["bat", "cmd"], ".exe", "Uygulama", &["exe"]).await else { return Ok(J::Null) };
            toolkit::compile_bat(&input, &output).await?;
            Ok(json!(output))
        }
        "toolkit:showInFolder" => {
            windows::show_in_folder(a0.as_str().unwrap_or(""));
            Ok(J::Null)
        }
        // ---- Eklentiler
        c if c.starts_with("plugins:") => plugins::dispatch(c, &a0).await,
        // ---- Dinleme kaydı (ListenBrainz, Last.fm)
        c if c.starts_with("scrobble:") => crate::scrobble::dispatch(c, &a0).await,
        c if c.starts_with("autoBackup:") => crate::auto_backup::dispatch(c, &a0).await,
        "startup:getReport" => Ok(crate::startup::report()),
        // ---- Yerel API
        "api:getStatus" => Ok(json!({"running": crate::api_server::is_running(), "port": crate::api_server::port(), "token": settings::get("localApiToken")})),
        "api:regenerateToken" => Ok(json!(settings::regenerate_api_token())),
        "api:queryResult" => {
            crate::api_server::resolve_query(&a0);
            Ok(J::Null)
        }
        // ---- Güncelleyici
        "updater:check" => Ok(updater::check(flag(&a0, "force")).await),
        "updater:download" => updater::download().await,
        "updater:install" => updater::quit_and_install(),
        "updater:getStatus" => Ok(updater::status_payload(json!({}))),
        "ytdlp:getStatus" => Ok(crate::ytdlp_update::status_payload()),
        "ytdlp:check" => Ok(crate::ytdlp_update::check().await),
        // ---- Ritim Sahnesi
        "rhythm:getBeatmap" => ai_lyrics::get_beatmap(&a0, &a1).await,
        "rhythm:preloadModel" => {
            ml::preload_models(&["rhythm".to_string()], "base").await?;
            diagnostics::invalidate();
            Ok(diagnostics::model_status(true).await)
        }
        "rhythm:clearCache" => Ok(json!({"ok": crate::beatmap_cache::clear()})),
        other => {
            log::warn!("[ipc] bilinmeyen kanal: {other}");
            bail!("Bilinmeyen işlem: {other}")
        }
    }
}

fn share_author(options: &J) -> String {
    let auth = settings::get("discordAuth");
    opt_text(options, "author").or_else(|| opt_text(&auth, "globalName")).or_else(|| opt_text(&auth, "username")).unwrap_or_default()
}
