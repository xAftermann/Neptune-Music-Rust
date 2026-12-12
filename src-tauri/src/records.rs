//! Küçük kalıcı kayıtlar: dinleme geçmişi, indirme geçmişi, söz düzenlemeleri,
//! akıllı liste kuralları ve canlı söz önbelleği.
use crate::store::Store;
use crate::util::{merged, now_ms, text, J};
use parking_lot::Mutex;
use serde_json::json;
use std::sync::LazyLock;

// ---- Son çalınanlar -----------------------------------------------------------------
const MAX_HISTORY: usize = 50;
static HISTORY: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("history", json!({"entries": [], "resumeState": null}))));

pub mod history {
    use super::*;

    pub fn get_all() -> Vec<J> {
        HISTORY.lock().array("entries")
    }

    pub fn record(track_id: &str) {
        let mut store = HISTORY.lock();
        let mut entries = store.array("entries");
        entries.retain(|e| text(e, "trackId") != track_id);
        entries.insert(0, json!({"trackId": track_id, "playedAt": now_ms()}));
        entries.truncate(MAX_HISTORY);
        store.set("entries", J::Array(entries));
    }

    pub fn remove_entry(track_id: &str) {
        let mut store = HISTORY.lock();
        let mut entries = store.array("entries");
        entries.retain(|e| text(e, "trackId") != track_id);
        store.set("entries", J::Array(entries));
    }

    pub fn remove_track(track_id: &str) {
        remove_entry(track_id);
        let mut store = HISTORY.lock();
        if text(&store.get_or_null("resumeState"), "trackId") == track_id {
            store.set("resumeState", J::Null);
        }
    }

    pub fn set_resume_state(track_id: &J, position: &J, queue_source: &J, playlist_id: &J) {
        let is_playlist = queue_source.as_str() == Some("playlist");
        let playlist = if is_playlist && crate::util::truthy(playlist_id) { playlist_id.clone() } else { J::Null };
        HISTORY.lock().set(
            "resumeState",
            json!({"trackId": track_id, "positionSeconds": position, "queueSource": if is_playlist { "playlist" } else { "library" }, "playlistId": playlist, "savedAt": now_ms()}),
        );
    }

    pub fn get_resume_state() -> J {
        HISTORY.lock().get_or_null("resumeState")
    }
}

// ---- İndirme geçmişi ----------------------------------------------------------------
const DOWNLOAD_LIMIT: usize = 100;
static DOWNLOADS: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("download-history", json!({"items": []}))));

pub mod download_history {
    use super::*;

    pub fn get_all() -> Vec<J> {
        DOWNLOADS.lock().array("items")
    }

    pub fn record(item: &J) {
        let mut store = DOWNLOADS.lock();
        let mut items = store.array("items");
        items.retain(|e| e.get("id") != item.get("id"));
        items.insert(0, merged(item, &json!({"finishedAt": now_ms()})));
        items.truncate(DOWNLOAD_LIMIT);
        store.set("items", J::Array(items));
    }

    pub fn pause_interrupted(items: Vec<J>) -> Vec<J> {
        items
            .into_iter()
            .map(|item| if text(&item, "status") == "running" { merged(&item, &json!({"status": "paused", "error": "Uygulama kapandı. Kaldığı yerden devam etmek için Yeniden dene."})) } else { item })
            .collect()
    }

    pub fn mark_interrupted() {
        let mut store = DOWNLOADS.lock();
        let items = pause_interrupted(store.array("items"));
        store.set("items", J::Array(items));
    }
}

// ---- Söz düzenlemeleri --------------------------------------------------------------
static LYRIC_EDITS: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("lyric-edits", json!({"tracks": {}}))));

pub mod lyric_edits {
    use super::*;

    pub fn get(id: &str) -> Option<J> {
        LYRIC_EDITS.lock().get("tracks").and_then(|t| t.get(id)).filter(|v| crate::util::truthy(v)).cloned()
    }

    pub fn save(id: &str, lines: &J) -> J {
        let clean = normalize_lyric_lines(lines);
        let mut store = LYRIC_EDITS.lock();
        let mut tracks = store.get_or_null("tracks");
        if !tracks.is_object() {
            tracks = json!({});
        }
        tracks[id] = clean.clone();
        store.set("tracks", tracks);
        clean
    }

