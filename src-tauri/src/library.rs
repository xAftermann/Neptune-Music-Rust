//! Kütüphane kayıtları. Şarkılar bilinmeyen alanları korumak için dinamik JSON tutulur.
use crate::paths;
use crate::store::Store;
use crate::track_match::normalize_for_match;
use crate::util::{assign, text, J};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::HashMap;
use std::sync::LazyLock;

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open_safe("library", json!({"tracks": []}))));

fn tracks_mut(store: &mut Store) -> Vec<J> {
    store.array("tracks")
}

pub fn get_all() -> Vec<J> {
    STORE.lock().array("tracks")
}

pub fn get_by_id(id: &str) -> Option<J> {
    STORE.lock().get("tracks").and_then(J::as_array).and_then(|t| t.iter().find(|t| text(t, "id") == id).cloned())
}

pub fn has(id: &str) -> bool {
    STORE.lock().get("tracks").and_then(J::as_array).map(|t| t.iter().any(|t| text(t, "id") == id)).unwrap_or(false)
}

/// Aynı kimlikte veya aynı başlık+sanatçıda kayıt varsa onu döndürür, yoksa başa ekler.
pub fn add(track: J) -> J {
    let mut store = STORE.lock();
    let mut tracks = tracks_mut(&mut store);
    if let Some(existing) = find_same(&tracks, &track) {
        return existing.clone();
    }
    tracks.insert(0, track.clone());
    store.set("tracks", J::Array(tracks));
    track
}

fn find_same<'a>(tracks: &'a [J], track: &J) -> Option<&'a J> {
    let title = normalize_for_match(text(track, "title"));
    let artist = normalize_for_match(text(track, "artist"));
    let id = track.get("id");
    tracks.iter().find(|item| {
        if id.is_some() && item.get("id") == id {
            return true;
        }
        let item_title = normalize_for_match(text(item, "title"));
        !item_title.is_empty() && !title.is_empty() && item_title == title && normalize_for_match(text(item, "artist")) == artist
    })
}

pub fn update(id: &str, patch: &J) -> Option<J> {
    let mut store = STORE.lock();
    let mut tracks = tracks_mut(&mut store);
    let item = tracks.iter_mut().find(|t| text(t, "id") == id)?;
    assign(item, patch);
    let updated = item.clone();
    store.set("tracks", J::Array(tracks));
    Some(updated)
}

pub fn remove(id: &str) {
    let mut store = STORE.lock();
    let mut tracks = tracks_mut(&mut store);
    tracks.retain(|t| text(t, "id") != id);
    store.set("tracks", J::Array(tracks));
}

/// Eski kapak değerine göre toplu günceller; tüm değişiklikler için tek yazım yapar.
pub fn replace_covers(changes: &HashMap<String, J>) -> usize {
    let mut store = STORE.lock();
    let mut tracks = tracks_mut(&mut store);
    let mut count = 0;
    for track in tracks.iter_mut() {
        if let Some(fields) = changes.get(text(track, "cover")) {
            assign(track, fields);
            count += 1;
        }
    }
    if count > 0 {
        store.set("tracks", J::Array(tracks));
    }
    count
}

pub fn replace_all(tracks: Vec<J>) {
    STORE.lock().set("tracks", J::Array(tracks));
}

pub async fn write_physical_metadata(file_path: &str, meta: &J) -> anyhow::Result<bool> {
    if !crate::util::file_exists(file_path) {
        return Ok(false);
    }
    let ext = crate::util::ext_of(file_path);
    let temp = format!("{}.tagtemp{}", &file_path[..file_path.len() - ext.len()], ext);
    let mut args: Vec<String> = vec!["-y".into(), "-i".into(), file_path.into(), "-c".into(), "copy".into()];
    for (key, tag) in [("title", "title"), ("artist", "artist"), ("album", "album"), ("year", "date"), ("genre", "genre")] {
        let value = text(meta, key);
        if !value.is_empty() {
            args.push("-metadata".into());
            args.push(format!("{tag}={value}"));
        }
    }
    args.push(temp.clone());
    let mut cmd = tokio::process::Command::new(paths::ffmpeg());
    cmd.args(&args);
    crate::util::hide_console(&mut cmd);
    let out = cmd.output().await?;
    if !out.status.success() {
        let _ = std::fs::remove_file(&temp);
        anyhow::bail!("Etiket yazma hatası: {}", String::from_utf8_lossy(&out.stderr));
    }
    if let Err(e) = std::fs::rename(&temp, file_path) {
        let _ = std::fs::remove_file(&temp);
        return Err(e.into());
    }
    Ok(true)
}

pub async fn update_track_tags(id: &str, patch: &J) -> Option<J> {
    let track = update(id, patch)?;
    let path = text(&track, "filePath").to_string();
    if crate::util::file_exists(&path) {
        let meta = json!({"title": track.get("title"), "artist": track.get("artist"), "album": track.get("album")});
        if let Err(e) = write_physical_metadata(&path, &meta).await {
            log::warn!("[tag-writer] Fiziksel etiket yazılamadı: {e}");
        }
    }
    Some(track)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ayni_sarki_iki_kez_eklenmez() {
        let tracks = vec![json!({"id": "1", "title": "Yalan (Official Video)", "artist": "Sezen Aksu"})];
        assert_eq!(find_same(&tracks, &json!({"id": "2", "title": "Yalan", "artist": "Sezen Aksu"})).unwrap()["id"], "1");
        assert!(find_same(&tracks, &json!({"id": "3", "title": "Yalan", "artist": "Başkası"})).is_none());
        assert_eq!(find_same(&tracks, &json!({"id": "1", "title": "x", "artist": "y"})).unwrap()["id"], "1");
    }

    #[test]
    fn bos_baslik_eslesme_sayilmaz() {
        let tracks = vec![json!({"id": "1", "title": "", "artist": ""})];
        assert!(find_same(&tracks, &json!({"id": "2", "title": "", "artist": ""})).is_none());
    }
}
