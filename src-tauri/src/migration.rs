//! Electron sürümünün localStorage verisini (ses seviyesi, son görünüm, yasal onay vb.) WebView2'ye
//! taşır. Chromium verisi LevelDB'de durur; özgün klasöre dokunmadan geçici kopyadan okunur.
use crate::paths;
use crate::windows;
use serde_json::Map;
use std::path::Path;

const MARKER: &str = "__neptune_ls_migrated_v27";

fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)?.flatten() {
        if entry.file_type()?.is_file() && entry.file_name() != "LOCK" {
            std::fs::copy(entry.path(), to.join(entry.file_name()))?;
        }
    }
    Ok(())
}

/// Chromium değer biçimi: ilk bayt 0 ise UTF-16LE, 1 ise Latin-1.
pub fn decode_value(raw: &[u8]) -> Option<String> {
    let (&format, rest) = raw.split_first()?;
    match format {
        0 => {
            let units: Vec<u16> = rest.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            String::from_utf16(&units).ok()
        }
        1 => Some(rest.iter().map(|b| *b as char).collect()),
        _ => None,
    }
}

/// Anahtar biçimi: `_<köken>\0<biçim baytı><anahtar>`; yalnızca file:// kökeni alınır.
pub fn decode_key(raw: &[u8]) -> Option<String> {
    let rest = raw.strip_prefix(b"_file://\0")?;
    decode_value(rest)
}

pub fn read_electron_local_storage(user_data: &Path) -> Map<String, serde_json::Value> {
    let mut out = Map::new();
    let source = user_data.join("Local Storage").join("leveldb");
    if !source.exists() {
        return out;
    }
    let temp = std::env::temp_dir().join(format!("neptune-ls-{}", uuid::Uuid::new_v4().simple()));
    if copy_dir(&source, &temp).is_ok() {
        let mut options = rusty_leveldb::Options::default();
        options.create_if_missing = false;
        if let Ok(mut db) = rusty_leveldb::DB::open(&temp, options) {
            if let Ok(mut iter) = db.new_iter() {
                use rusty_leveldb::LdbIterator;
                while let Some((key, value)) = LdbIterator::next(&mut iter) {
                    if let (Some(k), Some(v)) = (decode_key(&key), decode_value(&value)) {
                        out.insert(k, serde_json::Value::String(v));
                    }
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&temp);
    out
}

pub fn seed_script(values: &Map<String, serde_json::Value>) -> String {
    let data = serde_json::to_string(values).unwrap_or_else(|_| "{}".into());
    format!(
        "try {{ if (!localStorage.getItem('{MARKER}')) {{ const seed = {data}; for (const key of Object.keys(seed)) {{ if (localStorage.getItem(key) === null) localStorage.setItem(key, seed[key]); }} localStorage.setItem('{MARKER}', '1'); }} }} catch (error) {{ console.warn('[migration]', error); }}"
    )
}

pub fn prepare_local_storage_seed() {
    let values = read_electron_local_storage(&paths::user_data());
    if !values.is_empty() {
        windows::set_local_storage_seed(Some(seed_script(&values)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deger_cozumleme() {
        assert_eq!(decode_value(&[1, b'8', b'0']).as_deref(), Some("80"));
        assert_eq!(decode_value(&[0, 0x5F, 0x01, 0x20, 0x00]).as_deref(), Some("ş "));
        assert_eq!(decode_value(&[7, 1]), None);
        assert_eq!(decode_value(&[]), None);
    }

    #[test]
    fn anahtar_yalnizca_file_kokeninden() {
        let mut key = b"_file://\0\x01".to_vec();
        key.extend_from_slice(b"neptune_volume");
        assert_eq!(decode_key(&key).as_deref(), Some("neptune_volume"));
        assert_eq!(decode_key(b"_https://x.com\0\x01a"), None);
        assert_eq!(decode_key(b"META:file://"), None);
    }

    #[test]
    fn tohum_betigi_var_olan_degeri_ezmez() {
        let mut values = Map::new();
        values.insert("a".to_string(), serde_json::json!("1"));
        let script = seed_script(&values);
        assert!(script.contains("localStorage.getItem(key) === null"));
        assert!(script.contains(MARKER));
    }
}
