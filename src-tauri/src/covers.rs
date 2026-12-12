//! Uzak albüm kapaklarını userData/covers altında küçük JPEG dosyaları olarak saklar.
//! track.cover arayüzün yüklediği file:// adresidir, track.coverRemote Discord, yerel API
//! ve yedekler için özgün https adresidir.
use crate::net;
use crate::paths;
use crate::util::{atomic_write, text, truthy, J};
use anyhow::Result;
use futures_util::{stream, StreamExt};
use parking_lot::Mutex;
use regex::Regex;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock};

pub const MAX_COVER_BYTES: usize = 5 * 1024 * 1024;
static LOCAL_COVER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^file://.*/covers/([0-9a-f]{32}\.jpg)$").unwrap());
static INFLIGHT: LazyLock<tokio::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = LazyLock::new(Default::default);

pub fn covers_dir() -> PathBuf {
    paths::user_data().join("covers")
}

pub fn is_remote(value: &str) -> bool {
    let lower = value.get(..8).unwrap_or(value).to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://")
}

pub fn is_local(value: &str) -> bool {
    LOCAL_COVER.is_match(value)
}

pub fn file_url(path: &std::path::Path) -> String {
    url::Url::from_file_path(path).map(|u| u.to_string()).unwrap_or_default()
}

/// Yedeğe yazılacak şarkıda makineye özgü kapak adresini özgün adresle değiştirir.
pub fn to_portable(track: &mut J) {
    if !track.is_object() {
        return;
    }
    if is_local(text(track, "cover")) {
        let remote = track.get("coverRemote").filter(|v| truthy(v)).cloned().unwrap_or(J::Null);
        track["cover"] = remote;
    }
    track.as_object_mut().unwrap().remove("coverRemote");
}

pub fn find_public(cover: &J, tracks: &[J]) -> J {
    let value = cover.as_str().unwrap_or("");
    if !is_local(value) {
        return if truthy(cover) { cover.clone() } else { J::Null };
    }
    tracks
        .iter()
        .find(|t| text(t, "cover") == value && t.get("coverRemote").map(truthy).unwrap_or(false))
        .and_then(|t| t.get("coverRemote").cloned())
        .unwrap_or(J::Null)
}

/// Yalnızca kapak klasörünün içindeki bir dosya yolunu döndürür.
pub fn local_path(cover: &str) -> Option<PathBuf> {
    let caps = LOCAL_COVER.captures(cover)?;
    Some(covers_dir().join(caps[1].to_lowercase()))
}

fn is_available(cover: &str) -> bool {
    local_path(cover).map(|p| file_url(&p).eq_ignore_ascii_case(cover) && p.exists()).unwrap_or(false)
}

fn file_name_for(source: &str) -> String {
    let digest = hex::encode(Sha256::digest(source.as_bytes()));
    format!("{}.jpg", &digest[..32])
}

pub fn encode_jpeg(bytes: &[u8]) -> Option<Vec<u8>> {
    let reader = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok()?;
    let (w, h) = reader.into_dimensions().ok()?;
    if (w as u64) * (h as u64) > 32 * 1024 * 1024 {
        return None;
    }
    let img = image::load_from_memory(bytes).ok()?;
    let resized = img.resize_exact(512, 512, image::imageops::FilterType::Triangle).to_rgb8();
    let mut out = Vec::new();
    let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 78);
    encoder.encode_image(&resized).ok()?;
    Some(out)
}

