//! Ritim haritası disk önbelleği. Dosya boyutu, değişme zamanı ve çözümleyici sürümü
//! parmak iziyle doğrulanır; 50 MB kotası aşılınca en eski kayıtlar silinir.
use crate::paths;
use crate::util::{now_ms, J};
use anyhow::{bail, Result};
use regex::Regex;
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

pub const MAX_CACHE_BYTES: u64 = 50 * 1024 * 1024;
static UNSAFE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-zA-Z0-9_-]").unwrap());

pub fn sanitize_track_id(id: &str) -> Result<String> {
    let clean: String = UNSAFE.replace_all(id, "_").chars().take(120).collect();
    if clean.is_empty() {
        bail!("Geçersiz şarkı kimliği.");
    }
    Ok(clean)
}

fn cache_dir() -> PathBuf {
    paths::user_data().join("beatmaps")
}

pub fn fingerprint(file: &Path) -> Result<String> {
    let meta = std::fs::metadata(file)?;
    if !meta.is_file() || meta.len() == 0 {
        bail!("Geçersiz ses dosyası.");
    }
    let ms = meta.modified()?.duration_since(std::time::UNIX_EPOCH)?.as_millis();
    Ok(format!("{}:{ms}:v{}", meta.len(), crate::rhythm::ANALYZER_VERSION))
}

pub fn get(track_id: &str, file: &str, require_ai: bool) -> Option<J> {
    let print = fingerprint(Path::new(file)).ok()?;
    let entry = cache_dir().join(format!("{}.json", sanitize_track_id(track_id).ok()?));
    let raw: J = serde_json::from_slice(&std::fs::read(&entry).ok()?).ok()?;
    if raw.get("fingerprint").and_then(J::as_str) != Some(print.as_str()) {
        return None;
    }
    let beatmap = raw.get("beatmap").filter(|b| crate::util::truthy(b))?;
    if require_ai && !crate::util::flag(beatmap, "aiClassified") {
        return None;
    }
    if let Ok(f) = std::fs::File::options().write(true).open(&entry) {
        let _ = f.set_modified(std::time::SystemTime::now());
    }
    Some(beatmap.clone())
}

pub fn prune(dir: &Path, max_bytes: u64) -> usize {
    let mut files: Vec<(PathBuf, u64, std::time::SystemTime)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".json"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((e.path(), m.len(), m.modified().ok()?))
        })
        .collect();
    let mut total: u64 = files.iter().map(|f| f.1).sum();
    if total <= max_bytes {
        return 0;
    }
    files.sort_by_key(|f| f.2);
    let mut removed = 0;
    let last = files.len().saturating_sub(1);
    for (path, size, _) in files.into_iter().take(last) {
        if total <= max_bytes {
            break;
        }
        if std::fs::remove_file(path).is_ok() {
            total -= size;
            removed += 1;
        }
    }
    removed
}

pub fn save(track_id: &str, file: &str, beatmap: &J) -> bool {
    let attempt = || -> Result<()> {
        let print = fingerprint(Path::new(file))?;
        let dir = cache_dir();
        let entry = dir.join(format!("{}.json", sanitize_track_id(track_id)?));
        crate::util::atomic_write(&entry, json!({"fingerprint": print, "savedAt": now_ms(), "beatmap": beatmap}).to_string().as_bytes())?;
        prune(&dir, MAX_CACHE_BYTES);
        Ok(())
    };
    attempt().is_ok()
}

pub fn clear() -> bool {
    let dir = cache_dir();
    !dir.exists() || std::fs::remove_dir_all(dir).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kimlik_temizleme() {
        assert_eq!(sanitize_track_id("../a b").unwrap(), "___a_b");
        assert!(sanitize_track_id("").is_err());
    }

    #[test]
    fn kota_en_eskiyi_siler_ama_son_kaydi_korur() {
        let dir = std::env::temp_dir().join(format!("neptune-beat-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        for (i, name) in ["a", "b", "c"].iter().enumerate() {
            let p = dir.join(format!("{name}.json"));
            std::fs::write(&p, vec![0u8; 100]).unwrap();
            let f = std::fs::File::options().write(true).open(&p).unwrap();
            f.set_modified(std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1000 + i as u64)).unwrap();
        }
        assert_eq!(prune(&dir, 150), 2);
        assert!(dir.join("c.json").exists());
        assert!(!dir.join("a.json").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
