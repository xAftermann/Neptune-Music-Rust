//! Söz tanıma, çeviri, ritim haritası ve sosyal bağlantı tanıma akışları (main.js'ten taşındı).
use crate::core::find_track_anywhere;
use crate::events::{self, MAIN, OVERLAY};
use crate::lyrics_quality::{sanitize_transcribed_line, split_text_for_translation};
use crate::maintenance::translation_cache;
use crate::misc::diagnostics;
use crate::records::{live_lyrics, lyric_edits};
use crate::util::{flag, merged, opt_text, text, truthy, value_exists, J};
use crate::{beatmap_cache, covers, lyrics, ml, settings, spotify, ytdlp};
use anyhow::{anyhow, bail, Result};
use parking_lot::Mutex;
use regex::Regex;
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

const NLLB_LANGS: [&str; 20] = ["tr", "en", "de", "fr", "es", "it", "pt", "ru", "ja", "ko", "ar", "nl", "pl", "uk", "zh", "hi", "id", "sv", "el", "hu"];

pub fn is_nllb_language(code: &str) -> bool {
    NLLB_LANGS.contains(&code)
}

fn send_both(channel: &str, payload: &J) {
    events::send_to(MAIN, channel, payload);
    events::send_to(OVERLAY, channel, payload);
}

async fn transcribe(track_id: &str, file: &str, language: Option<String>, low_power: bool, model: String) -> Result<J> {
    let id = track_id.to_string();
    let progress: ml::OnProgress = Arc::new(move |partial| {
        let mut payload = merged(&json!({"trackId": id}), &partial);
        payload["done"] = json!(false);
        send_both("lyrics:partial", &payload);
    });
    let lines = ml::transcribe_file(file, language.as_deref(), json!({"lowPower": low_power, "modelName": model}), Some(progress)).await;
    ml::shutdown_worker();
    let lines = lines?;
    send_both("lyrics:partial", &json!({"trackId": track_id, "lines": lines, "progress": 100, "done": true}));
    if lines.as_array().map(|l| !l.is_empty()).unwrap_or(false) {
        live_lyrics::save(track_id, &lines);
    }
    Ok(lines)
}

pub async fn retranscribe(args: &J) -> Result<J> {
    let id = text(args, "trackId");
    let track = find_track_anywhere(id).filter(|t| !text(t, "filePath").is_empty()).ok_or_else(|| anyhow!("Şarkı ses dosyası bulunamadı."))?;
    lyrics::clear_cache();
    live_lyrics::remove(id);
    lyric_edits::remove(id);
    let s = settings::get_all();
    let model = opt_text(args, "modelName").or_else(|| opt_text(&s, "aiModel")).unwrap_or_else(|| "base".into());
    transcribe(id, text(&track, "filePath"), opt_text(&s, "language").or_else(|| Some("tr".into())), false, model).await
}

pub async fn get_or_transcribe(args: &J) -> Result<J> {
    let s = settings::get_all();
    if !flag(&s, "liveLyricsTranscription") {
        return Ok(J::Null);
    }
    let id = text(args, "trackId");
    if let Some(edited) = lyric_edits::get(id) {
        return Ok(edited);
    }
    if let Some(cached) = live_lyrics::get(id) {
        return Ok(cached);
    }
    let file = text(args, "filePath");
    if file.is_empty() || covers::is_remote(file) || !std::path::Path::new(file).exists() {
        log::warn!("[lyrics-transcribe] Ses dosyası yerel olarak hazır değil: {file}");
        return Ok(J::Null);
    }
    transcribe(id, file, opt_text(args, "languageCode"), flag(&s, "aiLowPower"), opt_text(&s, "aiModel").unwrap_or_else(|| "base".into())).await
}

