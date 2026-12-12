//! Çalma listeleri. Her liste kendi şarkı nesnelerinin tam kopyasını tutar;
//! liste silmek kütüphaneyi etkilemez, tersi de geçerlidir.
use crate::store::Store;
use crate::util::{assign, merged, now_ms, stem_of, text, J};
use parking_lot::Mutex;
use regex::Regex;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

struct Lists {
    store: Store,
    items: Vec<J>,
}

static LISTS: LazyLock<Mutex<Lists>> = LazyLock::new(|| {
    let store = Store::open_safe("playlists", json!({"playlists": []}));
    let items = store.array("playlists").into_iter().map(normalize_playlist).collect();
    Mutex::new(Lists { store, items })
});

static SPOTIFY_SOURCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)open\.spotify\.com/.+/(playlist|album)/").unwrap());
static EXTINF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^#EXTINF:(-?\d+)(?:,(.*))?$").unwrap());

/// Yalnızca kimliği olan, adı, dosyası ve kaynağı olmayan kayıt çalınamaz. Eski sürümlerde
/// "Kuyruğu listeye kaydet" ve toplu "listeye ekle" şarkı yerine kimlik gönderdiği için listelerde
/// bu boş kayıtlar oluşuyordu (asıl şarkının kimliği de kayboluyordu).
pub fn is_empty_track(t: &J) -> bool {
    match t.as_object() {
        Some(map) => map.keys().all(|k| k == "id"),
        None => true,
    }
}

fn normalize_playlist(mut p: J) -> J {
    if !p.get("tracks").map(J::is_array).unwrap_or(false) {
        p["tracks"] = json!([]);
    }
    p["tracks"].as_array_mut().unwrap().retain(|t| !is_empty_track(t));
    if !p.get("importSource").map(crate::util::truthy).unwrap_or(false) {
        let url = p["tracks"].as_array().unwrap().iter().find(|t| text(t, "source") == "spotify" && SPOTIFY_SOURCE.is_match(text(t, "sourceUrl"))).map(|t| text(t, "sourceUrl").to_string());
        p["importSource"] = url.map(|url| json!({"type": "spotify", "url": url})).unwrap_or(J::Null);
    }
    p
}

fn random_folder_name() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 8];
    rand::rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

impl Lists {
    fn commit(&mut self) {
        self.store.set("playlists", J::Array(self.items.clone()));
    }

    fn find(&mut self, id: &str) -> Option<&mut J> {
        self.items.iter_mut().find(|p| text(p, "id") == id)
    }
}

pub fn get_all() -> Vec<J> {
    LISTS.lock().items.clone()
}

pub fn get_by_id(id: &str) -> Option<J> {
    LISTS.lock().find(id).map(|p| p.clone())
}

pub fn all_tracks() -> Vec<J> {
    LISTS.lock().items.iter().flat_map(|p| p["tracks"].as_array().cloned().unwrap_or_default()).collect()
}

pub fn create(name: &str, source: Option<&J>) -> J {
    let trimmed = name.trim();
    let mut playlist = json!({
        "id": new_id(),
        "name": if trimmed.is_empty() { "Adsız Liste" } else { trimmed },
        "folder": random_folder_name(),
        "tracks": [],
        "createdAt": now_ms(),
    });
    if let Some(source) = source {
        if !text(source, "type").is_empty() && !text(source, "url").is_empty() {
            playlist["importSource"] = json!({"type": source["type"], "url": source["url"]});
        }
    }
    let mut lists = LISTS.lock();
    lists.items.insert(0, playlist.clone());
    lists.commit();
    playlist
}

fn with_playlist(id: &str, change: impl FnOnce(&mut J)) -> Option<J> {
    let mut lists = LISTS.lock();
    let playlist = lists.find(id)?;
    change(playlist);
    let out = playlist.clone();
    lists.commit();
    Some(out)
}

pub fn rename(id: &str, name: &str) -> Option<J> {
    let trimmed = name.trim().to_string();
    with_playlist(id, |p| {
        if !trimmed.is_empty() {
            p["name"] = json!(trimmed);
        }
    })
}

pub fn remove(id: &str) {
    let mut lists = LISTS.lock();
    lists.items.retain(|p| text(p, "id") != id);
    lists.commit();
}

pub fn add_track(id: &str, track: &J) -> Option<J> {
    if is_empty_track(track) {
        return None;
    }
    let track_id = opt_id(track);
    let safe = merged(track, &json!({"id": track_id}));
    with_playlist(id, |p| {
        let tracks = p["tracks"].as_array_mut().unwrap();
        if !tracks.iter().any(|t| text(t, "id") == track_id) {
            tracks.push(safe);
        }
    })
}

fn opt_id(track: &J) -> String {
    let id = text(track, "id");
    if id.is_empty() {
        new_id()
    } else {
        id.to_string()
    }
}