    pub fn shift(id: &str, ms: f64) -> J {
        let lines = get(id).unwrap_or_else(|| json!([]));
        let moved: Vec<J> = lines
            .as_array()
            .cloned()
            .unwrap_or_default()
            .into_iter()
            .map(|mut line| {
                let start = line.get("startMs").and_then(J::as_f64).unwrap_or(0.0);
                line["startMs"] = crate::util::num((start + ms).max(0.0));
                if let Some(words) = line.get_mut("words").and_then(J::as_array_mut) {
                    for w in words.iter_mut() {
                        for key in ["startMs", "endMs"] {
                            let v = w.get(key).and_then(J::as_f64).unwrap_or(0.0);
                            w[key] = crate::util::num((v + ms).max(0.0));
                        }
                    }
                }
                line
            })
            .collect();
        save(id, &J::Array(moved))
    }

    pub fn remove(id: &str) {
        if id.is_empty() {
            return;
        }
        let mut store = LYRIC_EDITS.lock();
        let mut tracks = store.get_or_null("tracks");
        if let Some(map) = tracks.as_object_mut() {
            map.remove(id);
        }
        store.set("tracks", tracks);
    }
}

fn js_num(value: Option<&J>) -> f64 {
    match value {
        Some(J::Number(n)) => n.as_f64().unwrap_or(0.0),
        Some(J::String(s)) => s.trim().parse().unwrap_or(0.0),
        Some(J::Bool(true)) => 1.0,
        _ => 0.0,
    }
}

/// lyricWords.js ile aynı kural: metni olan satırlar kalır, kelimeler satır başlangıcına
/// sıkıştırılır, süresi olmayan kelimeler atılır.
pub fn normalize_lyric_lines(lines: &J) -> J {
    let Some(items) = lines.as_array() else { return json!([]) };
    let out: Vec<J> = items
        .iter()
        .filter(|l| l.get("text").map(J::is_string).unwrap_or(false))
        .map(|line| {
            let start = js_num(line.get("startMs")).max(0.0);
            let mut words: Vec<(f64, f64, String)> = line
                .get("words")
                .and_then(J::as_array)
                .into_iter()
                .flatten()
                .filter_map(|w| {
                    let word = w.get("text")?.as_str()?.trim();
                    if word.is_empty() {
                        return None;
                    }
                    let begin = match js_num(w.get("startMs")) {
                        v if v != 0.0 => v.max(start),
                        _ => start,
                    };
                    let end = match js_num(w.get("endMs")) {
                        v if v != 0.0 => v.max(start),
                        _ => start,
                    };
                    (end > begin).then(|| (begin, end, word.to_string()))
                })
                .collect();
            words.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
            let mut clean = json!({"startMs": crate::util::num(start), "text": text(line, "text").trim()});
            if let Some(tr) = line.get("translation").filter(|t| crate::util::truthy(t)) {
                clean["translation"] = json!(js_string(tr).trim());
            }
            if !words.is_empty() {
                clean["words"] = words.iter().map(|(b, e, t)| json!({"startMs": crate::util::num(*b), "endMs": crate::util::num(*e), "text": t})).collect();
            }
            clean
        })
        .collect();
    J::Array(out)
}

// ---- Akıllı liste kuralları ---------------------------------------------------------
static SMART: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("smart-rules", json!({"rules": []}))));

pub mod smart_rules {
    use super::*;

    pub fn get_all() -> Vec<J> {
        SMART.lock().array("rules")
    }

    pub fn clean_rule(rule: &J) -> J {
        let field = text(rule, "field");
        let operator = text(rule, "operator");
        json!({
            "id": crate::util::opt_text(rule, "id").unwrap_or_else(|| uuid::Uuid::new_v4().to_string()),
            "name": rule.get("name").filter(|v| crate::util::truthy(v)).map(js_string).unwrap_or_else(|| "Akıllı Liste".to_string()),
            "field": if ["artist", "title", "source", "addedAt"].contains(&field) { field } else { "artist" },
            "operator": if ["contains", "equals", "before", "after"].contains(&operator) { operator } else { "contains" },
            "value": rule.get("value").cloned().unwrap_or(J::Null),
        })
    }

    pub fn save(rule: &J) -> J {
        let clean = clean_rule(rule);
        let mut store = SMART.lock();
        let mut rules = store.array("rules");
        match rules.iter().position(|r| r.get("id") == clean.get("id")) {
            Some(i) => rules[i] = clean.clone(),
            None => rules.push(clean.clone()),
        }
        store.set("rules", J::Array(rules));
        clean
    }

