//! JavaScript arka ucundan taşınan dinamik veri kuralları için yardımcılar.
//! Şarkı ve ayar kayıtları eski sürümlerden gelen bilinmeyen alanları koruyabilsin
//! diye serde_json::Value olarak tutulur.
use anyhow::{anyhow, bail, Result};
use serde_json::{json, Map, Value};
use std::path::{Path, PathBuf};

pub type J = Value;

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// `value[key]` metinse döndürür, değilse boş metin.
pub fn text<'a>(value: &'a J, key: &str) -> &'a str {
    value.get(key).and_then(J::as_str).unwrap_or("")
}

/// YouTube'un otomatik oluşturduğu sanatçı kanalları "Tarkan - Topic" gibi adlar taşır;
/// kütüphanede ve söz aramasında bu ek sanatçı adının parçası değildir.
pub fn clean_channel_artist(name: &str) -> String {
    let trimmed = name.trim();
    for suffix in [" - Topic", " – Topic"] {
        if let Some(stripped) = trimmed.strip_suffix(suffix) {
            if !stripped.trim().is_empty() {
                return stripped.trim().to_string();
            }
        }
    }
    trimmed.to_string()
}

pub fn opt_text(value: &J, key: &str) -> Option<String> {
    match value.get(key).and_then(J::as_str) {
        Some(s) if !s.is_empty() => Some(s.to_string()),
        _ => None,
    }
}

/// JavaScript doğruluk kuralı.
pub fn truthy(value: &J) -> bool {
    match value {
        J::Null => false,
        J::Bool(b) => *b,
        J::Number(n) => n.as_f64().map(|f| f != 0.0 && !f.is_nan()).unwrap_or(false),
        J::String(s) => !s.is_empty(),
        _ => true,
    }
}

pub fn flag(value: &J, key: &str) -> bool {
    value.get(key).map(truthy).unwrap_or(false)
}

pub fn number(value: &J, key: &str) -> Option<f64> {
    value.get(key).and_then(J::as_f64).filter(|f| f.is_finite())
}

/// `{...target, ...patch}` birleşimi.
pub fn assign(target: &mut J, patch: &J) {
    if let (Some(t), Some(p)) = (target.as_object_mut(), patch.as_object()) {
        for (k, v) in p {
            t.insert(k.clone(), v.clone());
        }
    }
}

pub fn merged(target: &J, patch: &J) -> J {
    let mut out = target.clone();
    assign(&mut out, patch);
    out
}

pub fn pick(value: &J, keys: &[&str]) -> J {
    let mut out = Map::new();
    for key in keys {
        if let Some(v) = value.get(*key) {
            out.insert((*key).to_string(), v.clone());
        }
    }
    J::Object(out)
}

/// Çağrı argümanı; eksikse Null.
pub fn arg(args: &[J], index: usize) -> J {
    args.get(index).cloned().unwrap_or(J::Null)
}

pub fn utf16_len(s: &str) -> usize {
    s.encode_utf16().count()
}

pub fn bounded_string(value: &J, name: &str, min: usize, max: usize) -> Result<String> {
    let Some(s) = value.as_str() else { bail!("{name} geçersiz.") };
    let len = utf16_len(s);
    if len < min || len > max {
        bail!("{name} geçersiz.");
    }
    Ok(s.trim().to_string())
}

pub fn http_url(value: &J, name: &str) -> Result<String> {
    let text = bounded_string(value, name, 1, 2048)?;
    let parsed = url::Url::parse(&text).map_err(|_| anyhow!("{name} geçersiz."))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        bail!("{name} yalnızca HTTP/HTTPS olabilir.");
    }
    Ok(parsed.to_string())
}

pub fn valid_id(value: &J, name: &str) -> Result<String> {
    let text = bounded_string(value, name, 1, 160)?;
    let ok = text
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '~' | '-'));
    if !ok || text.is_empty() {
        bail!("{name} geçersiz.");
    }
    Ok(text)
}

pub fn plain_object<'a>(value: &'a J, name: &str) -> Result<&'a J> {
    if value.is_object() {
        Ok(value)
    } else {
        bail!("{name} geçersiz.")
    }
}

/// Dosya hatalarını arayüzdeki kullanıcı mesajı eşleştirmesinin tanıdığı biçime çevirir.
pub fn io_message(error: &std::io::Error, path: &Path) -> anyhow::Error {
    use std::io::ErrorKind as K;
    let code = match error.kind() {
        K::NotFound => "ENOENT: no such file or directory",
        K::PermissionDenied => "EACCES: permission denied",
        K::StorageFull => "ENOSPC: no space left on device",
        K::AlreadyExists => "EEXIST: file already exists",
        _ => "",
    };
    if code.is_empty() {
        anyhow!("{error}: {}", path.display())
    } else {
        anyhow!("{code}, {}", path.display())
    }
}

pub trait IoContext<T> {
    fn at(self, path: &Path) -> Result<T>;
}

impl<T> IoContext<T> for std::io::Result<T> {
    fn at(self, path: &Path) -> Result<T> {
        self.map_err(|e| io_message(&e, path))
    }
}