pub fn add_tracks(id: &str, new_tracks: &[J]) -> Option<J> {
    with_playlist(id, |p| {
        let tracks = p["tracks"].as_array_mut().unwrap();
        let mut ids: HashSet<String> = tracks.iter().map(|t| text(t, "id").to_string()).collect();
        for track in new_tracks {
            if is_empty_track(track) {
                continue;
            }
            let track_id = opt_id(track);
            if ids.insert(track_id.clone()) {
                tracks.push(merged(track, &json!({"id": track_id})));
            }
        }
    })
}

pub fn remove_track(id: &str, track_id: &str) -> Option<J> {
    with_playlist(id, |p| p["tracks"].as_array_mut().unwrap().retain(|t| text(t, "id") != track_id))
}

pub fn update_track(id: &str, track_id: &str, patch: &J) -> Option<J> {
    let mut lists = LISTS.lock();
    let playlist = lists.find(id)?;
    let track = playlist["tracks"].as_array_mut().unwrap().iter_mut().find(|t| text(t, "id") == track_id)?;
    assign(track, patch);
    let out = playlist.clone();
    lists.commit();
    Some(out)
}

pub fn reorder_tracks(id: &str, ordered: &J) -> Option<J> {
    let mut lists = LISTS.lock();
    let playlist = lists.find(id)?;
    let tracks = playlist["tracks"].as_array().unwrap().clone();
    let by_id: HashMap<&str, &J> = tracks.iter().map(|t| (text(t, "id"), t)).collect();
    let Some(ordered) = ordered.as_array() else { return Some(playlist.clone()) };
    let ids: Vec<&str> = ordered.iter().filter_map(J::as_str).collect();
    let unique: HashSet<&str> = ids.iter().copied().collect();
    if ids.len() == tracks.len() && ordered.len() == tracks.len() && unique.len() == tracks.len() && ids.iter().all(|i| by_id.contains_key(i)) {
        playlist["tracks"] = J::Array(ids.iter().map(|i| (*by_id[i]).clone()).collect());
        let out = playlist.clone();
        lists.commit();
        return Some(out);
    }
    Some(playlist.clone())
}

pub fn set_cover(id: &str, cover: &str) -> Option<J> {
    with_playlist(id, |p| p["cover"] = json!(cover))
}

pub fn set_import_source(id: &str, source: &J) -> Option<J> {
    with_playlist(id, |p| p["importSource"] = source.clone())
}

pub fn remove_track_from_all(track_id: &str) {
    let mut lists = LISTS.lock();
    let mut changed = false;
    for p in lists.items.iter_mut() {
        let tracks = p["tracks"].as_array_mut().unwrap();
        let before = tracks.len();
        tracks.retain(|t| text(t, "id") != track_id);
        changed |= tracks.len() != before;
    }
    if changed {
        lists.commit();
    }
}

pub fn update_track_in_all(track_id: &str, patch: &J) -> bool {
    if track_id.is_empty() || !patch.is_object() {
        return false;
    }
    let mut lists = LISTS.lock();
    let mut changed = false;
    for p in lists.items.iter_mut() {
        for t in p["tracks"].as_array_mut().unwrap().iter_mut() {
            if text(t, "id") == track_id {
                assign(t, patch);
                changed = true;
            }
        }
    }
    if changed {
        lists.commit();
    }
    changed
}

pub fn replace_covers(changes: &HashMap<String, J>) -> usize {
    let mut lists = LISTS.lock();
    let mut count = 0;
    for p in lists.items.iter_mut() {
        for t in p["tracks"].as_array_mut().unwrap().iter_mut() {
            if let Some(fields) = changes.get(text(t, "cover")) {
                assign(t, fields);
                count += 1;
            }
        }
    }
    if count > 0 {
        lists.commit();
    }
    count
}

pub fn replace_all(items: Vec<J>) {
    let mut lists = LISTS.lock();
    lists.items = items.into_iter().map(normalize_playlist).collect();
    lists.commit();
}

pub fn export_to_m3u8(id: &str, target: &str) -> anyhow::Result<String> {
    let playlist = get_by_id(id).ok_or_else(|| anyhow::anyhow!("Çalma listesi bulunamadı."))?;
    let mut lines = vec!["#EXTM3U".to_string(), format!("#PLAYLIST:{}", text(&playlist, "name"))];
    for track in playlist["tracks"].as_array().unwrap() {
        let duration = crate::util::js_round(track.get("duration").and_then(J::as_f64).unwrap_or(0.0)) as i64;
        let artist = crate::util::opt_text(track, "artist").unwrap_or_else(|| "Unknown Artist".into());
        let title = crate::util::opt_text(track, "title").unwrap_or_else(|| "Unknown Title".into());
        lines.push(format!("#EXTINF:{duration},{artist} - {title}"));
        lines.push(crate::util::opt_text(track, "filePath").or_else(|| crate::util::opt_text(track, "sourceUrl")).unwrap_or_default());
    }
    let path = std::path::Path::new(target);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, lines.join("\n"))?;
    Ok(target.to_string())
}