/// Sunucu reddederse veya içerik görsel değilse Ok(false), ağ hatasında Err döner.
async fn download(source: &str, destination: &PathBuf) -> Result<bool> {
    let response = net::client().get(source).timeout(std::time::Duration::from_secs(8)).send().await?;
    if !response.status().is_success() || !is_remote(response.url().as_str()) {
        return Ok(false);
    }
    let content_type = response.headers().get("content-type").and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
    let length = response.content_length().unwrap_or(0) as usize;
    if !content_type.starts_with("image/") || length > MAX_COVER_BYTES {
        return Ok(false);
    }
    let mut body = response.bytes_stream();
    let mut bytes = Vec::new();
    while let Some(chunk) = body.next().await {
        bytes.extend_from_slice(&chunk?);
        if bytes.len() > MAX_COVER_BYTES {
            return Ok(false);
        }
    }
    if bytes.is_empty() {
        return Ok(false);
    }
    let Some(jpeg) = tokio::task::spawn_blocking(move || encode_jpeg(&bytes)).await? else { return Ok(false) };
    atomic_write(destination, &jpeg)?;
    Ok(true)
}

async fn fetch_to_file(source: &str) -> Result<Option<String>> {
    let destination = covers_dir().join(file_name_for(source));
    let key = destination.to_string_lossy().to_string();
    let gate = INFLIGHT.lock().await.entry(key.clone()).or_default().clone();
    let _guard = gate.lock().await;
    let result = if destination.exists() {
        Ok(Some(file_url(&destination)))
    } else {
        download(source, &destination).await.map(|ok| ok.then(|| file_url(&destination)))
    };
    INFLIGHT.lock().await.remove(&key);
    result
}

/// Yeni şarkı kaydına yayılacak kapak alanları; hata durumunda uzak adres korunur.
pub async fn cache_cover(source: &J) -> J {
    let text_value = source.as_str().unwrap_or("");
    if !is_remote(text_value) {
        return json!({"cover": if truthy(source) { source.clone() } else { J::Null }});
    }
    match fetch_to_file(text_value).await {
        Ok(Some(cover)) => json!({"cover": cover, "coverRemote": text_value}),
        Ok(None) => json!({"cover": text_value}),
        Err(e) => {
            log::warn!("[cover-store] Kapak kaydedilemedi: {e}");
            json!({"cover": text_value})
        }
    }
}