async fn google_translate(source_text: &str, source: &str, target: &str) -> Result<String> {
    let mut chunks = Vec::new();
    for part in split_text_for_translation(source_text, 220) {
        let url = format!("https://translate.googleapis.com/translate_a/single?client=gtx&sl={source}&tl={target}&dt=t&q={}", crate::net::encode_component(&part));
        let response = crate::net::client().get(url).send().await?;
        if !response.status().is_success() {
            bail!("Google Çeviri HTTP {}", response.status().as_u16());
        }
        let data: J = response.json().await?;
        let joined: String = data.get(0).and_then(J::as_array).map(|list| list.iter().filter_map(|x| x.get(0).and_then(J::as_str)).collect()).unwrap_or_default();
        chunks.push(sanitize_transcribed_line(if joined.is_empty() { &part } else { &joined }));
    }
    Ok(chunks.join(" "))
}

pub async fn get_or_translate(args: &J) -> Result<J> {
    let track_id = text(args, "trackId").to_string();
    let Some(lines) = args.get("lines").and_then(J::as_array).filter(|l| !l.is_empty()) else { return Ok(J::Null) };
    if track_id.is_empty() {
        return Ok(J::Null);
    }
    let force = flag(args, "forceRetranslate");
    let track = find_track_anywhere(&track_id);
    let field = |key: &str| opt_text(args, key).or_else(|| track.as_ref().and_then(|t| opt_text(t, key)));
    let meta = json!({"title": field("title"), "artist": field("artist")});
    if !force {
        if let Some(existing) = translation_cache::latest(&track_id, &meta) {
            let saved = existing["lines"].as_array().map(Vec::len).unwrap_or(0);
            let diff = saved.abs_diff(lines.len());
            if diff <= 10 || diff as f64 / lines.len() as f64 <= 0.35 {
                return Ok(existing);
            }
        }
    }
    let s = settings::get_all();
    let requested_target = text(args, "targetLang").to_string();
    let explicit_target = requested_target != "auto" && is_nllb_language(&requested_target);
    let overlay = flag(&s, "lyricsOverlayEnabled") && flag(&s, "lyricsOverlayTranslate");
    if !(flag(&s, "bilingualLyrics") || overlay || explicit_target || force) {
        return Ok(J::Null);
    }
    if explicit_target && text(&s, "bilingualTargetLang") != requested_target {
        settings::update(&json!({"bilingualLyrics": true, "bilingualTargetLang": requested_target}));
    } else if force && !flag(&s, "bilingualLyrics") {
        settings::update(&json!({"bilingualLyrics": true}));
    }
    let result = translate_flow(args, lines, &s, &track_id, &requested_target, explicit_target, force, &meta).await;
    match result {
        Ok(v) => Ok(v),
        Err(e) => {
            log::warn!("[lyrics-translate] çeviri hatası: {e}");
            ml::shutdown_worker();
            Ok(J::Null)
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn translate_flow(args: &J, lines: &[J], s: &J, track_id: &str, requested_target: &str, explicit_target: bool, force: bool, meta: &J) -> Result<J> {
    let requested_source = text(args, "sourceLang");
    let configured_source = text(s, "bilingualSourceLang");
    let mut source = if requested_source != "auto" && is_nllb_language(requested_source) {
        Some(requested_source.to_string())
    } else if !configured_source.is_empty() && configured_source != "auto" {
        Some(configured_source.to_string())
    } else {
        None
    };
    if source.is_none() {
        let mut sample = String::new();
        for line in lines {
            if !sample.is_empty() {
                sample.push(' ');
            }
            sample.push_str(text(line, "text"));
            if sample.encode_utf16().count() >= 200 {
                break;
            }
        }
        source = detect_text_language(&sample);
    }
    let Some(source) = source else { return Ok(J::Null) };
    let configured_target = text(s, "bilingualTargetLang");
    let mut target = if explicit_target {
        Some(requested_target.to_string())
    } else if configured_target != "auto" && is_nllb_language(configured_target) {
        Some(configured_target.to_string())
    } else {
        None
    };
    if target.is_none() && source != "tr" {
        target = Some("tr".to_string());
    }
    let Some(target) = target.filter(|t| *t != source) else { return Ok(J::Null) };
    let requested_provider = text(args, "provider");
    let provider = if ["local", "google"].contains(&requested_provider) { requested_provider.to_string() } else { opt_text(s, "lyricsTranslationProvider").unwrap_or_else(|| "local".into()) };
    if force {
        translation_cache::clear_track(track_id, Some(&target));
    } else if let Some(cached) = translation_cache::get(track_id, &target, &provider, &source, lines) {
        return Ok(json!({"targetLang": target, "lines": cached}));
    }
    let mut translated: Vec<J> = Vec::new();
    let total = lines.len();
    for (index, batch) in lines.chunks(8).enumerate() {
        let start = index * 8;
        let part: Vec<J> = if provider == "google" {
            let mut out = Vec::new();
            for line in batch {
                out.push(json!(google_translate(text(line, "text"), &source, &target).await?));
            }
            out
        } else {
            let (id, tgt) = (track_id.to_string(), target.clone());
            let batch_len = batch.len();
            let progress: ml::OnProgress = Arc::new(move |p| {
                let inner = p.get("progress").and_then(J::as_f64).unwrap_or(0.0);
                let pct = (start as f64 / total as f64 * 100.0 + inner / 100.0 * (batch_len as f64 / total as f64 * 100.0)).round().min(99.0);
                send_both("lyrics:translationPartial", &json!({"trackId": id, "targetLang": tgt, "progress": pct, "done": false}));
            });
            ml::translate_lines(batch, &source, &target, Some(progress)).await?.as_array().cloned().unwrap_or_default()
        };
        translated.extend(part);
        let rendered: Vec<J> = lines.iter().take(translated.len()).enumerate().map(|(i, line)| merged(line, &json!({"translation": translated[i]}))).collect();
        let percent = ((translated.len() as f64 / total as f64 * 100.0).round()).min(100.0);
        send_both("lyrics:translationPartial", &json!({"trackId": track_id, "targetLang": target, "lines": rendered, "progress": percent, "done": start + 8 >= total}));
    }
    if !translated.is_empty() {
        translation_cache::save(track_id, &target, &translated, &provider, &source, lines, meta);
        if provider != "google" {
            ml::shutdown_worker();
        }
    }
    Ok(json!({"targetLang": target, "lines": translated}))
}

/// Metnin dilini algılar; eski franc tablosundaki dilleri döndürür.
pub fn detect_text_language(sample: &str) -> Option<String> {
    use whatlang::Lang::*;
    if sample.trim().chars().count() < 10 {
        return None;
    }
    let code = match whatlang::detect(sample)?.lang() {
        Tur => "tr",
        Eng => "en",
        Deu => "de",
        Fra => "fr",
        Spa => "es",
        Ita => "it",
        Por => "pt",
        Rus => "ru",
        Jpn => "ja",
        Kor => "ko",
        Ara => "ar",
        Nld => "nl",
        Pol => "pl",
        Ukr => "uk",
        Cmn => "zh",
        Hin => "hi",
        Ind => "id",
        Swe => "sv",
        Ell => "el",
        _ => return None,
    };
    Some(code.to_string())
}

// ---- Ritim haritası ------------------------------------------------------------------------
static IN_FLIGHT: LazyLock<tokio::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = LazyLock::new(Default::default);

pub async fn get_beatmap(raw_id: &J, options: &J) -> Result<J> {
    if !truthy(raw_id) {
        return Ok(J::Null);
    }
    let track_id = crate::util::valid_id(raw_id, "trackId")?;
    let use_ai = options.get("useAi").map(truthy).unwrap_or_else(|| settings::get_flag("beatStageAi"));
    let Some(track) = find_track_anywhere(&track_id).filter(|t| value_exists(t, "filePath")) else { return Ok(J::Null) };
    let file = text(&track, "filePath").to_string();
    if let Some(cached) = beatmap_cache::get(&track_id, &file, use_ai) {
        return Ok(cached);
    }
    let key = format!("{track_id}:{}", if use_ai { "ai" } else { "dsp" });
    let gate = IN_FLIGHT.lock().await.entry(key.clone()).or_default().clone();
    let _guard = gate.lock().await;
    if let Some(cached) = beatmap_cache::get(&track_id, &file, use_ai) {
        return Ok(cached);
    }
    let meta = json!({"title": text(&track, "title"), "artist": text(&track, "artist"), "genre": text(&track, "genre")});
    let result = ml::analyze_rhythm(&file, &meta, use_ai).await;
    IN_FLIGHT.lock().await.remove(&key);
    match result {
        Ok(beatmap) if truthy(&beatmap) => {
            beatmap_cache::save(&track_id, &file, &beatmap);
            if use_ai {
                diagnostics::invalidate();
            }
            events::main("rhythm:beatmapReady", json!({"trackId": track_id, "beatmap": beatmap}));
            Ok(beatmap)
        }
        Ok(_) => Ok(J::Null),
        Err(e) => {
            log::warn!("[rhythm] Beatmap üretilemedi: {e}");
            Ok(J::Null)
        }
    }
}

// ---- Sosyal bağlantıdan şarkı tanıma ---------------------------------------------------------
static ORIGINAL_AUDIO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^(original sound|sonido original|son original|suono originale|orijinal ses|海外音乐$)").unwrap());
static DASHED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+?)\s*[-–]\s*(.+)$").unwrap());

pub fn interpret_social_info(info: &J) -> J {
    let track = text(info, "track");
    let artist = match info.get("artists").and_then(J::as_array) {
        Some(list) => list.iter().map(crate::records::js_string).collect::<Vec<_>>().join(", "),
        None => text(info, "artist").to_string(),
    };
    let placeholder = ORIGINAL_AUDIO.is_match(track.trim());
    if !track.is_empty() && !artist.is_empty() && !placeholder {
        return json!({"title": track, "artist": artist, "confident": true});
    }
    if !track.is_empty() && placeholder {
        return json!({"title": "", "artist": "", "confident": false, "isOriginalAudio": true});
    }
    let raw = if track.is_empty() { text(info, "title") } else { track };
    if raw.encode_utf16().count() > 80 {
        return json!({"title": "", "artist": "", "confident": false});
    }
    if let Some(c) = DASHED.captures(raw) {
        return json!({"title": c[2].trim(), "artist": c[1].trim(), "confident": false});
    }
    let fallback = ["artist", "uploader", "channel"].iter().find_map(|k| opt_text(info, k)).map(|a| crate::util::clean_channel_artist(&a)).unwrap_or_default();
    json!({"title": raw, "artist": fallback, "confident": false})
}

pub async fn identify_social_link(url: &str) -> Result<J> {
    if spotify::is_spotify_url(url) {
        let track = spotify::resolve_track(url).await?;
        return Ok(json!({"title": track.get("title"), "artist": track.get("artist"), "confident": true}));
    }
    if crate::deezer::is_deezer_url(url) {
        let track = crate::deezer::resolve_track(url).await?;
        return Ok(json!({"title": track.get("title"), "artist": track.get("artist"), "confident": true}));
    }
    let info = ytdlp::run_json(url, &ytdlp::s(&["--dump-single-json", "--no-playlist", "--no-warnings", "--skip-download"]), 120, false).await?;
    Ok(interpret_social_info(&info))
}

#[allow(dead_code)]
static UNUSED: LazyLock<Mutex<()>> = LazyLock::new(|| Mutex::new(()));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dil_algilama() {
        assert_eq!(detect_text_language("bugün hava çok güzel ve ben seninle birlikte dışarı çıkmak istiyorum").as_deref(), Some("tr"));
        assert_eq!(detect_text_language("the weather is very nice today and I would like to go outside with you").as_deref(), Some("en"));
        assert_eq!(detect_text_language("kısa"), None);
    }

    #[test]
    fn sosyal_bilgi_yorumlama() {
        assert_eq!(interpret_social_info(&json!({"track": "Yalan", "artists": ["Sezen", "Aksu"]})), json!({"title": "Yalan", "artist": "Sezen, Aksu", "confident": true}));
        assert_eq!(interpret_social_info(&json!({"track": "original sound - x", "artist": "y"}))["isOriginalAudio"], true);
        assert_eq!(interpret_social_info(&json!({"title": "A - B"})), json!({"title": "B", "artist": "A", "confident": false}));
        assert_eq!(interpret_social_info(&json!({"title": "x".repeat(81)}))["title"], "");
        assert_eq!(interpret_social_info(&json!({"title": "Sade", "uploader": "Kanal"})), json!({"title": "Sade", "artist": "Kanal", "confident": false}));
    }
}