    pub fn remove(id: &str) {
        let mut store = SMART.lock();
        let mut rules = store.array("rules");
        rules.retain(|r| text(r, "id") != id);
        store.set("rules", J::Array(rules));
    }

    fn js_number(v: &J) -> f64 {
        match v {
            J::Number(n) => n.as_f64().unwrap_or(f64::NAN),
            J::String(s) => s.trim().parse().unwrap_or(if s.trim().is_empty() { 0.0 } else { f64::NAN }),
            J::Bool(b) => f64::from(*b),
            J::Null => 0.0,
            _ => f64::NAN,
        }
    }

    pub fn apply(rule: &J, tracks: &[J]) -> Vec<J> {
        let field = text(rule, "field");
        let value = rule.get("value").cloned().unwrap_or(J::Null);
        let needle = if crate::util::truthy(&value) { js_string(&value).to_lowercase() } else { String::new() };
        tracks
            .iter()
            .filter(|t| {
                let a = t.get(field).cloned().unwrap_or(J::Null);
                let hay = if crate::util::truthy(&a) { js_string(&a).to_lowercase() } else { String::new() };
                match text(rule, "operator") {
                    "contains" => hay.contains(&needle),
                    "equals" => hay == needle,
                    "before" => js_number(&a) < js_number(&value),
                    "after" => js_number(&a) > js_number(&value),
                    _ => false,
                }
            })
            .cloned()
            .collect()
    }
}

pub fn js_string(v: &J) -> String {
    match v {
        J::String(s) => s.clone(),
        J::Null => "null".to_string(),
        other => other.to_string(),
    }
}

// ---- Canlı söz önbelleği ------------------------------------------------------------
static LIVE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("live-lyrics-cache", json!({}))));

pub mod live_lyrics {
    use super::*;

    pub fn get(track_id: &str) -> Option<J> {
        if track_id.is_empty() {
            return None;
        }
        let entry = LIVE.lock().get(track_id).cloned()?;
        let lines = entry.get("lines").and_then(J::as_array)?;
        if lines.is_empty() {
            return None;
        }
        // Eski gerçek zamanlı sistemin "time" alanlı kayıtları yok sayılır.
        if !lines[0].get("startMs").map(J::is_number).unwrap_or(false) {
            let mut store = LIVE.lock();
            store.remove_key(track_id);
            store.commit();
            return None;
        }
        let cleaned = crate::lyrics_quality::sanitize_transcribed_lines(lines);
        let changed = cleaned.iter().enumerate().any(|(i, l)| lines.get(i).map(|o| o.get("text")) != Some(l.get("text")));
        if changed {
            save(track_id, &J::Array(cleaned.clone()));
        }
        if cleaned.is_empty() {
            None
        } else {
            Some(J::Array(cleaned))
        }
    }

    pub fn save(track_id: &str, lines: &J) {
        if track_id.is_empty() || lines.as_array().map(Vec::is_empty).unwrap_or(true) {
            return;
        }
        LIVE.lock().set(track_id, json!({"lines": lines, "updatedAt": now_ms()}));
    }

    pub fn remove(track_id: &str) {
        if track_id.is_empty() {
            return;
        }
        let mut store = LIVE.lock();
        store.remove_key(track_id);
        store.commit();
    }
}

// ---- Öneri tercihleri ve çevrimdışı arşiv ayarları -----------------------------------
pub static RECOMMENDATION_STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("recommendation-feedback", json!({"blocked": [], "reducedArtists": []}))));
pub static OFFLINE_STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("offline-archive", json!({"pinnedIds": [], "capGb": 10, "autoRepair": false}))));
pub static WATCH_STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("watched-folder", json!({"directory": null}))));

/// JS toLocaleLowerCase('tr-TR'): I -> ı, İ -> i.
pub fn lower_tr(value: &str) -> String {
    value.replace('I', "ı").replace('İ', "i").to_lowercase()
}

pub fn feedback_normalize(value: &str) -> String {
    lower_tr(value.trim())
}

pub fn track_key(track: &J) -> String {
    format!("{}\0{}", feedback_normalize(text(track, "title")), feedback_normalize(text(track, "artist")))
}

