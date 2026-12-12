//! Arayüz dosyalarını ve yerel medyayı aynı kökenden sunar. Medya aynı kökenden geldiği için
//! Web Audio grafiği sessizleşmez, canvas kirlenmez. Sarma için Range isteği desteklenir.
use percent_encoding::percent_decode_str;
use std::borrow::Cow;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use tauri::http::{header, Request, Response, StatusCode};
use tauri::{AppHandle, Runtime, UriSchemeContext, UriSchemeResponder};

pub const MEDIA_PREFIX: &str = "/__media/";
pub const PLUGIN_SCRIPT_PREFIX: &str = "/__plugin/";
/// Tek yanıttaki en fazla medya verisi; oynatıcı devamını yeni Range isteğiyle alır.
const MAX_CHUNK: u64 = 4 * 1024 * 1024;

pub fn mime_for(path: &str) -> Option<&'static str> {
    let ext = path.rsplit('.').next()?.to_ascii_lowercase();
    Some(match ext.as_str() {
        "mp3" => "audio/mpeg",
        "flac" => "audio/flac",
        "wav" => "audio/wav",
        "m4a" | "aac" => "audio/mp4",
        "opus" | "ogg" => "audio/ogg",
        "wma" => "audio/x-ms-wma",
        "webm" => "video/webm",
        "mp4" => "video/mp4",
        "mkv" => "video/x-matroska",
        "mov" => "video/quicktime",
        "jpg" | "jpeg" => "image/jpeg",
        "png" => "image/png",
        "webp" => "image/webp",
        "gif" => "image/gif",
        "bmp" => "image/bmp",
        "svg" => "image/svg+xml",
        _ => return None,
    })
}

/// `C:\yol`, `file:///C:/yol` veya yüzde kodlu biçimi gerçek dosya yoluna çevirir.
pub fn resolve_media_target(encoded: &str) -> Option<PathBuf> {
    let decoded = percent_decode_str(encoded).decode_utf8().ok()?.to_string();
    if decoded.starts_with("file:") {
        return url::Url::parse(&decoded).ok()?.to_file_path().ok();
    }
    let path = PathBuf::from(&decoded);
    path.is_absolute().then_some(path)
}

#[derive(Debug, PartialEq)]
pub struct ByteRange {
    pub start: u64,
    pub end: u64,
}

/// `bytes=a-b`, `bytes=a-` ve `bytes=-n` biçimlerini çözer; yanıtı parçaya böler.
pub fn parse_range(header: &str, size: u64) -> Option<ByteRange> {
    let spec = header.trim().strip_prefix("bytes=")?.split(',').next()?.trim();
    let (a, b) = spec.split_once('-')?;
    if size == 0 {
        return None;
    }
    let (start, end) = if a.is_empty() {
        let suffix: u64 = b.parse().ok()?;
        (size.saturating_sub(suffix), size - 1)
    } else {
        let start: u64 = a.parse().ok()?;
        let end = if b.is_empty() { size - 1 } else { b.parse::<u64>().ok()?.min(size - 1) };
        (start, end)
    };
    if start > end || start >= size {
        return None;
    }
    Some(ByteRange { start, end: end.min(start + MAX_CHUNK - 1) })
}

fn plain(status: StatusCode) -> Response<Cow<'static, [u8]>> {
    Response::builder().status(status).body(Cow::Borrowed(&[][..])).unwrap()
}

pub fn serve_media(target: &str, range: Option<&str>) -> Response<Cow<'static, [u8]>> {
    let Some(path) = resolve_media_target(target) else { return plain(StatusCode::BAD_REQUEST) };
    let path_text = path.to_string_lossy().to_string();
    // Yalnızca medya ve görsel türleri sunulur; arayüz bu yolla rastgele dosya okuyamaz.
    let Some(mime) = mime_for(&path_text) else { return plain(StatusCode::FORBIDDEN) };
    let Ok(mut file) = std::fs::File::open(&path) else { return plain(StatusCode::NOT_FOUND) };
    let Ok(meta) = file.metadata() else { return plain(StatusCode::NOT_FOUND) };
    if !meta.is_file() {
        return plain(StatusCode::NOT_FOUND);
    }
    let size = meta.len();
    let builder = Response::builder().header(header::CONTENT_TYPE, mime).header(header::ACCEPT_RANGES, "bytes").header(header::CACHE_CONTROL, "no-cache");
    if let Some(value) = range {
        let Some(r) = parse_range(value, size) else {
            return Response::builder().status(StatusCode::RANGE_NOT_SATISFIABLE).header(header::CONTENT_RANGE, format!("bytes */{size}")).body(Cow::Borrowed(&[][..])).unwrap();
        };
        let mut buf = vec![0u8; (r.end - r.start + 1) as usize];
        if file.seek(SeekFrom::Start(r.start)).is_err() || file.read_exact(&mut buf).is_err() {
            return plain(StatusCode::INTERNAL_SERVER_ERROR);
        }
        return builder.status(StatusCode::PARTIAL_CONTENT).header(header::CONTENT_RANGE, format!("bytes {}-{}/{size}", r.start, r.end)).header(header::CONTENT_LENGTH, buf.len()).body(Cow::Owned(buf)).unwrap();
    }
    let mut buf = Vec::with_capacity(size as usize);
    if file.read_to_end(&mut buf).is_err() {
        return plain(StatusCode::INTERNAL_SERVER_ERROR);
    }
    builder.status(StatusCode::OK).header(header::CONTENT_LENGTH, buf.len()).body(Cow::Owned(buf)).unwrap()
}

