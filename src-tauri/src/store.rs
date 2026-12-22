//! electron-store ile aynı dosya biçimini kullanan kalıcı JSON deposu.
//! Eski sürümün SafeStore davranışı korunur: bozuk dosya .bak dosyasından döner,
//! yedek de bozuksa arşivlenip varsayılanlarla yeniden başlar.
use crate::paths;
use crate::util::{atomic_write, now_ms, to_tab_json, J};
use parking_lot::Mutex;
use serde_json::{Map, Value};
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// Diske en son yazılan içeriğin izi. Dosya o zamandan beri dışarıdan değişmediyse aynı içerik
/// ikinci kez yazılmaz.
#[derive(PartialEq, Clone, Copy)]
struct Written {
    hash: u64,
    len: u64,
    modified: Option<SystemTime>,
}

fn written_state(path: &Path, bytes: &[u8]) -> Option<Written> {
    let meta = std::fs::metadata(path).ok()?;
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hasher.write(bytes);
    (meta.len() == bytes.len() as u64).then(|| Written { hash: hasher.finish(), len: meta.len(), modified: meta.modified().ok() })
}

pub struct Store {
    pub path: PathBuf,
    backup_path: PathBuf,
    data: Map<String, Value>,
    defaults: Map<String, Value>,
    keep_backup: bool,
    revision: u64,
    written: Mutex<Option<Written>>,
}

fn read_valid(path: &Path) -> Option<Map<String, Value>> {
    parse_valid(&std::fs::read(path).ok()?)
}

fn parse_valid(bytes: &[u8]) -> Option<Map<String, Value>> {
    let text = String::from_utf8_lossy(bytes);
    let trimmed = text.trim().trim_start_matches('\u{feff}');
    if trimmed.is_empty() {
        return None;
    }
    match serde_json::from_str::<Value>(trimmed) {
        Ok(Value::Object(map)) => Some(map),
        _ => None,
    }
}

impl Store {
    pub fn open(name: &str, defaults: Value) -> Self {
        Self::open_in(&paths::user_data(), name, defaults, false)
    }

    pub fn open_safe(name: &str, defaults: Value) -> Self {
        Self::open_in(&paths::user_data(), name, defaults, true)
    }

    pub fn open_in(dir: &Path, name: &str, defaults: Value, keep_backup: bool) -> Self {
        let _ = std::fs::create_dir_all(dir);
        let path = dir.join(format!("{name}.json"));
        let backup_path = dir.join(format!("{name}.json.bak"));
        let defaults = defaults.as_object().cloned().unwrap_or_default();
        let file = if path.exists() {
            match read_valid(&path) {
                Some(map) => Some(map),
                None => {
                    log::warn!("[Store] {name}.json bozuk veya eksik");
                    let restored = read_valid(&backup_path);
                    if let Some(map) = restored {
                        let _ = std::fs::copy(&backup_path, &path);
                        Some(map)
                    } else {
                        let archive = dir.join(format!("{name}.corrupt-{}.json", now_ms()));
                        let _ = std::fs::rename(&path, archive);
                        None
                    }
                }
            }
        } else {
            None
        };
        let mut data = defaults.clone();
        if let Some(file) = file {
            for (k, v) in file {
                data.insert(k, v);
            }
        }
        let store = Self { path, backup_path, data, defaults, keep_backup, revision: 0, written: Mutex::new(None) };
        store.refresh_backup();
        store
    }

    /// Açılışta yedek, geçerli ana dosyayla eşitlenir ve diske kesin yazılır. Zaten aynıysa dokunulmaz.
    fn refresh_backup(&self) {
        if !self.keep_backup {
            return;
        }
        let Ok(bytes) = std::fs::read(&self.path) else { return };
        if std::fs::read(&self.backup_path).map(|old| old == bytes).unwrap_or(false) || parse_valid(&bytes).is_none() {
            return;
        }
        self.save_backup(&bytes, true);
    }