pub fn apply_feedback(tracks: Vec<J>, feedback: &J) -> Vec<J> {
    let list = |key: &str| -> std::collections::HashSet<String> { feedback.get(key).and_then(J::as_array).map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect()).unwrap_or_default() };
    let blocked = list("blocked");
    let reduced = list("reducedArtists");
    let (mut first, mut last) = (Vec::new(), Vec::new());
    for track in tracks {
        if blocked.contains(&track_key(&track)) {
            continue;
        }
        if reduced.contains(&feedback_normalize(text(&track, "artist"))) {
            last.push(track);
        } else {
            first.push(track);
        }
    }
    first.extend(last);
    first
}

pub fn missing_pinned_tracks(playlists: &[J], pinned: &[String]) -> Vec<J> {
    let mut seen = std::collections::HashSet::new();
    let mut missing = Vec::new();
    for playlist in playlists {
        if !pinned.iter().any(|p| p == text(playlist, "id")) {
            continue;
        }
        for track in playlist.get("tracks").and_then(J::as_array).into_iter().flatten() {
            let id = text(track, "id");
            if id.is_empty() || !seen.insert(id.to_string()) {
                continue;
            }
            if !crate::util::value_exists(track, "filePath") {
                missing.push(track.clone());
            }
        }
    }
    missing
}

/// Dalga formu ve benzeri alanlar için: kütüphanede ve tüm listelerde aynı şarkıyı günceller.
pub fn update_everywhere(id: &str, patch: &J) {
    if crate::library::has(id) {
        crate::library::update(id, patch);
    }
    crate::playlists::update_track_in_all(id, patch);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yarim_kalan_indirme_duraklatilmis_sayilir() {
        let items = download_history::pause_interrupted(vec![json!({"id": "a", "status": "running"}), json!({"id": "b", "status": "completed"})]);
        assert_eq!(items[0]["status"], "paused");
        assert!(items[0]["error"].as_str().unwrap().contains("Yeniden dene"));
        assert_eq!(items[1]["status"], "completed");
    }

    #[test]
    fn soz_satirlari_lyricwords_kuralina_uyar() {
        let lines = normalize_lyric_lines(&json!([
            {"startMs": 2000, "text": " b ", "translation": " çeviri ", "words": [
                {"startMs": 2500, "endMs": 2600, "text": " ikinci "},
                {"startMs": 1000, "endMs": 2100, "text": "birinci"},
                {"startMs": 2200, "endMs": 2200, "text": "suresiz"},
                {"startMs": 2300, "endMs": 2400, "text": "  "}
            ]},
            {"startMs": -5, "text": "negatif"},
            {"startMs": 10}
        ]));
        assert_eq!(lines, json!([
            {"startMs": 2000, "text": "b", "translation": "çeviri", "words": [
                {"startMs": 2000, "endMs": 2100, "text": "birinci"},
                {"startMs": 2500, "endMs": 2600, "text": "ikinci"}
            ]},
            {"startMs": 0, "text": "negatif"}
        ]));
    }

    #[test]
    fn akilli_kural_islemleri() {
        let tracks = vec![json!({"artist": "Sezen Aksu", "addedAt": 100}), json!({"artist": "Tarkan", "addedAt": 300})];
        let rule = smart_rules::clean_rule(&json!({"field": "artist", "operator": "contains", "value": "sezen"}));
        assert_eq!(smart_rules::apply(&rule, &tracks).len(), 1);
        let rule = smart_rules::clean_rule(&json!({"field": "addedAt", "operator": "after", "value": "200"}));
        assert_eq!(smart_rules::apply(&rule, &tracks)[0]["artist"], "Tarkan");
        let rule = smart_rules::clean_rule(&json!({"field": "kotu", "operator": "kotu", "value": "x"}));
        assert_eq!(rule["field"], "artist");
        assert_eq!(rule["operator"], "contains");
    }

    #[test]
    fn engellenen_sarki_cikar_azaltilan_sanatci_sona_gider() {
        let tracks = vec![json!({"title": "A", "artist": "X"}), json!({"title": "B", "artist": "Y"}), json!({"title": "C", "artist": "Z"})];
        let feedback = json!({"blocked": [track_key(&tracks[1])], "reducedArtists": [feedback_normalize("X")]});
        let out = apply_feedback(tracks, &feedback);
        assert_eq!(out.iter().map(|t| text(t, "title")).collect::<Vec<_>>(), ["C", "A"]);
    }

    #[test]
    fn turkce_kucuk_harf() {
        assert_eq!(lower_tr("IŞIK İzmir"), "ışık izmir");
    }
}