/// `<id>.js` isteğine eklenti betiğini aynı kökenden verir. Yalnızca çalışmasına izin verilen eklentiler
/// sunulur ve yanıt saklanmaz; her etkinleştirme diskteki güncel, yeniden taranmış içeriği alır.
pub fn serve_plugin_script(file: &str) -> Response<Cow<'static, [u8]>> {
    let Some(body) = file.strip_suffix(".js").and_then(crate::plugins::runnable_script) else { return plain(StatusCode::FORBIDDEN) };
    Response::builder().status(StatusCode::OK).header(header::CONTENT_TYPE, "text/javascript; charset=utf-8").header(header::CACHE_CONTROL, "no-store").header(header::X_CONTENT_TYPE_OPTIONS, "nosniff").body(Cow::Owned(body.into_bytes())).unwrap()
}

fn serve_asset<R: Runtime>(app: &AppHandle<R>, path: &str) -> Response<Cow<'static, [u8]>> {
    let clean = if path == "/" { "/index.html" } else { path };
    let decoded = percent_decode_str(clean).decode_utf8_lossy().to_string();
    match app.asset_resolver().get(decoded) {
        Some(asset) => Response::builder().status(StatusCode::OK).header(header::CONTENT_TYPE, asset.mime_type.clone()).body(Cow::Owned(asset.bytes)).unwrap(),
        None => plain(StatusCode::NOT_FOUND),
    }
}

pub fn handler<R: Runtime>(ctx: UriSchemeContext<'_, R>, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let path = request.uri().path().to_string();
    if let Some(target) = path.strip_prefix(MEDIA_PREFIX) {
        let target = target.to_string();
        let range = request.headers().get(header::RANGE).and_then(|v| v.to_str().ok()).map(str::to_string);
        tauri::async_runtime::spawn_blocking(move || responder.respond(serve_media(&target, range.as_deref())));
        return;
    }
    if let Some(file) = path.strip_prefix(PLUGIN_SCRIPT_PREFIX) {
        let file = file.to_string();
        tauri::async_runtime::spawn_blocking(move || responder.respond(serve_plugin_script(&file)));
        return;
    }
    if path == crate::dialogs::ERROR_PAGE_PATH {
        let page = Response::builder().status(200).header(header::CONTENT_TYPE, "text/html; charset=utf-8").body(crate::dialogs::error_page().into_bytes()).unwrap();
        responder.respond(page);
        return;
    }
    responder.respond(serve_asset(ctx.app_handle(), &path));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aralik_cozumleme() {
        assert_eq!(parse_range("bytes=0-99", 1000), Some(ByteRange { start: 0, end: 99 }));
        assert_eq!(parse_range("bytes=900-", 1000), Some(ByteRange { start: 900, end: 999 }));
        assert_eq!(parse_range("bytes=-100", 1000), Some(ByteRange { start: 900, end: 999 }));
        assert_eq!(parse_range("bytes=0-5000", 1000), Some(ByteRange { start: 0, end: 999 }));
        assert_eq!(parse_range("bytes=1000-", 1000), None);
        assert_eq!(parse_range("bytes=5-1", 1000), None);
        assert_eq!(parse_range("kotu", 1000), None);
        assert_eq!(parse_range("bytes=0-", 0), None);
    }

    #[test]
    fn buyuk_aralik_parcalanir() {
        let size = 100 * 1024 * 1024;
        assert_eq!(parse_range("bytes=0-", size), Some(ByteRange { start: 0, end: MAX_CHUNK - 1 }));
    }

    #[test]
    fn hedef_yol_cozumleme() {
        let encoded = crate::net::encode_component("file:///C:/M%C3%BCzik/a%20b.mp3");
        assert_eq!(resolve_media_target(&encoded).unwrap(), PathBuf::from(r"C:\Müzik\a b.mp3"));
        let encoded = crate::net::encode_component(r"C:\Müzik\a b.mp3");
        assert_eq!(resolve_media_target(&encoded).unwrap(), PathBuf::from(r"C:\Müzik\a b.mp3"));
        assert!(resolve_media_target("goreli%2Fyol.mp3").is_none());
    }

    #[test]
    fn yalnizca_medya_turleri_sunulur() {
        let dir = std::env::temp_dir().join(format!("neptune-proto-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let secret = dir.join("library.json");
        std::fs::write(&secret, b"{}").unwrap();
        let audio = dir.join("a.mp3");
        std::fs::write(&audio, b"0123456789").unwrap();
        let enc = |p: &std::path::Path| crate::net::encode_component(&p.to_string_lossy());
        assert_eq!(serve_media(&enc(&secret), None).status(), StatusCode::FORBIDDEN);
        assert_eq!(serve_media(&enc(&dir.join("yok.mp3")), None).status(), StatusCode::NOT_FOUND);
        let full = serve_media(&enc(&audio), None);
        assert_eq!(full.status(), StatusCode::OK);
        assert_eq!(full.body().len(), 10);
        let part = serve_media(&enc(&audio), Some("bytes=2-4"));
        assert_eq!(part.status(), StatusCode::PARTIAL_CONTENT);
        assert_eq!(&part.body()[..], b"234");
        assert_eq!(part.headers().get(header::CONTENT_RANGE).unwrap(), "bytes 2-4/10");
        assert_eq!(serve_media(&enc(&audio), Some("bytes=50-")).status(), StatusCode::RANGE_NOT_SATISFIABLE);
        let _ = std::fs::remove_dir_all(dir);
    }
}
