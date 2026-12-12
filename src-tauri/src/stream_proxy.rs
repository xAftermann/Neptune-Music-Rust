//! Akış önerilerini 127.0.0.1 üzerinden oynatıcıya aktaran vekil. CORS ve Range başlıklarını korur.
use crate::util::{now_ms, J};
use anyhow::Result;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderMap, Method, Response, StatusCode};
use axum::routing::any;
use axum::Router;
use parking_lot::Mutex;
use serde_json::json;
use std::collections::HashMap;
use std::sync::LazyLock;

const STREAM_LIFETIME_MS: i64 = 3 * 60 * 60 * 1000;

#[derive(Clone)]
struct Entry {
    url: String,
    headers: Vec<(String, String)>,
    content_type: String,
    expires_at: i64,
}

static STREAMS: LazyLock<Mutex<HashMap<String, Entry>>> = LazyLock::new(Default::default);
static SERVER: tokio::sync::Mutex<Option<(u16, tokio::task::JoinHandle<()>)>> = tokio::sync::Mutex::const_new(None);

pub fn safe_headers(headers: &J) -> Vec<(String, String)> {
    const ALLOWED: [&str; 5] = ["user-agent", "referer", "origin", "accept", "accept-language"];
    headers.as_object().map(|m| m.iter().filter(|(k, _)| ALLOWED.contains(&k.to_lowercase().as_str())).filter_map(|(k, v)| v.as_str().map(|v| (k.clone(), v.to_string()))).collect()).unwrap_or_default()
}

fn cleanup_expired() {
    let now = now_ms();
    STREAMS.lock().retain(|_, e| e.expires_at > now);
}

fn with_cors(builder: axum::http::response::Builder) -> axum::http::response::Builder {
    builder
        .header("Access-Control-Allow-Origin", "*")
        .header("Access-Control-Allow-Headers", "Range")
        .header("Access-Control-Expose-Headers", "Accept-Ranges, Content-Length, Content-Range, Content-Type")
        .header("Cross-Origin-Resource-Policy", "cross-origin")
        .header(header::CACHE_CONTROL, "no-store")
}

async fn handle(method: Method, Path(token): Path<String>, State(_): State<()>, headers: HeaderMap) -> Response<Body> {
    if method == Method::OPTIONS {
        return with_cors(Response::builder()).status(StatusCode::NO_CONTENT).body(Body::empty()).unwrap();
    }
    let entry = STREAMS.lock().get(&token).cloned().filter(|e| e.expires_at >= now_ms());
    let Some(entry) = entry else {
        STREAMS.lock().remove(&token);
        return with_cors(Response::builder()).status(StatusCode::NOT_FOUND).body(Body::from("Stream bulunamadı.")).unwrap();
    };
    let mut request = if method == Method::HEAD { crate::net::client().head(&entry.url) } else { crate::net::client().get(&entry.url) };
    for (k, v) in &entry.headers {
        request = request.header(k, v);
    }
    if let Some(range) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        request = request.header(header::RANGE.as_str(), range);
    }
    let upstream = match request.send().await {
        Ok(r) => r,
        Err(e) => return with_cors(Response::builder()).status(StatusCode::BAD_GATEWAY).body(Body::from(format!("Akış açılamadı: {e}"))).unwrap(),
    };
    let mut builder = with_cors(Response::builder()).status(upstream.status().as_u16());
    for name in ["content-length", "content-range", "accept-ranges", "etag", "last-modified"] {
        if let Some(value) = upstream.headers().get(name).and_then(|v| v.to_str().ok()) {
            builder = builder.header(name, value);
        }
    }
    builder = builder.header(header::CONTENT_TYPE, &entry.content_type);
    builder.body(Body::from_stream(upstream.bytes_stream())).unwrap_or_else(|_| Response::new(Body::empty()))
}

async fn start() -> Result<u16> {
    let mut server = SERVER.lock().await;
    if let Some((port, _)) = server.as_ref() {
        return Ok(*port);
    }
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
    let port = listener.local_addr()?.port();
    let app = Router::new().route("/stream/{token}", any(handle)).with_state(());
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    *server = Some((port, task));
    Ok(port)
}

pub async fn register(url: &str, headers: &J, content_type: Option<String>) -> Result<String> {
    cleanup_expired();
    let port = start().await?;
    let forwarded = safe_headers(headers);
    let mut upstream_type = content_type;
    if upstream_type.is_none() {
        let mut probe = crate::net::client().get(url).header("range", "bytes=0-0").timeout(std::time::Duration::from_secs(2));
        for (k, v) in &forwarded {
            probe = probe.header(k, v);
        }
        if let Ok(resp) = probe.send().await {
            if resp.status().is_success() {
                upstream_type = resp.headers().get("content-type").and_then(|v| v.to_str().ok()).map(str::to_string);
            }
        }
    }
    use rand::RngCore;
    let mut bytes = [0u8; 24];
    rand::rng().fill_bytes(&mut bytes);
    let token = hex::encode(bytes);
    STREAMS.lock().insert(token.clone(), Entry { url: url.to_string(), headers: forwarded, content_type: upstream_type.unwrap_or_else(|| "audio/webm".into()), expires_at: now_ms() + STREAM_LIFETIME_MS });
    Ok(format!("http://127.0.0.1:{port}/stream/{token}"))
}

pub fn stop() {
    STREAMS.lock().clear();
    if let Ok(mut server) = SERVER.try_lock() {
        if let Some((_, task)) = server.take() {
            task.abort();
        }
    }
}

#[allow(dead_code)]
fn unused() -> J {
    json!(null)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yalnizca_guvenli_basliklar_iletilir() {
        let out = safe_headers(&json!({"User-Agent": "x", "Cookie": "gizli", "Referer": "r", "Authorization": "t"}));
        assert_eq!(out.len(), 2);
        assert!(out.iter().all(|(k, _)| k != "Cookie" && k != "Authorization"));
    }
}