pub fn parse_m3u8_content(content: &str) -> Vec<J> {
    let mut items = Vec::new();
    let mut current: Option<(i64, String, String)> = None;
    for line in content.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with("#EXTM3U") || line.starts_with("#PLAYLIST:") {
            continue;
        }
        if line.starts_with("#EXTINF:") {
            if let Some(caps) = EXTINF.captures(line) {
                let duration = caps[1].parse().unwrap_or(0);
                let raw = caps.get(2).map(|m| m.as_str().trim()).unwrap_or("");
                let (artist, title) = match raw.split_once(" - ") {
                    Some((a, t)) => (a.trim().to_string(), t.trim().to_string()),
                    None => (String::new(), raw.to_string()),
                };
                current = Some((duration, artist, title));
            }
        } else if !line.starts_with('#') {
            let (duration, artist, title) = current.take().unwrap_or((0, String::new(), String::new()));
            let title = if title.is_empty() { stem_of(line) } else { title };
            let is_url = line.starts_with("http");
            items.push(json!({
                "id": new_id(), "title": title, "artist": artist, "duration": duration,
                "filePath": if is_url { J::Null } else { json!(line) },
                "sourceUrl": if is_url { json!(line) } else { J::Null },
                "addedAt": now_ms(),
            }));
        }
    }
    items
}

pub fn import_from_m3u8(path_or_content: &str, name: Option<&str>) -> Option<J> {
    let mut content = path_or_content.to_string();
    let mut list_name = name.filter(|n| !n.is_empty()).map(str::to_string);
    if crate::util::file_exists(path_or_content) && std::path::Path::new(path_or_content).is_file() {
        if let Ok(text) = std::fs::read_to_string(path_or_content) {
            content = text;
        }
        if list_name.is_none() {
            list_name = Some(stem_of(path_or_content));
        }
    }
    let list_name = list_name.unwrap_or_else(|| "İçe Aktarılan Liste".into());
    let tracks = parse_m3u8_content(&content);
    let created = create(&list_name, None);
    let id = text(&created, "id").to_string();
    if !tracks.is_empty() {
        add_tracks(&id, &tracks);
    }
    get_by_id(&id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bos_ve_nesne_olmayan_sarki_kaydi_ayiklanir() {
        assert!(is_empty_track(&json!({"id": "x"})));
        assert!(is_empty_track(&json!("bir-kimlik")));
        assert!(is_empty_track(&J::Null));
        assert!(!is_empty_track(&json!({"id": "x", "title": "Şarkı"})));
        let p = normalize_playlist(json!({"id": "l", "tracks": [{"id": "a", "title": "A", "filePath": "C:/a.opus"}, {"id": "bos"}, "kimlik"]}));
        let ids: Vec<&str> = p["tracks"].as_array().unwrap().iter().map(|t| text(t, "id")).collect();
        assert_eq!(ids, vec!["a"]);
    }

    #[test]
    fn m3u8_ayristirma() {
        let items = parse_m3u8_content("#EXTM3U\n#PLAYLIST:Liste\n#EXTINF:120,Sanatçı - Şarkı - Devam\nC:\\Muzik\\a.mp3\n#EXTINF:-1,Sadece Ad\nhttps://example.com/x.mp3\nC:\\Muzik\\bilgisiz.flac\n");
        assert_eq!(items.len(), 3);
        assert_eq!(items[0]["artist"], "Sanatçı");
        assert_eq!(items[0]["title"], "Şarkı - Devam");
        assert_eq!(items[0]["duration"], 120);
        assert_eq!(items[0]["filePath"], "C:\\Muzik\\a.mp3");
        assert_eq!(items[1]["title"], "Sadece Ad");
        assert_eq!(items[1]["sourceUrl"], "https://example.com/x.mp3");
        assert!(items[1]["filePath"].is_null());
        assert_eq!(items[2]["title"], "bilgisiz");
    }

    #[test]
    fn eski_liste_kaynagi_sarkidan_cikarilir() {
        let p = normalize_playlist(json!({"id":"1","tracks":[{"source":"spotify","sourceUrl":"https://open.spotify.com/intl-tr/playlist/abc"}]}));
        assert_eq!(p["importSource"]["type"], "spotify");
        let p = normalize_playlist(json!({"id":"2"}));
        assert!(p["importSource"].is_null());
        assert_eq!(p["tracks"], json!([]));
    }

    #[test]
    fn klasor_adi_16_karakter() {
        assert_eq!(random_folder_name().len(), 16);
    }
}