/// Mevcut kayıtlardaki uzak kapakları dosyaya taşır, kaybolan dosyaları onarır.
/// Ağ art arda koparsa tarama durur ve sonraki açılışta kaldığı yerden sürer.
pub async fn migrate_tracks(tracks: Vec<J>, apply: Arc<dyn Fn(HashMap<String, J>) + Send + Sync>) -> J {
    const FLUSH_EVERY: usize = 50;
    const MAX_NETWORK_FAILURES: usize = 8;
    let mut remote_by_local = HashMap::new();
    for t in &tracks {
        let cover = text(t, "cover");
        if is_local(cover) && t.get("coverRemote").map(truthy).unwrap_or(false) {
            remote_by_local.insert(cover.to_string(), text(t, "coverRemote").to_string());
        }
    }
    let mut pending: Vec<(String, Option<String>)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for t in &tracks {
        let cover = text(t, "cover");
        if is_remote(cover) {
            if seen.insert(cover.to_string()) {
                pending.push((cover.to_string(), Some(cover.to_string())));
            }
        } else if is_local(cover) && !is_available(cover) && seen.insert(cover.to_string()) {
            pending.push((cover.to_string(), remote_by_local.get(cover).cloned()));
        }
    }
    let converted = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(AtomicUsize::new(0));
    let failures = Arc::new(AtomicUsize::new(0));
    let aborted = Arc::new(AtomicBool::new(false));
    let changes: Arc<Mutex<HashMap<String, J>>> = Arc::new(Mutex::new(HashMap::new()));
    let record = {
        let changes = changes.clone();
        let apply = apply.clone();
        move |current: &str, fields: J| {
            let batch = {
                let mut map = changes.lock();
                map.insert(current.to_string(), fields);
                if map.len() >= FLUSH_EVERY {
                    Some(std::mem::take(&mut *map))
                } else {
                    None
                }
            };
            if let Some(batch) = batch {
                apply(batch);
            }
        }
    };
    stream::iter(pending)
        .for_each_concurrent(4, |(current, source)| {
            let (converted, failed, failures, aborted, record) = (converted.clone(), failed.clone(), failures.clone(), aborted.clone(), record.clone());
            async move {
                let Some(source) = source else {
                    record(&current, json!({"cover": null, "coverRemote": null}));
                    return;
                };
                let fallback = |record: &dyn Fn(&str, J)| {
                    if current != source {
                        record(&current, json!({"cover": source, "coverRemote": null}));
                    }
                };
                if aborted.load(Ordering::SeqCst) {
                    fallback(&record);
                    return;
                }
                match fetch_to_file(&source).await {
                    Ok(cover) => {
                        failures.store(0, Ordering::SeqCst);
                        if let Some(cover) = cover {
                            converted.fetch_add(1, Ordering::SeqCst);
                            record(&current, json!({"cover": cover, "coverRemote": source}));
                        } else {
                            failed.fetch_add(1, Ordering::SeqCst);
                            fallback(&record);
                        }
                    }
                    Err(_) => {
                        failed.fetch_add(1, Ordering::SeqCst);
                        fallback(&record);
                        if failures.fetch_add(1, Ordering::SeqCst) + 1 >= MAX_NETWORK_FAILURES {
                            aborted.store(true, Ordering::SeqCst);
                        }
                    }
                }
            }
        })
        .await;
    let rest = std::mem::take(&mut *changes.lock());
    if !rest.is_empty() {
        apply(rest);
    }
    json!({"converted": converted.load(Ordering::SeqCst), "failed": failed.load(Ordering::SeqCst), "aborted": aborted.load(Ordering::SeqCst)})
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOCAL: &str = "file:///C:/Users/x/AppData/Roaming/neptune-music/covers/0123456789abcdef0123456789abcdef.jpg";

    #[test]
    fn kapak_turleri() {
        assert!(is_remote("HTTPS://x/y.jpg"));
        assert!(!is_remote("file:///x"));
        assert!(is_local(LOCAL));
        assert!(!is_local("file:///C:/Users/x/covers/kotu.jpg"));
    }

    #[test]
    fn yedek_icin_tasinabilir_kapak() {
        let mut t = json!({"cover": LOCAL, "coverRemote": "https://a/b.jpg"});
        to_portable(&mut t);
        assert_eq!(t, json!({"cover": "https://a/b.jpg"}));
        let mut t = json!({"cover": LOCAL});
        to_portable(&mut t);
        assert_eq!(t, json!({"cover": null}));
        let mut t = json!({"cover": "https://a/b.jpg", "coverRemote": "x"});
        to_portable(&mut t);
        assert_eq!(t, json!({"cover": "https://a/b.jpg"}));
    }

    #[test]
    fn paylasilabilir_kapak() {
        let tracks = vec![json!({"cover": LOCAL, "coverRemote": "https://a/b.jpg"})];
        assert_eq!(find_public(&json!(LOCAL), &tracks), json!("https://a/b.jpg"));
        assert_eq!(find_public(&json!("https://c/d.jpg"), &tracks), json!("https://c/d.jpg"));
        assert_eq!(find_public(&json!(LOCAL), &[]), J::Null);
    }

    #[test]
    fn dosya_adi_eski_surumle_ayni_ozeti_kullanir() {
        // node: crypto.createHash('sha256').update('a').digest('hex').slice(0,32)
        assert_eq!(file_name_for("a"), "ca978112ca1bbdcafac231b39a23dc4d.jpg");
    }

    #[test]
    fn klasor_disi_yol_reddedilir() {
        assert!(local_path("file:///C:/Windows/system32/covers/../x.jpg").is_none());
        assert!(local_path("C:/x.jpg").is_none());
    }

    #[test]
    fn jpeg_512_uretir_ve_gorsel_olmayani_reddeder() {
        let mut png = Vec::new();
        image::DynamicImage::new_rgb8(1000, 500).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let jpeg = encode_jpeg(&png).unwrap();
        let decoded = image::load_from_memory(&jpeg).unwrap();
        assert_eq!((decoded.width(), decoded.height()), (512, 512));
        assert!(encode_jpeg(b"gorsel degil").is_none());
    }
}