    /// Ana dosya bu noktada diske kesin yazılmıştır; olağan yazımlarda yedek için ayrıca beklenmez.
    fn save_backup(&self, bytes: &[u8], durable: bool) {
        if !self.keep_backup {
            return;
        }
        let tmp = self.backup_path.with_extension("bak.tmp");
        let copied = if durable { crate::util::write_durable(&tmp, bytes) } else { std::fs::write(&tmp, bytes) };
        if copied.is_ok() {
            let _ = std::fs::rename(&tmp, &self.backup_path);
        } else {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    pub fn get(&self, key: &str) -> Option<&J> {
        self.data.get(key)
    }

    pub fn get_or_null(&self, key: &str) -> J {
        self.data.get(key).cloned().unwrap_or(J::Null)
    }

    pub fn array(&self, key: &str) -> Vec<J> {
        self.data.get(key).and_then(J::as_array).cloned().unwrap_or_default()
    }

    pub fn default_of(&self, key: &str) -> J {
        self.defaults.get(key).cloned().unwrap_or(J::Null)
    }

    pub fn all(&self) -> J {
        J::Object(self.data.clone())
    }

    /// Belleği günceller, diske yazmaz; toplu değişikliklerde commit ile tek yazım yapılır.
    pub fn put(&mut self, key: &str, value: J) {
        self.revision += 1;
        self.data.insert(key.to_string(), value);
    }

    /// Bellekteki veri her değiştiğinde artar; veriden türetilen önbellekler bununla geçersiz kılınır.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn remove_key(&mut self, key: &str) {
        self.revision += 1;
        self.data.remove(key);
    }

    pub fn commit(&self) {
        let bytes = to_tab_json(&self.data);
        let mut written = self.written.lock();
        if written.is_some() && *written == written_state(&self.path, &bytes) {
            return;
        }
        match atomic_write(&self.path, &bytes) {
            Ok(()) => {
                *written = written_state(&self.path, &bytes);
                self.save_backup(&bytes, false);
            }
            Err(e) => log::error!("[Store] {} yazılamadı: {e}", self.path.display()),
        }
    }

    pub fn set(&mut self, key: &str, value: J) {
        self.put(key, value);
        self.commit();
    }

    pub fn replace_all(&mut self, map: Map<String, Value>) {
        self.revision += 1;
        self.data = map;
        self.commit();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("neptune-store-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn bozuk_dosya_yedekten_doner() {
        let dir = temp();
        {
            let mut store = Store::open_in(&dir, "lib", json!({"tracks": []}), true);
            store.set("tracks", json!([{"id": "a"}]));
        }
        std::fs::write(dir.join("lib.json"), "{bozuk").unwrap();
        let store = Store::open_in(&dir, "lib", json!({"tracks": []}), true);
        assert_eq!(store.get("tracks").unwrap(), &json!([{"id": "a"}]));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn yedek_de_bozuksa_arsivler_ve_varsayilana_doner() {
        let dir = temp();
        std::fs::write(dir.join("lib.json"), "{bozuk").unwrap();
        std::fs::write(dir.join("lib.json.bak"), "{bozuk").unwrap();
        let store = Store::open_in(&dir, "lib", json!({"tracks": []}), true);
        assert_eq!(store.get("tracks").unwrap(), &json!([]));
        let archived = std::fs::read_dir(&dir)
            .unwrap()
            .any(|e| e.unwrap().file_name().to_string_lossy().contains(".corrupt-"));
        assert!(archived);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn yedek_her_yazimda_ana_dosyayla_ayni_kalir() {
        let dir = temp();
        let mut store = Store::open_in(&dir, "lib", json!({"n": 0}), true);
        for n in 1..4 {
            store.set("n", json!(n));
            assert_eq!(std::fs::read(dir.join("lib.json")).unwrap(), std::fs::read(dir.join("lib.json.bak")).unwrap());
        }
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn degismeyen_icerik_yeniden_yazilmaz_ama_disaridan_degisen_dosya_duzelir() {
        let dir = temp();
        let path = dir.join("s.json");
        let mut store = Store::open_in(&dir, "s", json!({"a": 1}), false);
        store.set("a", json!(2));
        let first = std::fs::metadata(&path).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(30));
        store.set("a", json!(2));
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), first);
        std::fs::write(&path, "{}").unwrap();
        store.set("a", json!(2));
        assert_eq!(read_valid(&path).unwrap()["a"], json!(2));
        std::fs::remove_file(&path).unwrap();
        store.commit();
        assert!(path.exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn dosya_bicimi_electron_store_ile_uyumludur() {
        let dir = temp();
        let mut store = Store::open_in(&dir, "s", json!({"a": 1}), false);
        store.set("b", json!({"c": [1]}));
        let text = std::fs::read_to_string(dir.join("s.json")).unwrap();
        assert_eq!(text, "{\n\t\"a\": 1,\n\t\"b\": {\n\t\t\"c\": [\n\t\t\t1\n\t\t]\n\t}\n}");
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn varsayilanlar_sigdir_birlesir() {
        let dir = temp();
        std::fs::write(dir.join("s.json"), r#"{"nested":{"x":1}}"#).unwrap();
        let store = Store::open_in(&dir, "s", json!({"nested": {"y": 2}, "other": true}), false);
        assert_eq!(store.get("nested").unwrap(), &json!({"x": 1}));
        assert_eq!(store.get("other").unwrap(), &json!(true));
        let _ = std::fs::remove_dir_all(dir);
    }
}
