//! electron-store ile aynı dosya biçimini kullanan kalıcı JSON deposu.
//! Eski sürümün SafeStore davranışı korunur: bozuk dosya .bak dosyasından döner,
//! yedek de bozuksa arşivlenip varsayılanlarla yeniden başlar.
use crate::paths;
use crate::util::{atomic_write, now_ms, to_tab_json, J};
use serde_json::{Map, Value};
use std::path::{Path, PathBuf};

pub struct Store {
    pub path: PathBuf,
    backup_path: PathBuf,
    data: Map<String, Value>,
    defaults: Map<String, Value>,
    keep_backup: bool,
}

fn read_valid(path: &Path) -> Option<Map<String, Value>> {
    let text = std::fs::read(path).ok()?;
    let text = String::from_utf8_lossy(&text);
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
        let store = Self { path, backup_path, data, defaults, keep_backup };
        store.save_backup();
        store
    }

    fn save_backup(&self) {
        if !self.keep_backup || read_valid(&self.path).is_none() {
            return;
        }
        let tmp = self.backup_path.with_extension("bak.tmp");
        let copied = std::fs::read(&self.path).and_then(|bytes| crate::util::write_durable(&tmp, &bytes));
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
        self.data.insert(key.to_string(), value);
    }

    pub fn remove_key(&mut self, key: &str) {
        self.data.remove(key);
    }

    pub fn commit(&self) {
        let bytes = to_tab_json(&J::Object(self.data.clone()));
        match atomic_write(&self.path, &bytes) {
            Ok(()) => self.save_backup(),
            Err(e) => log::error!("[Store] {} yazılamadı: {e}", self.path.display()),
        }
    }

    pub fn set(&mut self, key: &str, value: J) {
        self.put(key, value);
        self.commit();
    }

    pub fn replace_all(&mut self, map: Map<String, Value>) {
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