/// Veriyi diske gerçekten yazılmış olarak bırakır. `sync_all` olmadan elektrik kesilmesi ya da
/// düzensiz kapanıştan sonra NTFS dosyayı sıfır baytla dolu bırakabiliyor; yeniden adlandırma
/// bu yüzden her zaman diske yazma bittikten sonra yapılır.
pub fn write_durable(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut file = std::fs::File::create(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// Windows'ta başka bir süreç dosyayı kısa süreliğine kilitleyebildiği için
/// (ör. virüs tarayıcı) yeniden adlandırma birkaç kez denenir.
pub fn atomic_write(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = path.with_extension(format!(
        "{}.{}.tmp",
        path.extension().and_then(|e| e.to_str()).unwrap_or("dat"),
        uuid::Uuid::new_v4().simple()
    ));
    write_durable(&tmp, bytes)?;
    let mut last = None;
    for attempt in 0..8u64 {
        match std::fs::rename(&tmp, path) {
            Ok(()) => return Ok(()),
            Err(e) => {
                last = Some(e);
                std::thread::sleep(std::time::Duration::from_millis(15 * (attempt + 1)));
            }
        }
    }
    let _ = std::fs::remove_file(&tmp);
    Err(last.unwrap())
}

/// JSON.stringify(value, null, '\t') ile aynı girinti; eski sürümle uyumlu dosya üretir.
pub fn to_tab_json(value: &J) -> Vec<u8> {
    use serde::Serialize;
    let mut out = Vec::with_capacity(1024);
    let fmt = serde_json::ser::PrettyFormatter::with_indent(b"\t");
    let mut ser = serde_json::Serializer::with_formatter(&mut out, fmt);
    value.serialize(&mut ser).expect("JSON yazılamadı");
    out
}

pub fn file_exists(path: &str) -> bool {
    !path.is_empty() && Path::new(path).exists()
}

pub fn value_exists(value: &J, key: &str) -> bool {
    value.get(key).and_then(J::as_str).map(file_exists).unwrap_or(false)
}

pub fn ext_of(path: &str) -> String {
    Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| format!(".{e}"))
        .unwrap_or_default()
}

pub fn stem_of(path: &str) -> String {
    Path::new(path).file_stem().and_then(|e| e.to_str()).unwrap_or("").to_string()
}

pub fn basename(path: &str) -> String {
    Path::new(path).file_name().and_then(|e| e.to_str()).unwrap_or("").to_string()
}

pub fn path_string(path: &Path) -> String {
    path.to_string_lossy().to_string()
}

pub fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') { '_' } else { c })
        .collect()
}

pub fn is_inside(root: &Path, file: &Path) -> bool {
    match file.strip_prefix(root) {
        Ok(rel) => !rel.as_os_str().is_empty(),
        Err(_) => false,
    }
}

/// Windows'ta canonicalize \\?\ önekli yol döndürür; karşılaştırma için temizlenir.
pub fn real_path(path: &Path) -> std::io::Result<PathBuf> {
    let p = std::fs::canonicalize(path)?;
    let s = p.to_string_lossy();
    Ok(match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => p,
    })
}

pub fn ok_true() -> J {
    json!(true)
}

/// JS Math.round: .5 değerini yukarı yuvarlar.
pub fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

/// Tam sayıya denk gelen ondalık değerleri tam sayı olarak yazar (JS sayı biçimi).
pub fn num(v: f64) -> J {
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 9.0e15 {
        json!(v as i64)
    } else {
        json!(v)
    }
}

#[cfg(windows)]
pub fn hide_console(cmd: &mut tokio::process::Command) {
    cmd.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
pub fn hide_console(_cmd: &mut tokio::process::Command) {}

#[cfg(windows)]
pub fn hide_console_std(cmd: &mut std::process::Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000);
}

#[cfg(not(windows))]
pub fn hide_console_std(_cmd: &mut std::process::Command) {}

#[cfg(test)]
mod channel_artist_tests {
    use super::clean_channel_artist;

    #[test]
    fn otomatik_kanal_eki_sanatci_adindan_atilir() {
        assert_eq!(clean_channel_artist("Tarkan - Topic"), "Tarkan");
        assert_eq!(clean_channel_artist("Özlem Özdil – Topic "), "Özlem Özdil");
        assert_eq!(clean_channel_artist("Topic"), "Topic");
        assert_eq!(clean_channel_artist("Hot Topic Band"), "Hot Topic Band");
    }
}

#[cfg(test)]
mod durable_write_tests {
    use super::*;

    #[test]
    fn atomic_write_dosyayi_eksiksiz_yazar_ve_gecici_dosya_birakmaz() {
        let dir = std::env::temp_dir().join(format!("nm-durable-{}", uuid::Uuid::new_v4().simple()));
        let path = dir.join("ayar.json");
        atomic_write(&path, b"{\"a\":1}").unwrap();
        atomic_write(&path, b"{\"a\":2}").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"{\"a\":2}");
        let kalan = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(kalan, 1, "gecici dosya kalmamali");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_durable_ustune_yazar() {
        let dir = std::env::temp_dir().join(format!("nm-durable-{}", uuid::Uuid::new_v4().simple()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("x.bin");
        write_durable(&path, b"uzun uzun veri").unwrap();
        write_durable(&path, b"kisa").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"kisa");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
