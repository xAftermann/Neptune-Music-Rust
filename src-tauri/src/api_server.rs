//! Yerel HTTP/SSE/WebSocket API. Sunucu yalnızca 127.0.0.1'e bağlanır.
use crate::core::*;
use crate::records::{history, smart_rules};
use crate::util::{flag, js_round, merged, opt_text, text, truthy, J};
use crate::{covers, events, library, lyrics, misc, playlists, presence, recommendations, settings, share_center, spotify_compat, toolkit, windows};
use anyhow::{anyhow, Result};
use axum::body::{to_bytes, Body};
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{FromRequest, Request};
use axum::http::{header, HeaderMap, HeaderValue, Method};
use axum::response::Response;
use axum::Router;
use base64::Engine;
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use regex::Regex;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::LazyLock;
use tokio::sync::{broadcast as bus, oneshot};

const HOST: &str = "127.0.0.1";
const MAX_BODY_BYTES: usize = 5 * 1024 * 1024;
const DASHBOARD: &str = include_str!("../templates/dashboard.html");
const OVERLAY: &str = include_str!("../templates/obs-overlay.html");
const SWAGGER: &str = include_str!("../templates/swagger.html");
const OPENAPI: &str = include_str!("../templates/openapi.json");
const USERSCRIPT: &str = include_str!("../templates/discord-web-userscript.js");
const ROUTES: &str = include_str!("../templates/api-routes.json");
const PUBLIC: [&str; 11] = ["/api/ping", "/api/openapi.json", "/api/docs", "/api/discord-rpc/userscript.js", "/api/discord-rpc/activity", "/api/discord-rpc/status", "/api/playback/cover", "/overlay", "/api/overlay", "/api/overlay/state", "/api/overlay/now-playing"];

/// Durum kodlu API hatası; diğer hatalar 500 ve genel mesajla döner.
#[derive(Debug)]
struct Http(u16, String);
impl std::fmt::Display for Http {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.1)
    }
}
impl std::error::Error for Http {}

fn bad(message: impl Into<String>) -> anyhow::Error {
    Http(400, message.into()).into()
}
fn not_found(message: impl Into<String>) -> anyhow::Error {
    Http(404, message.into()).into()
}
fn conflict(message: impl Into<String>) -> anyhow::Error {
    Http(409, message.into()).into()
}
fn forbidden(message: impl Into<String>) -> anyhow::Error {
    Http(403, message.into()).into()
}

#[derive(Default)]
struct Server {
    port: Option<u16>,
    task: Option<tokio::task::JoinHandle<()>>,
}

static SERVER: LazyLock<Mutex<Server>> = LazyLock::new(Default::default);
static EVENTS: LazyLock<bus::Sender<(String, J)>> = LazyLock::new(|| bus::channel(256).0);
static QUERIES: LazyLock<Mutex<HashMap<u64, oneshot::Sender<Result<J, String>>>>> = LazyLock::new(Default::default);
static QUERY_SEQ: AtomicU64 = AtomicU64::new(0);
static STARTED_AT: LazyLock<std::time::Instant> = LazyLock::new(std::time::Instant::now);

pub fn broadcast(event: &str, data: J) {
    let _ = EVENTS.send((event.to_string(), data));
}

pub fn is_running() -> bool {
    SERVER.lock().port.is_some()
}

pub fn port() -> J {
    SERVER.lock().port.map(|p| json!(p)).unwrap_or(J::Null)
}

fn active_port() -> u16 {
    SERVER.lock().port.unwrap_or(1437)
}

pub fn resolve_query(result: &J) {
    let Some(id) = result.get("id").and_then(J::as_u64) else { return };
    if let Some(sender) = QUERIES.lock().remove(&id) {
        let value = if flag(result, "ok") { Ok(result.get("result").cloned().unwrap_or(J::Null)) } else { Err(opt_text(result, "error").unwrap_or_else(|| "Arayüz hatası.".into())) };
        let _ = sender.send(value);
    }
}

async fn ask_renderer(kind: &str) -> Result<J> {
    let id = QUERY_SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    let (tx, rx) = oneshot::channel();
    QUERIES.lock().insert(id, tx);
    events::main("api:query", json!({"id": id, "type": kind, "payload": {}}));
    match tokio::time::timeout(std::time::Duration::from_secs(3), rx).await {
        Ok(Ok(Ok(value))) => Ok(value),
        Ok(Ok(Err(message))) => Err(anyhow!(message)),
        _ => {
            QUERIES.lock().remove(&id);
            Err(anyhow!("Arayüzden yanıt alınamadı."))
        }
    }
}

fn send_command(action: &str, payload: J) {
    events::main("api:command", json!({"action": action, "payload": payload}));
}

fn simple_command(name: &str) -> Option<&'static str> {
    Some(match name {
        "play" => "play",
        "pause" => "pause",
        "playpause" => "playPause",
        "next" => "next",
        "previous" | "prev" => "prev",
        "stop" => "stop",
        "mute" => "mute",
        "volume-up" => "volumeUp",
        "volume-down" => "volumeDown",
        _ => return None,
    })
}

fn to_number(value: Option<&J>) -> f64 {
    match value {
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => {
            let t = s.trim();
            if t.is_empty() {
                0.0
            } else {
                t.parse().unwrap_or(f64::NAN)
            }
        }
        Some(J::Bool(b)) => f64::from(*b),
        Some(J::Null) => 0.0,
        _ => f64::NAN,
    }
}

// ---- Doğrulama ------------------------------------------------------------------------------
fn object_body(value: &J) -> Result<&J> {
    if value.is_object() {
        Ok(value)
    } else {
        Err(bad("Gövde bir JSON nesnesi olmalı."))
    }
}

fn required_text(value: Option<&J>, name: &str, max: usize) -> Result<String> {
    let text = value.and_then(J::as_str).unwrap_or("");
    if text.trim().is_empty() || text.encode_utf16().count() > max {
        return Err(bad(format!("{name} 1-{max} karakter olmalı.")));
    }
    Ok(text.trim().to_string())
}

fn required_id(value: Option<&J>, name: &str) -> Result<String> {
    let text = required_text(value, name, 160)?;
    if !text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | ':' | '~' | '-')) {
        return Err(bad(format!("{name} geçersiz.")));
    }
    Ok(text)
}

struct Ctx {
    params: Vec<String>,
    body: J,
    query: HashMap<String, String>,
    token_valid: bool,
}

impl Ctx {
    fn q(&self, key: &str) -> Option<&str> {
        self.query.get(key).map(String::as_str)
    }

    fn param(&self, index: usize) -> J {
        json!(self.params.get(index).cloned().unwrap_or_default())
    }

    fn p(&self, index: usize) -> &str {
        self.params.get(index).map(String::as_str).unwrap_or("")
    }

    fn wants_show(&self) -> bool {
        let yes = |k: &str| matches!(self.q(k), Some("1") | Some("true"));
        self.body.get("show") == Some(&json!(true)) || self.body.get("visible") == Some(&json!(true)) || yes("show") || yes("visible")
    }

    fn page(&self, items: Vec<J>, key: &str) -> Result<J> {
        let parse = |raw: Option<&str>, name: &str, min: u64, max: u64| -> Result<Option<u64>> {
            let Some(raw) = raw else { return Ok(None) };
            let invalid = || bad(format!("{name} {min}-{max} arasında tam sayı olmalı."));
            if raw.is_empty() || !raw.bytes().all(|b| b.is_ascii_digit()) {
                return Err(invalid());
            }
            let value: u64 = raw.parse().map_err(|_| invalid())?;
            if value < min || value > max {
                return Err(invalid());
            }
            Ok(Some(value))
        };
        let offset = parse(self.q("offset"), "offset", 0, 1_000_000)?.unwrap_or(0) as usize;
        let limit = parse(self.q("limit"), "limit", 1, 200)?;
        let total = items.len();
        let selected: Vec<J> = items.into_iter().skip(offset).take(limit.map(|l| l as usize).unwrap_or(usize::MAX)).collect();
        let mut out = json!({"count": selected.len(), "total": total, "offset": offset, "limit": limit});
        out[key] = J::Array(selected);
        Ok(out)
    }
}

pub fn validate_smart_rule(value: &J) -> std::result::Result<J, String> {
    let body = value.as_object().ok_or("Gövde bir JSON nesnesi olmalı.")?;
    if body.keys().any(|k| !["name", "field", "operator", "value"].contains(&k.as_str())) {
        return Err("Bilinmeyen kural alanı.".into());
    }
    let name = required_text(body.get("name"), "name", 200).map_err(|e| e.to_string())?;
    let field = body.get("field").and_then(J::as_str).unwrap_or("");
    let operator = body.get("operator").and_then(J::as_str).unwrap_or("");
    if !["artist", "title", "source", "addedAt"].contains(&field) {
        return Err("field geçersiz.".into());
    }
    if !["contains", "equals", "before", "after"].contains(&operator) {
        return Err("operator geçersiz.".into());
    }
    if ["before", "after"].contains(&operator) && field != "addedAt" {
        return Err("before/after yalnızca addedAt için kullanılabilir.".into());
    }
    let raw = match body.get("value") {
        Some(J::String(s)) => s.clone(),
        Some(J::Number(n)) => n.to_string(),
        _ => return Err("value metin veya sayı olmalı.".into()),
    };
    let rule_value = required_text(Some(&json!(raw)), "value", 300).map_err(|e| e.to_string())?;
    if field == "addedAt" && !to_number(Some(&json!(rule_value))).is_finite() {
        return Err("addedAt için value sayı olmalı.".into());
    }
    Ok(json!({"name": name, "field": field, "operator": operator, "value": rule_value}))
}

pub fn assert_safe_output_path(target: Option<&J>) -> std::result::Result<String, (u16, String)> {
    let raw = target.and_then(J::as_str).unwrap_or("");
    if raw.trim().is_empty() {
        return Err((400, "Geçersiz veya eksik çıktı yolu.".into()));
    }
    if raw.contains('\0') {
        return Err((403, "Geçersiz karakter tespit edildi.".into()));
    }
    let resolved = std::path::absolute(raw).unwrap_or_else(|_| PathBuf::from(raw));
    let normalized = resolved.to_string_lossy().to_lowercase();
    let env = |key: &str, fallback: &str| std::env::var(key).unwrap_or_else(|_| fallback.to_string()).to_lowercase();
    for root in [env("APPDATA", ""), env("PROGRAMDATA", "")] {
        if root.is_empty() {
            continue;
        }
        let startup = Path::new(&root).join("Microsoft").join("Windows").join("Start Menu").join("Programs").join("Startup").to_string_lossy().to_lowercase();
        if normalized.starts_with(&startup) {
            return Err((403, "Güvenlik ihlali: Başlangıç (Startup) klasörüne dosya yazılamaz.".into()));
        }
    }
    let win_dir = std::env::var("WINDIR").or_else(|_| std::env::var("SYSTEMROOT")).unwrap_or_else(|_| "C:\\Windows".into()).to_lowercase();
    if normalized.starts_with(&win_dir) {
        return Err((403, "Güvenlik ihlali: Windows sistem dizinlerine dosya yazılamaz.".into()));
    }
    if normalized.starts_with(&env("PROGRAMFILES", "C:\\Program Files")) || normalized.starts_with(&env("PROGRAMFILES(X86)", "C:\\Program Files (x86)")) {
        return Err((403, "Güvenlik ihlali: Program Files dizinine dosya yazılamaz.".into()));
    }
    if resolved.parent().is_none() {
        return Err((403, "Güvenlik ihlali: Kök dizine dosya yazılamaz.".into()));
    }
    Ok(resolved.to_string_lossy().to_string())
}

fn safe_output(body: &J) -> Result<String> {
    assert_safe_output_path(body.get("output")).map_err(|(code, message)| Http(code, message).into())
}

fn require_toolkit() -> Result<()> {
    if !settings::get_flag("swissKnife") {
        return Err(forbidden("İsveç Çakısı ayarlardan etkinleştirilmemiş."));
    }
    Ok(())
}

fn require_existing(value: Option<&J>, label: &str) -> Result<String> {
    let Some(path) = value.and_then(J::as_str).filter(|p| !p.is_empty()) else { return Err(bad(format!("{label} gerekli."))) };
    if !Path::new(path).exists() {
        return Err(bad(format!("{label} bulunamadı: {path}")));
    }
    Ok(path.to_string())
}

fn without_token(mut settings: J) -> J {
    if let Some(map) = settings.as_object_mut() {
        map.remove("localApiToken");
    }
    settings
}

fn update_audio_fx(patch: &J) {
    apply_settings_patch_external(patch);
    send_command("setAudioFx", patch.clone());
}

fn create_playlist(name: &str) -> Result<J> {
    let playlist = playlists::create(name, None);
    std::fs::create_dir_all(crate::paths::playlists_music_dir().join(text(&playlist, "folder")))?;
    notify_playlists_changed(json!({"action": "create", "playlistId": playlist.get("id")}));
    Ok(playlist)
}

async fn now_playing_payload(token_valid: bool) -> J {
    let state = playback_state();
    let s = settings::get_all();
    let track = state.get("track").filter(|t| truthy(t)).map(|t| {
        let mut out = crate::util::pick(t, &["id", "title", "artist", "cover"]);
        if token_valid && opt_text(t, "filePath").is_some() {
            out["filePath"] = t["filePath"].clone();
        }
        out
    });
    let mut out = merged(&state, &json!({"track": track}));
    crate::util::assign(&mut out, &json!({
        "fx": {"mode": opt_text(&s, "audioFxMode").unwrap_or_else(|| "normal".into()), "custom": s.get("audioFxCustom"), "eightDActive": flag(&s, "eightDActive"), "eightDStyle": opt_text(&s, "eightDStyle").unwrap_or_else(|| "pure".into())},
        "eq": {"preset": opt_text(&s, "eqPreset").unwrap_or_else(|| "flat".into()), "gains": s.get("customEqGains")},
        "coverUrl": "/api/playback/cover", "liveLyricsUrl": "/api/lyrics/live",
    }));
    out
}

fn overlay_state() -> J {
    let state = playback_state();
    let track = state.get("track").filter(|t| truthy(t)).map(|t| json!({"id": t.get("id"), "title": t.get("title"), "artist": t.get("artist"), "cover": if truthy(t.get("cover").unwrap_or(&J::Null)) { json!("/api/playback/cover") } else { J::Null }}));
    json!({"playing": flag(&state, "playing"), "paused": flag(&state, "paused"), "position": state.get("position"), "duration": state.get("duration"), "track": track, "liveLyricsUrl": "/api/lyrics/live"})
}

async fn live_lyrics_payload() -> J {
    let none = json!({"found": false, "current": "", "next": "", "prev": "", "index": -1});
    let state = playback_state();
    let Some(track) = state.get("track").filter(|t| !text(t, "title").is_empty()) else { return none };
    let found = lyrics::get_lyrics(text(track, "title"), text(track, "artist")).await;
    let Some(lines) = found.as_array().filter(|l| !l.is_empty()) else { return none };
    let position = state.get("position").and_then(J::as_f64).unwrap_or(0.0);
    let ms = js_round(position * 1000.0);
    let index = presence::find_current_line(lines, ms);
    let line = |i: i64| usize::try_from(i).ok().and_then(|i| lines.get(i)).map(|l| text(l, "text").to_string()).unwrap_or_default();
    json!({"found": true, "index": index, "current": line(index), "next": line(index + 1), "prev": line(index - 1), "timestampMs": ms, "durationSeconds": state.get("duration"), "positionSeconds": position})
}

fn discord_activity_fallback() -> J {
    let web = presence::web_activity();
    if truthy(&web) {
        return web;
    }
    let state = playback_state();
    let Some(track) = state.get("track").filter(|t| truthy(t)) else {
        return json!({"application_id": presence::CLIENT_ID, "name": "Neptune Music", "type": 2, "details": "Hazır", "state": "Şarkı seçilmedi", "metadata": {"isPaused": true}});
    };
    let now = crate::util::now_ms() as f64 / 1000.0;
    let (position, duration) = (state["position"].as_f64().unwrap_or(0.0), state["duration"].as_f64().unwrap_or(0.0));
    let (title, artist) = (text(track, "title"), text(track, "artist"));
    json!({
        "application_id": presence::CLIENT_ID, "name": "Neptune Music", "type": 2,
        "details": if title.is_empty() { "Müzik Dinliyor" } else { title }, "state": if artist.is_empty() { "Neptune Music" } else { artist },
        "timestamps": if duration != 0.0 { json!({"start": js_round(now - position) as i64, "end": js_round(now + (duration - position)) as i64}) } else { J::Null },
        "assets": {"large_image": opt_text(track, "cover").unwrap_or_else(|| "neptune_icon".into()), "large_text": format!("{title} - {artist}"), "small_image": "neptune_icon", "small_text": "Neptune Music"},
        "buttons": [{"label": "Discord Sunucusu", "url": crate::discord_auth::INVITE_URL}, {"label": "Neptune Music", "url": crate::discord_auth::INVITE_URL}],
        "metadata": {"title": title, "artist": artist, "isPaused": !flag(&state, "playing"), "duration": duration, "position": position},
    })
}

async fn playback_command(cmd: &str, body: &J) -> Result<J> {
    if let Some(command) = simple_command(cmd) {
        send_command(command, json!({}));
        return Ok(json!({"ok": true, "command": command}));
    }
    match cmd {
        "seek" => {
            let position = to_number(body.get("position"));
            if !position.is_finite() || position < 0.0 || body.get("position").is_none() {
                return Err(bad("position (saniye) gerekli."));
            }
            send_command("seek", json!({"position": position}));
            Ok(json!({"ok": true, "position": position}))
        }
        "volume" => {
            let volume = to_number(body.get("volume"));
            if !volume.is_finite() || !(0.0..=100.0).contains(&volume) || body.get("volume").is_none() {
                return Err(bad("volume 0-100 arasında olmalı."));
            }
            send_command("setVolume", json!({"volume": volume}));
            Ok(json!({"ok": true, "volume": volume}))
        }
        "speed" | "rate" => {
            let rate = to_number(body.get("rate"));
            if !rate.is_finite() || !(0.5..=2.0).contains(&rate) || body.get("rate").is_none() {
                return Err(bad("rate 0.5 ile 2 arasında olmalı (0.05 adım önerilir)."));
            }
            send_command("setPlaybackRate", json!({"rate": rate}));
            Ok(json!({"ok": true, "rate": rate}))
        }
        "shuffle" | "8d" => {
            let enabled = body.get("enabled").filter(|e| e.is_boolean()).cloned().unwrap_or(J::Null);
            send_command(if cmd == "8d" { "set8D" } else { "setShuffle" }, json!({"enabled": enabled}));
            Ok(json!({"ok": true, "enabled": enabled}))
        }
        "repeat" => {
            let mode = body.get("mode").filter(|m| truthy(m)).cloned().unwrap_or(J::Null);
            if truthy(&mode) && !["off", "all", "one"].contains(&mode.as_str().unwrap_or("")) {
                return Err(bad("mode 'off' | 'all' | 'one' olmalı."));
            }
            send_command("setRepeat", json!({"mode": mode}));
            Ok(json!({"ok": true, "mode": mode}))
        }
        other => Err(not_found(format!("Bilinmeyen oynatma komutu: {other}"))),
    }
}

async fn route(method: &Method, segments: &[&str], ctx: Ctx) -> Option<Result<J>> {
    let get = method == Method::GET;
    let post = method == Method::POST;
    let patch = method == Method::PATCH;
    let delete = method == Method::DELETE;
    let put = method == Method::PUT;
    let c = ctx;
    let tail = segments.get(1..).unwrap_or(&[]);
    Some(match tail {
        ["ping"] if get => Ok(json!({"ok": true, "app": "Neptune Music", "time": crate::util::now_ms()})),
        ["info"] if get => Ok(json!({"app": "Neptune Music", "version": crate::APP_VERSION, "apiVersion": 1, "endpoints": serde_json::from_str::<J>(ROUTES).unwrap_or(J::Null)})),
        ["diagnostics"] if get => Ok(diagnostic_snapshot().await),
        ["storage"] if get => Ok(tokio::task::spawn_blocking(storage_usage_sync).await.unwrap_or(J::Null)),
        ["models"] if get => Ok(misc::diagnostics::model_status(false).await),
        ["downloads"] if get => downloads_list(&c),
        ["downloads", _] if get => find_download(c.p(0)).map(|(_, item)| item),
        ["downloads", _, _] if post => download_action(&c).await,
        ["playback"] if get => Ok(playback_state()),
        ["playback", "fx"] if get => {
            let s = settings::get_all();
            Ok(json!({"mode": opt_text(&s, "audioFxMode").unwrap_or_else(|| "normal".into()), "custom": s.get("audioFxCustom"), "eightD": flag(&s, "eightDActive"), "eightDStyle": opt_text(&s, "eightDStyle").unwrap_or_else(|| "pure".into())}))
        }
        ["playback", "fx"] if post => {
            let b = &c.body;
            let mut patch = serde_json::Map::new();
            if ["normal", "nightcore", "slowed", "karaoke", "bassboost"].contains(&text(b, "mode")) {
                patch.insert("audioFxMode".into(), b["mode"].clone());
            }
            if b.get("custom").map(J::is_object).unwrap_or(false) {
                patch.insert("audioFxCustom".into(), b["custom"].clone());
            }
            if let Some(v) = b.get("eightD").filter(|v| v.is_boolean()) {
                patch.insert("eightDActive".into(), v.clone());
            }
            if ["pure", "echo", "hall", "deep", "fast"].contains(&text(b, "eightDStyle")) {
                patch.insert("eightDStyle".into(), b["eightDStyle"].clone());
            }
            let patch = J::Object(patch);
            update_audio_fx(&patch);
            Ok(merged(&json!({"ok": true}), &patch))
        }
        ["playback", "fx", "reset"] if post => {
            update_audio_fx(&json!({"audioFxMode": "normal", "audioFxCustom": {"reverb": 0.42, "bassBoost": 6, "speed": 1.0, "pitch": 1.0, "karaokeCut": 0.92}, "eightDActive": false}));
            Ok(json!({"ok": true, "reset": true}))
        }
        ["playback", "eq"] if get => {
            let s = settings::get_all();
            Ok(json!({"preset": opt_text(&s, "eqPreset").unwrap_or_else(|| "flat".into()), "gains": s.get("customEqGains")}))
        }
        ["playback", "eq"] if post => {
            let b = &c.body;
            let mut patch = serde_json::Map::new();
            if let Some(p) = opt_text(b, "preset") {
                patch.insert("eqPreset".into(), json!(p));
            }
            if let Some(gains) = b.get("gains").and_then(J::as_array) {
                let clean: Vec<f64> = gains.iter().take(10).map(|g| { let v = to_number(Some(g)); if v.is_finite() { v.clamp(-12.0, 12.0) } else { 0.0 } }).collect();
                patch.insert("customEqGains".into(), json!(clean));
            }
            let patch = J::Object(patch);
            apply_settings_patch_external(&patch);
            send_command("setEqualizer", patch.clone());
            Ok(json!({"ok": true, "eq": patch}))
        }
        ["playback", "now-playing"] if get => Ok(now_playing_payload(c.token_valid).await),
        ["playback", _] if post => playback_command(&c.p(0).to_lowercase(), &c.body).await,
        ["now-playing"] if get => Ok(now_playing_payload(c.token_valid).await),
        ["overlay", "state"] | ["overlay", "now-playing"] if get => Ok(overlay_state()),
        ["lyrics", "live"] if get => Ok(live_lyrics_payload().await),
        ["play"] if post => play_track(&c.body),
        ["play", "search"] if post => play_search(&c.body).await,
        ["queue"] if get => ask_renderer("queue").await,
        ["queue"] if post => {
            let track_id = text(&c.body, "trackId").to_string();
            if track_id.is_empty() {
                return Some(Err(bad("trackId gerekli.")));
            }
            if find_track_anywhere(&track_id).is_none() {
                return Some(Err(not_found("Şarkı bulunamadı.")));
            }
            let next = flag(&c.body, "next");
            send_command("enqueueTrack", json!({"trackId": track_id, "next": next}));
            Ok(json!({"ok": true, "trackId": track_id, "next": next}))
        }
        ["queue", "clear"] if post => {
            send_command("clearQueue", json!({}));
            Ok(json!({"ok": true, "cleared": true}))
        }
        ["share", "export", "now-playing"] if post => {
            let state = playback_state();
            match state.get("track").filter(|t| truthy(t)) {
                None => Err(bad("Şu anda çalan bir şarkı bulunmuyor.")),
                Some(track) => share_center::generate_track_share_code(track, &json!({})).map(|code| json!({"ok": true, "type": "track", "track": track, "code": code})),
            }
        }
        ["share", "export", "track", _] if post => match find_track_anywhere(c.p(0)) {
            None => Err(not_found("Şarkı bulunamadı.")),
            Some(track) => share_center::generate_track_share_code(&track, &json!({})).map(|code| json!({"ok": true, "type": "track", "trackId": track.get("id"), "title": track.get("title"), "artist": track.get("artist"), "code": code})),
        },
        ["share", "export", _] if post => match playlists::get_by_id(c.p(0)) {
            None => Err(not_found("Çalma listesi bulunamadı.")),
            Some(list) => share_center::generate_share_code(&list, &json!({})).map(|code| json!({"ok": true, "playlistId": list.get("id"), "name": list.get("name"), "code": code})),
        },
        ["share", "import"] if post => share_import(&c.body),
        ["share", _] if get => share_center::validate_and_parse(&c.param(0)).map_err(|e| bad(e.to_string())),
        ["discord-rpc", "activity"] if get => Ok(discord_activity_fallback()),
        ["discord-rpc", "activity"] if post => Ok(presence::update_custom_activity(c.body)),
        ["discord-rpc", "status"] if get => Ok(presence::presence_status()),
        ["discord-rpc", "clear"] if post => {
            presence::cleared();
            Ok(json!({"ok": true, "cleared": true}))
        }
        ["search"] if get => match required_text(c.query.get("q").map(|q| json!(q)).as_ref(), "q", 300) {
            Err(e) => Err(e),
            Ok(q) => {
                let found = recommendations::search_all(&q, &all_known_tracks(), 18).await;
                Ok(merged(&json!({"query": q}), &found))
            }
        },
        ["library"] if get => library_list(&c),
        ["library"] if post => {
            let (url, title) = (text(&c.body, "url"), text(&c.body, "title"));
            if !url.is_empty() {
                add_track_from_url(url, None, None, AddOptions::default()).await
            } else if !title.is_empty() {
                add_track_by_title_artist(title, text(&c.body, "artist"), None).await
            } else {
                Err(bad("url ya da title gerekli."))
            }
        }
        ["library", _] if get => library::get_by_id(c.p(0)).ok_or_else(|| not_found("Şarkı bulunamadı.")),
        ["library", _] if patch => library_patch(&c),
        ["library", _] if delete => {
            if !library::has(c.p(0)) {
                return Some(Err(not_found("Şarkı bulunamadı.")));
            }
            remove_track_completely(c.p(0));
            Ok(json!({"ok": true, "removed": c.p(0)}))
        }
        ["library", _, "favorite"] if post => set_track_favorite(c.p(0), c.body.get("favorite").and_then(J::as_bool)).ok_or_else(|| not_found("Şarkı bulunamadı.")),
        ["playlists"] if get => c.page(playlists::get_all(), "playlists"),
        ["playlists"] if post => match required_text(c.body.get("name"), "name", 200) {
            Err(e) => Err(e),
            Ok(name) => create_playlist(&name),
        },
        ["playlists", _] if get => playlists::get_by_id(c.p(0)).ok_or_else(|| not_found("Çalma listesi bulunamadı.")),
        ["playlists", _] if patch => playlist_rename(&c),
        ["playlists", _] if delete => {
            if playlists::get_by_id(c.p(0)).is_none() {
                return Some(Err(not_found("Çalma listesi bulunamadı.")));
            }
            match remove_playlist_completely(c.p(0)).await {
                Err(e) => Err(e),
                Ok(_) => {
                    notify_playlists_changed(json!({"action": "remove", "playlistId": c.p(0)}));
                    Ok(json!({"ok": true, "removed": c.p(0)}))
                }
            }
        }
        ["playlists", _, "tracks"] if post => playlist_add_track(&c),
        ["playlists", _, "tracks"] if get => match required_id(Some(&c.param(0)), "id").map(|id| playlists::get_by_id(&id)) {
            Err(e) => Err(e),
            Ok(None) => Err(not_found("Çalma listesi bulunamadı.")),
            Ok(Some(list)) => c.page(list["tracks"].as_array().cloned().unwrap_or_default(), "tracks"),
        },
        ["playlists", _, "tracks", "order"] if put => playlist_reorder(&c),
        ["playlists", _, "tracks", _] if delete => {
            if playlists::get_by_id(c.p(0)).is_none() {
                return Some(Err(not_found("Çalma listesi bulunamadı.")));
            }
            let updated = playlists::remove_track(c.p(0), c.p(1));
            notify_playlists_changed(json!({"action": "removeTrack", "playlistId": c.p(0)}));
            Ok(updated.unwrap_or_else(|| json!({"ok": true})))
        }
        ["settings"] if get => Ok(without_token(settings::get_all())),
        ["settings"] if patch => Ok(without_token(apply_settings_patch_external(&c.body))),
        ["settings", "reset-appearance"] if post => {
            let updated = settings::reset_appearance();
            events::main("settings:changed", updated.clone());
            Ok(without_token(updated))
        }
        ["history"] if get => c.page(history_with_tracks().as_array().cloned().unwrap_or_default(), "entries"),
        ["history", "resume"] if get => Ok(resume_state()),
        ["history", _] if delete => match required_id(Some(&c.param(0)), "trackId") {
            Err(e) => Err(e),
            Ok(id) => {
                if !history_with_tracks().as_array().unwrap().iter().any(|e| text(e, "trackId") == id) {
                    return Some(Err(not_found("Geçmiş kaydı bulunamadı.")));
                }
                history::remove_entry(&id);
                Ok(json!({"ok": true, "removed": id}))
            }
        },
        ["stats"] if get => Ok(resolved_stats()),
        ["stats", "year"] if get => match stats_year(&json!({"year": c.q("year").unwrap_or("")})) {
            Ok(year) => Ok(resolved_year_summary(year)),
            Err(e) => Err(bad(e.to_string())),
        },
        ["stats", "export"] if get => match stats_year(&json!({"year": c.q("year").unwrap_or("")})) {
            Ok(year) => export_stats("json", "days", year).and_then(|(content, _)| Ok(serde_json::from_str::<J>(&content)?)),
            Err(e) => Err(bad(e.to_string())),
        },
        ["lyrics"] if get => {
            let Some(title) = c.q("title").filter(|t| !t.is_empty()) else { return Some(Err(bad("title parametresi gerekli."))) };
            let artist = c.q("artist").unwrap_or("");
            let lines = lyrics::get_lyrics(title, artist).await;
            Ok(json!({"title": title, "artist": artist, "found": truthy(&lines), "lines": if truthy(&lines) { lines } else { json!([]) }}))
        }
        ["lyrics", "current"] if get => {
            let state = playback_state();
            match state.get("track").filter(|t| truthy(t)) {
                None => Ok(json!({"found": false, "lines": []})),
                Some(track) => {
                    let lines = lyrics::get_lyrics(text(track, "title"), text(track, "artist")).await;
                    Ok(json!({"track": track, "found": truthy(&lines), "lines": if truthy(&lines) { lines } else { json!([]) }}))
                }
            }
        }
        ["lyrics", "search"] if get => {
            let Some(q) = c.q("q").filter(|q| !q.is_empty()) else { return Some(Err(bad("q parametresi gerekli."))) };
            let results = lyrics::search_by_lyrics(q).await;
            Ok(json!({"query": q, "count": results.len(), "results": results}))
        }
        ["recommendations"] if get => recommendations::get_recommendations(&all_known_tracks(), 40, &[]).await.map(|items| json!({"count": items.len(), "items": items})),
        ["discover"] if get => {
            let Some(q) = c.q("q").filter(|q| !q.is_empty()) else { return Some(Err(bad("q parametresi gerekli."))) };
            let items = recommendations::discover_sounds(q, &all_known_tracks(), 24).await;
            Ok(json!({"query": q, "count": items.len(), "items": items}))
        }
        ["radio"] if get => {
            let Some(title) = c.q("title").filter(|q| !q.is_empty()) else { return Some(Err(bad("title parametresi gerekli."))) };
            let items = recommendations::get_song_radio(&json!({"title": title, "artist": c.q("artist").unwrap_or("")}), &all_known_tracks(), 15).await;
            Ok(json!({"count": items.len(), "items": items}))
        }
        ["smart-playlists"] if get => Ok(compute_smart_playlists()),
        ["smart-playlists", "rules"] if get => Ok(json!({"rules": smart_rules::get_all()})),
        ["smart-playlists", "rules"] if post => validate_smart_rule(&c.body).map_err(bad).map(|rule| smart_rules::save(&rule)),
        ["smart-playlists", "rules", _] if patch => smart_rule_patch(&c),
        ["smart-playlists", "rules", _] if delete => match required_id(Some(&c.param(0)), "id") {
            Err(e) => Err(e),
            Ok(id) => {
                if !smart_rules::get_all().iter().any(|r| text(r, "id") == id) {
                    return Some(Err(not_found("Akıllı liste kuralı bulunamadı.")));
                }
                smart_rules::remove(&id);
                Ok(json!({"ok": true, "removed": id}))
            }
        },
        ["toolkit", action] if post => toolkit_action(action, &c.body).await,
        ["app", "start"] | ["app", "open"] if post => {
            let show = c.wants_show();
            windows::window_action(if show { "show" } else { "hide" });
            Ok(json!({"ok": true, "app": "Neptune Music", "running": true, "visible": show, "background": !show, "message": if show { "Neptune Music penceresi ekranda açıldı." } else { "Neptune Music arka planda çalışıyor." }}))
        }
        ["app", "status"] if get => {
            let visible = windows::is_main_visible();
            Ok(json!({"ok": true, "app": "Neptune Music", "running": true, "visible": visible, "background": !visible, "port": active_port(), "uptime": STARTED_AT.elapsed().as_secs_f64()}))
        }
        ["window", _] if post => {
            let action = c.p(0).to_lowercase();
            if action == "open" || action == "start" {
                let show = c.wants_show();
                windows::window_action(if show { "show" } else { "hide" });
                return Some(Ok(json!({"ok": true, "action": action, "visible": show, "background": !show})));
            }
            if !["show", "hide", "minimize", "focus"].contains(&action.as_str()) {
                return Some(Err(not_found("Bilinmeyen pencere eylemi.")));
            }
            windows::window_action(&action);
            Ok(json!({"ok": true, "action": action}))
        }
        ["mini-player", _] if post => {
            let action = c.p(0).to_lowercase();
            match action.as_str() {
                "open" => windows::create_mini_player(),
                "close" => windows::close_mini_player(),
                _ => return Some(Err(not_found("Eylem 'open' ya da 'close' olmalı."))),
            }
            Ok(json!({"ok": true, "action": action}))
        }
        _ => return None,
    })
}

/// Rota kalıbındaki `:param` konumlarını çıkarır; yönlendirici bu parametreleri `ctx.params` ile okur.
fn route_params(tail: &[&str]) -> Vec<String> {
    let decode = |s: &str| percent_encoding::percent_decode_str(s).decode_utf8_lossy().to_string();
    match tail {
        ["downloads", a] | ["downloads", a, _] => {
            let mut out = vec![decode(a)];
            if let ["downloads", _, b] = tail {
                out.push(decode(b));
            }
            out
        }
        ["playback", a] | ["share", a] | ["library", a] | ["library", a, "favorite"] | ["playlists", a] | ["playlists", a, "tracks"] | ["playlists", a, "tracks", "order"] | ["history", a] | ["window", a] | ["mini-player", a] | ["smart-playlists", "rules", a] | ["share", "export", a] | ["share", "export", "track", a] => vec![decode(a)],
        ["playlists", a, "tracks", b] => vec![decode(a), decode(b)],
        _ => Vec::new(),
    }
}

fn downloads_list(c: &Ctx) -> Result<J> {
    let all = download_snapshot();
    if !["status", "offset", "limit"].iter().any(|k| c.query.contains_key(*k)) {
        return Ok(all);
    }
    let status = c.q("status").filter(|s| !s.is_empty());
    let valid = ["running", "paused", "completed", "failed", "cancelled"];
    if let Some(s) = status {
        if !valid.contains(&s) {
            return Err(bad(format!("status: {} değerlerinden biri olmalı.", valid.join(", "))));
        }
    }
    let items: Vec<J> = all.as_array().unwrap().iter().filter(|i| status.map(|s| text(i, "status") == s).unwrap_or(true)).cloned().collect();
    c.page(items, "items")
}

fn find_download(raw_id: &str) -> Result<(String, J)> {
    let id = required_id(Some(&json!(raw_id)), "id")?;
    let item = download_snapshot().as_array().unwrap().iter().find(|e| text(e, "id") == id).cloned();
    item.map(|i| (id, i)).ok_or_else(|| not_found("İndirme bulunamadı."))
}

async fn download_action(c: &Ctx) -> Result<J> {
    let action = c.p(1);
    let id_value = c.param(0);
    required_id(Some(&id_value), "id")?;
    if !["pause", "cancel", "retry"].contains(&action) {
        return Err(not_found("Bilinmeyen indirme eylemi."));
    }
    let (id, item) = find_download(c.p(0))?;
    let status = text(&item, "status");
    let allowed = match action {
        "pause" => status == "running",
        "cancel" => ["running", "paused"].contains(&status),
        _ => ["failed", "paused", "cancelled"].contains(&status) && item.get("canRetry") != Some(&json!(false)),
    };
    let conflict_message = "İndirme bu durumda değiştirilemiyor.";
    if !allowed {
        return Err(conflict(conflict_message));
    }
    let result = match action {
        "pause" => pause_download(&id_value)?,
        "cancel" => cancel_download(&id_value)?,
        _ => retry_download(&id_value).await?,
    };
    if !truthy(&result) {
        return Err(conflict(conflict_message));
    }
    Ok(json!({"ok": true, "id": id, "action": action, "result": result}))
}

fn play_track(body: &J) -> Result<J> {
    let (track_id, playlist_id) = (opt_text(body, "trackId"), opt_text(body, "playlistId"));
    if track_id.is_none() && playlist_id.is_none() {
        return Err(bad("trackId veya playlistId gerekli."));
    }
    if let Some(p) = &playlist_id {
        if playlists::get_by_id(p).is_none() {
            return Err(not_found("Çalma listesi bulunamadı."));
        }
    } else if let Some(t) = &track_id {
        if find_track_anywhere(t).is_none() {
            return Err(not_found("Şarkı bulunamadı."));
        }
    }
    send_command("playTrack", json!({"trackId": track_id, "playlistId": playlist_id, "shuffle": flag(body, "shuffle")}));
    Ok(json!({"ok": true, "trackId": track_id, "playlistId": playlist_id}))
}

async fn play_search(body: &J) -> Result<J> {
    let query = required_text(body.get("query"), "query", 300)?;
    let lower = query.to_lowercase();
    let local = library::get_all().into_iter().find(|t| text(t, "title").to_lowercase().contains(&lower) || text(t, "artist").to_lowercase().contains(&lower));
    if let Some(track) = local {
        send_command("playTrack", json!({"trackId": track.get("id"), "playlistId": null, "shuffle": false}));
        return Ok(json!({"ok": true, "matched": "local", "track": track}));
    }
    let results = recommendations::search_all(&query, &all_known_tracks(), 18).await;
    if let Some(first) = results.get("online").and_then(J::as_array).and_then(|o| o.first()) {
        if let Some(link) = opt_text(first, "sourceUrl").or_else(|| opt_text(first, "url")) {
            let added = add_track_from_url(&link, None, None, AddOptions::default()).await?;
            if opt_text(&added, "id").is_some() {
                send_command("playTrack", json!({"trackId": added.get("id"), "playlistId": null, "shuffle": false}));
                return Ok(json!({"ok": true, "matched": "online", "track": added}));
            }
        }
    }
    Err(not_found(format!("'{query}' için parça bulunamadı.")))
}

fn share_import(body: &J) -> Result<J> {
    let code = required_text(body.get("code"), "code", 70000)?;
    let decoded = share_center::validate_and_parse(&json!(code)).map_err(|e| bad(e.to_string()))?;
    let tracks = decoded.get("tracks").and_then(J::as_array).cloned().unwrap_or_default();
    let name = opt_text(&decoded, "title").unwrap_or_else(|| "İçe Aktarılan Liste".into());
    let created = create_playlist(&name)?;
    let id = text(&created, "id");
    for track in &tracks {
        playlists::add_track(id, track);
    }
    notify_playlists_changed(json!({"action": "addTrack", "playlistId": id}));
    Ok(json!({"ok": true, "imported": id, "name": created.get("name"), "trackCount": tracks.len()}))
}

fn library_list(c: &Ctx) -> Result<J> {
    let q = c.q("q").unwrap_or("").trim().to_lowercase();
    if q.encode_utf16().count() > 300 {
        return Err(bad("q en fazla 300 karakter olabilir."));
    }
    let mut tracks = library::get_all();
    if !q.is_empty() {
        tracks.retain(|t| text(t, "title").to_lowercase().contains(&q) || text(t, "artist").to_lowercase().contains(&q));
    }
    match c.q("favorites").filter(|f| !f.is_empty()) {
        Some("true") => tracks.retain(|t| flag(t, "favorite")),
        Some("false") => tracks.retain(|t| !flag(t, "favorite")),
        Some(_) => return Err(bad("favorites true veya false olmalı.")),
        None => {}
    }
    c.page(tracks, "tracks")
}

fn library_patch(c: &Ctx) -> Result<J> {
    let id = required_id(Some(&c.param(0)), "id")?;
    if !library::has(&id) {
        return Err(not_found("Şarkı bulunamadı."));
    }
    let body = object_body(&c.body)?.as_object().unwrap();
    const ALLOWED: [&str; 4] = ["title", "artist", "cover", "sourceUrl"];
    if body.is_empty() || body.keys().any(|k| !ALLOWED.contains(&k.as_str())) {
        return Err(bad(format!("Yalnızca {} düzenlenebilir.", ALLOWED.join(", "))));
    }
    let mut patch = serde_json::Map::new();
    for (key, value) in body {
        let nullable = ["cover", "sourceUrl"].contains(&key.as_str());
        let cleaned = if value.is_null() && nullable { J::Null } else { json!(required_text(Some(value), key, if nullable { 2048 } else { 200 })?) };
        patch.insert(key.clone(), cleaned);
    }
    if let Some(source) = patch.get("sourceUrl").and_then(J::as_str) {
        let valid = url::Url::parse(source).map(|u| matches!(u.scheme(), "http" | "https")).unwrap_or(false);
        if !valid {
            return Err(bad("sourceUrl geçerli bir HTTP/HTTPS adresi olmalı."));
        }
    }
    Ok(library::update(&id, &J::Object(patch)).unwrap_or(J::Null))
}

fn playlist_rename(c: &Ctx) -> Result<J> {
    let id = required_id(Some(&c.param(0)), "id")?;
    let name = required_text(c.body.get("name"), "name", 200)?;
    let updated = playlists::rename(&id, &name).ok_or_else(|| not_found("Çalma listesi bulunamadı."))?;
    notify_playlists_changed(json!({"action": "rename", "playlistId": id}));
    Ok(updated)
}

fn playlist_add_track(c: &Ctx) -> Result<J> {
    if playlists::get_by_id(c.p(0)).is_none() {
        return Err(not_found("Çalma listesi bulunamadı."));
    }
    let track_id = required_id(c.body.get("trackId"), "trackId")?;
    let track = find_track_anywhere(&track_id).ok_or_else(|| not_found("Şarkı bulunamadı."))?;
    let updated = playlists::add_track(c.p(0), &track);
    notify_playlists_changed(json!({"action": "addTrack", "playlistId": c.p(0)}));
    Ok(updated.unwrap_or(J::Null))
}

fn playlist_reorder(c: &Ctx) -> Result<J> {
    let id = required_id(Some(&c.param(0)), "id")?;
    let list = playlists::get_by_id(&id).ok_or_else(|| not_found("Çalma listesi bulunamadı."))?;
    let tracks = list["tracks"].as_array().unwrap();
    let ids = object_body(&c.body)?.get("trackIds").and_then(J::as_array);
    let valid = ids.map(|ids| {
        let unique: HashSet<&str> = ids.iter().filter_map(J::as_str).collect();
        ids.len() == tracks.len() && unique.len() == ids.len() && ids.iter().all(|i| i.as_str().map(|s| tracks.iter().any(|t| text(t, "id") == s)).unwrap_or(false))
    });
    if valid != Some(true) {
        return Err(bad("trackIds listedeki tüm şarkı kimliklerini tam bir kez içermeli."));
    }
    let updated = playlists::reorder_tracks(&id, &c.body["trackIds"]);
    notify_playlists_changed(json!({"action": "reorder", "playlistId": id}));
    Ok(updated.unwrap_or(J::Null))
}

fn smart_rule_patch(c: &Ctx) -> Result<J> {
    let id = required_id(Some(&c.param(0)), "id")?;
    let current = smart_rules::get_all().into_iter().find(|r| text(r, "id") == id).ok_or_else(|| not_found("Akıllı liste kuralı bulunamadı."))?;
    let mut merged_rule = crate::util::pick(&current, &["name", "field", "operator", "value"]);
    crate::util::assign(&mut merged_rule, object_body(&c.body)?);
    let mut rule = validate_smart_rule(&merged_rule).map_err(bad)?;
    rule["id"] = json!(id);
    Ok(smart_rules::save(&rule))
}

async fn toolkit_action(action: &str, body: &J) -> Result<J> {
    require_toolkit()?;
    let input = || require_existing(body.get("input"), "input");
    match action {
        "download" => {
            let url = opt_text(body, "url").ok_or_else(|| bad("url gerekli."))?;
            let format = opt_text(body, "format").unwrap_or_else(|| "mp4".into());
            if !["mp4", "mp3"].contains(&format.as_str()) {
                return Err(bad("format 'mp4' ya da 'mp3' olmalı."));
            }
            let dir = require_existing(body.get("outputDir"), "outputDir")?;
            toolkit::download_media(&url, &format, &dir, None).await?;
            Ok(json!({"ok": true, "outputDir": dir}))
        }
        "compress-video" => {
            let (i, o) = (input()?, safe_output(body)?);
            toolkit::compress_video(&i, &o).await?;
            Ok(json!({"ok": true, "output": o}))
        }
        "video-to-gif" => {
            let (i, o) = (input()?, safe_output(body)?);
            let start = body.get("start").filter(|v| !v.is_null()).map(|v| to_number(Some(v))).unwrap_or(0.0);
            let duration = body.get("duration").filter(|v| !v.is_null()).map(|v| to_number(Some(v))).unwrap_or(3.0);
            if !start.is_finite() || start < 0.0 {
                return Err(bad("start geçersiz."));
            }
            if !duration.is_finite() || duration <= 0.0 {
                return Err(bad("duration geçersiz."));
            }
            toolkit::video_to_gif(&i, &o, start, duration).await?;
            Ok(json!({"ok": true, "output": o}))
        }
        "convert-audio" => {
            let i = input()?;
            let format = text(body, "format");
            if !["mp3", "ogg", "flac", "wav", "m4a"].contains(&format) {
                return Err(bad("format geçersiz."));
            }
            let o = safe_output(body)?;
            toolkit::convert_audio(&i, &o, format).await?;
            Ok(json!({"ok": true, "output": o}))
        }
        "compress-image" => {
            let (i, o) = (input()?, safe_output(body)?);
            toolkit::compress_image(&i, &o).await?;
            Ok(json!({"ok": true, "output": o}))
        }
        "merge-pdfs" => {
            let list = body.get("inputs").and_then(J::as_array).filter(|l| l.len() >= 2).ok_or_else(|| bad("inputs en az 2 dosya içermeli."))?;
            let mut inputs = Vec::new();
            for (i, p) in list.iter().enumerate() {
                inputs.push(require_existing(Some(p), &format!("inputs[{i}]"))?);
            }
            let o = safe_output(body)?;
            let target = o.clone();
            tokio::task::spawn_blocking(move || toolkit::merge_pdfs(&inputs, &target)).await??;
            Ok(json!({"ok": true, "output": o}))
        }
        "mrpack-to-zip" => {
            let (i, o) = (input()?, safe_output(body)?);
            toolkit::mrpack_to_zip(&i, &o)?;
            Ok(json!({"ok": true, "output": o}))
        }
        "compile-python" | "compile-bat" => {
            let (i, o) = (input()?, safe_output(body)?);
            if !o.to_lowercase().ends_with(".exe") {
                return Err(bad("Çıktı dosyası .exe uzantılı olmalıdır."));
            }
            if action == "compile-python" {
                toolkit::compile_python(&i, &o, flag(body, "showConsole"), None).await?;
            } else {
                toolkit::compile_bat(&i, &o).await?;
            }
            Ok(json!({"ok": true, "output": o}))
        }
        other => Err(not_found(format!("Bilinmeyen uç nokta: POST /api/toolkit/{other}"))),
    }
}

// ---- WebSocket eylemleri ---------------------------------------------------------------------
async fn handle_ws_action(msg: &J) -> Result<J> {
    let action = crate::records::js_string(msg.get("action").unwrap_or(&J::Null)).to_lowercase();
    let mut payload = msg.clone();
    crate::util::assign(&mut payload, msg.get("payload").unwrap_or(&J::Null));
    crate::util::assign(&mut payload, msg.get("data").unwrap_or(&J::Null));
    if let Some(command) = simple_command(&action) {
        send_command(command, json!({}));
        return Ok(json!({"ok": true, "command": command}));
    }
    match action.as_str() {
        "seek" => {
            let position = to_number(payload.get("position"));
            if !position.is_finite() || position < 0.0 {
                return Err(bad("position gerekli."));
            }
            send_command("seek", json!({"position": position}));
            Ok(json!({"ok": true, "position": position}))
        }
        "volume" | "setvolume" => {
            let volume = to_number(payload.get("volume"));
            if !volume.is_finite() || !(0.0..=100.0).contains(&volume) {
                return Err(bad("volume 0-100 olmalı."));
            }
            send_command("setVolume", json!({"volume": volume}));
            Ok(json!({"ok": true, "volume": volume}))
        }
        "speed" | "setspeed" | "rate" => {
            let rate = payload.get("rate").cloned().unwrap_or(J::Null);
            send_command("setPlaybackRate", json!({"rate": rate}));
            Ok(json!({"ok": true, "rate": rate}))
        }
        "shuffle" | "setshuffle" => {
            let enabled = payload.get("enabled").cloned().unwrap_or(J::Null);
            send_command("setShuffle", json!({"enabled": enabled}));
            Ok(json!({"ok": true, "enabled": enabled}))
        }
        "repeat" | "setrepeat" => {
            let mode = payload.get("mode").filter(|m| truthy(m)).cloned().unwrap_or(J::Null);
            send_command("setRepeat", json!({"mode": mode}));
            Ok(json!({"ok": true, "mode": mode}))
        }
        "8d" | "set8d" => {
            let enabled = payload.get("enabled").cloned().unwrap_or(J::Null);
            send_command("set8D", json!({"enabled": enabled}));
            Ok(json!({"ok": true, "enabled": enabled}))
        }
        "playtrack" => {
            send_command("playTrack", json!({"trackId": opt_text(&payload, "trackId"), "playlistId": opt_text(&payload, "playlistId"), "shuffle": flag(&payload, "shuffle")}));
            Ok(json!({"ok": true}))
        }
        "getstate" | "state" => Ok(playback_state()),
        _ => Err(bad(format!("Bilinmeyen WebSocket eylemi: {}", text(msg, "action")))),
    }
}

async fn ws_session(socket: WebSocket) {
    let (mut sink, mut stream) = socket.split();
    let mut events = EVENTS.subscribe();
    if sink.send(Message::text(json!({"event": "connected", "data": playback_state()}).to_string())).await.is_err() {
        return;
    }
    loop {
        tokio::select! {
            event = events.recv() => {
                match event {
                    Ok((name, data)) => {
                        if sink.send(Message::text(json!({"event": name, "data": data}).to_string())).await.is_err() {
                            return;
                        }
                    }
                    Err(bus::error::RecvError::Lagged(_)) => {}
                    Err(bus::error::RecvError::Closed) => return,
                }
            }
            incoming = stream.next() => {
                let Some(Ok(message)) = incoming else { return };
                let Message::Text(body) = message else { continue };
                let reply = match serde_json::from_str::<J>(body.as_str()) {
                    Ok(msg) if msg.get("action").map(truthy).unwrap_or(false) => match handle_ws_action(&msg).await {
                        Ok(result) => Some(json!({"event": "actionResult", "ok": true, "action": msg["action"], "result": result})),
                        Err(e) => Some(json!({"event": "error", "error": e.to_string()})),
                    },
                    Ok(_) => None,
                    Err(e) => Some(json!({"event": "error", "error": e.to_string()})),
                };
                if let Some(reply) = reply {
                    if sink.send(Message::text(reply.to_string())).await.is_err() {
                        return;
                    }
                }
            }
        }
    }
}

// ---- HTTP yardımcıları -------------------------------------------------------------------------
fn json_response(status: u16, data: &J) -> Response {
    let body = serde_json::to_string_pretty(data).unwrap_or_default();
    Response::builder().status(status).header(header::CONTENT_TYPE, "application/json; charset=utf-8").header(header::CACHE_CONTROL, "no-store").body(Body::from(body)).unwrap()
}

fn text_response(mime: &str, body: String, cors: bool) -> Response {
    let mut b = Response::builder().status(200).header(header::CONTENT_TYPE, mime);
    if cors {
        b = b.header("Access-Control-Allow-Origin", "*");
    }
    b.body(Body::from(body)).unwrap()
}

fn lan_ip() -> String {
    std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.connect("8.8.8.8:80").and(s.local_addr())).map(|a| a.ip().to_string()).unwrap_or_else(|_| "127.0.0.1".into())
}

static PRIVATE_172: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^172\.(1[6-9]|2\d|3[0-1])\.").unwrap());

pub fn is_allowed_local_host(host: &str, lan: &str) -> bool {
    host == "localhost" || host == "127.0.0.1" || host == "0.0.0.0" || host == lan || host.starts_with("192.168.") || host.starts_with("10.") || PRIVATE_172.is_match(host) || host.ends_with(".local")
}

pub fn is_allowed_origin(origin: &str, lan: &str) -> bool {
    let Ok(parsed) = url::Url::parse(origin) else { return false };
    let host = parsed.host_str().unwrap_or("").to_lowercase();
    is_allowed_local_host(&host, lan) || host == "discord.com" || host.ends_with(".discord.com")
}

fn token_valid(headers: &HeaderMap, query: &HashMap<String, String>) -> bool {
    let expected = settings::get("localApiToken");
    let Some(expected) = expected.as_str().filter(|t| !t.is_empty()) else { return false };
    let bearer = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(str::trim);
    let provided = bearer.or_else(|| query.get("token").map(String::as_str)).or_else(|| headers.get("x-api-token").and_then(|v| v.to_str().ok()));
    provided == Some(expected)
}

fn is_authorized(headers: &HeaderMap, query: &HashMap<String, String>) -> bool {
    !settings::get_flag("localApiRequireToken") || token_valid(headers, query)
}

fn stream_cover() -> Response {
    let info = last_now_playing();
    let saved = info.get("cover").and_then(J::as_str).and_then(covers::local_path);
    let image = |mime: &str, bytes: Vec<u8>| Response::builder().status(200).header(header::CONTENT_TYPE, mime).header(header::CACHE_CONTROL, "no-store").header("Access-Control-Allow-Origin", "*").body(Body::from(bytes)).unwrap();
    if let Some(path) = saved.filter(|p| p.exists()) {
        if let Ok(bytes) = std::fs::read(path) {
            return image("image/jpeg", bytes);
        }
    }
    let state = playback_state();
    let cover = state.get("track").map(|t| text(t, "cover")).unwrap_or("").to_string();
    if cover.starts_with("http://") || cover.starts_with("https://") {
        return Response::builder().status(302).header(header::LOCATION, cover).body(Body::empty()).unwrap();
    }
    if let Some(rest) = cover.strip_prefix("data:image/") {
        if let Some((kind, data)) = rest.split_once(";base64,") {
            if let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) {
                return image(&format!("image/{kind}"), bytes);
            }
        }
    }
    if !cover.is_empty() && Path::new(&cover).is_file() {
        if let Ok(bytes) = std::fs::read(&cover) {
            let ext = crate::util::ext_of(&cover).to_lowercase();
            let mime = match ext.as_str() {
                ".png" => "image/png",
                ".webp" => "image/webp",
                ".svg" => "image/svg+xml",
                _ => "image/jpeg",
            };
            return image(mime, bytes);
        }
    }
    let svg = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"300\" height=\"300\" viewBox=\"0 0 300 300\">\n    <rect width=\"300\" height=\"300\" rx=\"20\" fill=\"#0d1117\"/>\n    <circle cx=\"150\" cy=\"150\" r=\"90\" fill=\"#161b22\" stroke=\"#42b8ff\" stroke-width=\"4\"/>\n    <circle cx=\"150\" cy=\"150\" r=\"28\" fill=\"#42b8ff\"/>\n    <path d=\"M140 100v45a20 20 0 1 0 12 18V115h25v-15z\" fill=\"#ffffff\"/>\n  </svg>";
    image("image/svg+xml; charset=utf-8", svg.as_bytes().to_vec())
}

fn audio_mime(path: &str) -> &'static str {
    match crate::util::ext_of(path).to_lowercase().as_str() {
        ".opus" | ".ogg" => "audio/ogg",
        ".mp3" => "audio/mpeg",
        ".m4a" => "audio/mp4",
        ".flac" => "audio/flac",
        ".wav" => "audio/wav",
        ".aac" => "audio/aac",
        ".wma" => "audio/x-ms-wma",
        ".webm" => "audio/webm",
        _ => "application/octet-stream",
    }
}

pub fn parse_api_range(range: &str, size: u64) -> Option<(u64, u64)> {
    let spec = range.strip_prefix("bytes=")?;
    let (a, b) = spec.split_once('-')?;
    if !a.bytes().all(|c| c.is_ascii_digit()) || !b.bytes().all(|c| c.is_ascii_digit()) || (a.is_empty() && b.is_empty()) {
        return None;
    }
    let (start, mut end) = (0u64, size.checked_sub(1)?);
    let start = if !a.is_empty() {
        let s: u64 = a.parse().ok()?;
        if !b.is_empty() {
            end = end.min(b.parse().ok()?);
        }
        s
    } else {
        let suffix: u64 = b.parse().ok()?;
        size.saturating_sub(suffix).max(start)
    };
    (start < size && start <= end).then_some((start, end))
}

async fn stream_audio(track_id: &str, headers: &HeaderMap) -> Response {
    let Some(track) = find_track_anywhere(track_id).filter(|t| crate::util::value_exists(t, "filePath")) else {
        return json_response(404, &json!({"error": "Şarkı dosyası bulunamadı."}));
    };
    let path = text(&track, "filePath").to_string();
    let Ok(mut file) = tokio::fs::File::open(&path).await else { return json_response(404, &json!({"error": "Şarkı dosyası bulunamadı."})) };
    let size = file.metadata().await.map(|m| m.len()).unwrap_or(0);
    let mime = audio_mime(&path);
    if let Some(range) = headers.get(header::RANGE).and_then(|v| v.to_str().ok()) {
        let Some((start, end)) = parse_api_range(range, size) else {
            return Response::builder().status(416).header(header::CONTENT_RANGE, format!("bytes */{size}")).body(Body::empty()).unwrap();
        };
        use tokio::io::{AsyncReadExt, AsyncSeekExt};
        if file.seek(std::io::SeekFrom::Start(start)).await.is_err() {
            return json_response(500, &json!({"error": "Sunucu hatası."}));
        }
        let reader = tokio_util::io::ReaderStream::new(file.take(end - start + 1));
        return Response::builder().status(206).header(header::CONTENT_TYPE, mime).header(header::CONTENT_LENGTH, end - start + 1).header(header::CONTENT_RANGE, format!("bytes {start}-{end}/{size}")).header(header::ACCEPT_RANGES, "bytes").body(Body::from_stream(reader)).unwrap();
    }
    Response::builder().status(200).header(header::CONTENT_TYPE, mime).header(header::CONTENT_LENGTH, size).header(header::ACCEPT_RANGES, "bytes").body(Body::from_stream(tokio_util::io::ReaderStream::new(file))).unwrap()
}

fn sse_response() -> Response {
    use futures_util::stream;
    let first = format!("event: connected\ndata: {}\n\n", playback_state());
    let events = EVENTS.subscribe();
    let keep_alive = tokio::time::interval(std::time::Duration::from_secs(25));
    let live = stream::unfold((events, keep_alive), |(mut events, mut keep_alive)| async move {
        loop {
            tokio::select! {
                _ = keep_alive.tick() => return Some((Ok::<_, std::io::Error>(": ping\n\n".to_string()), (events, keep_alive))),
                event = events.recv() => match event {
                    Ok((name, data)) => return Some((Ok(format!("event: {name}\ndata: {data}\n\n")), (events, keep_alive))),
                    Err(bus::error::RecvError::Lagged(_)) => continue,
                    Err(bus::error::RecvError::Closed) => return None,
                },
            }
        }
    });
    let body = stream::once(async move { Ok::<_, std::io::Error>(first) }).chain(live);
    Response::builder().status(200).header(header::CONTENT_TYPE, "text/event-stream; charset=utf-8").header(header::CACHE_CONTROL, "no-cache").body(Body::from_stream(body)).unwrap()
}

fn parse_query(raw: Option<&str>) -> HashMap<String, String> {
    url::form_urlencoded::parse(raw.unwrap_or("").as_bytes()).into_owned().collect()
}

fn with_cors(mut response: Response, origin: Option<&str>) -> Response {
    let headers = response.headers_mut();
    headers.insert(header::VARY, HeaderValue::from_static("Origin"));
    let allow = origin.and_then(|o| HeaderValue::from_str(o).ok()).unwrap_or(HeaderValue::from_static("*"));
    headers.insert("Access-Control-Allow-Origin", allow);
    headers.insert("Access-Control-Allow-Methods", HeaderValue::from_static("GET, POST, PATCH, PUT, DELETE, OPTIONS"));
    headers.insert("Access-Control-Allow-Headers", HeaderValue::from_static("Content-Type, Authorization, X-Api-Token, Range, Accept"));
    response
}

async fn handle(request: Request) -> Response {
    let host = request.headers().get(header::HOST).and_then(|v| v.to_str().ok()).unwrap_or("").to_lowercase();
    let host_only = host.split(':').next().unwrap_or("").to_string();
    let lan = lan_ip();
    if !is_allowed_local_host(&host_only, &lan) {
        return json_response(403, &json!({"error": "Geçersiz Host başlığı."}));
    }
    let origin = request.headers().get(header::ORIGIN).and_then(|v| v.to_str().ok()).map(str::to_string);
    if let Some(o) = &origin {
        if !is_allowed_origin(o, &lan) {
            return json_response(403, &json!({"error": "Bu web kaynağından API erişimine izin verilmiyor."}));
        }
    }
    let response = dispatch(request).await;
    with_cors(response, origin.as_deref())
}

/// `/v1/...` veya `/api/v1/...` yolunu `/v1/...` olarak döndürür; Spotify yolu değilse `None`.
fn spotify_path(pathname: &str) -> Option<String> {
    let path = pathname.strip_prefix("/api").unwrap_or(pathname);
    (path == "/v1" || path.starts_with("/v1/")).then(|| path.to_string())
}

fn no_content() -> Response {
    Response::builder().status(204).header(header::CACHE_CONTROL, "no-store").body(Body::empty()).unwrap()
}

fn spotify_error(status: u16, message: &str) -> Response {
    json_response(status, &spotify_compat::error_body(status, message))
}

/// Oynatma durumu; konum son bildirimden bu yana geçen süre kadar ilerletilmiş olur.
fn live_state(now: i64) -> J {
    spotify_compat::extrapolate(&playback_state(), now_playing_updated_at(), now)
}

/// Spotify `player` uç noktaları. Başarılı komutlar Spotify gibi 204 ve boş gövde döndürür.
async fn spotify_dispatch(method: &Method, path: &str, query: &HashMap<String, String>, body: &J, base: &str) -> Response {
    let segments: Vec<&str> = path.trim_start_matches('/').split('/').skip(1).collect();
    let (get, put, post) = (method == Method::GET, method == Method::PUT, method == Method::POST);
    let now = crate::util::now_ms();
    let result: Result<Option<J>> = match segments.as_slice() {
        ["me"] if get => Ok(Some(spotify_compat::me())),
        ["me", "player"] if get => Ok(spotify_compat::player_state(&live_state(now), base, now)),
        ["me", "player", "currently-playing"] if get => Ok(spotify_compat::currently_playing(&live_state(now), base, now)),
        ["me", "player", "devices"] if get => Ok(Some(spotify_compat::devices(&playback_state()))),
        ["me", "player", "recently-played"] if get => {
            let limit = query.get("limit").and_then(|l| l.parse::<usize>().ok()).unwrap_or(20).clamp(1, 50);
            let resolve = |id: &str| library::get_by_id(id).or_else(|| all_known_tracks().into_iter().find(|t| text(t, "id") == id));
            Ok(Some(spotify_compat::recently_played(&history::get_all(), &resolve, limit)))
        }
        ["me", "player"] if put => Ok(None),
        ["me", "player", "play"] if put => spotify_play(body).await.map(|_| None),
        ["me", "player", "queue"] if get => match ask_renderer("queue").await {
            Ok(queue) => Ok(Some(spotify_compat::queue_response(&queue, &live_state(now), base, now))),
            Err(e) => Err(e),
        },
        ["me", "player", "queue"] if post => spotify_enqueue(query).map(|_| None),
        ["search"] if get => spotify_search(query).map(Some),
        ["tracks", id] if get => spotify_track(id).map(Some).ok_or_else(|| not_found("Şarkı bulunamadı.")),
        ["tracks"] if get => {
            let ids: Vec<&str> = query.get("ids").map(|i| i.split(',').map(str::trim).filter(|i| !i.is_empty()).take(50).collect()).unwrap_or_default();
            if ids.is_empty() {
                Err(bad("ids gerekli."))
            } else {
                Ok(Some(json!({"tracks": ids.iter().map(|id| spotify_track(id).unwrap_or(J::Null)).collect::<Vec<_>>()})))
            }
        }
        ["me", "player", "pause"] if put => playback_command("pause", &json!({})).await.map(|_| None),
        ["me", "player", "next"] if post => playback_command("next", &json!({})).await.map(|_| None),
        ["me", "player", "previous"] if post => playback_command("previous", &json!({})).await.map(|_| None),
        ["me", "player", "seek"] if put => match query.get("position_ms").and_then(|v| v.parse::<i64>().ok()).filter(|v| *v >= 0) {
            Some(ms) => playback_command("seek", &json!({"position": ms as f64 / 1000.0})).await.map(|_| None),
            None => Err(bad("position_ms gerekli ve 0 veya daha büyük bir tam sayı olmalı.")),
        },
        ["me", "player", "volume"] if put => match query.get("volume_percent").and_then(|v| v.parse::<i64>().ok()).filter(|v| (0..=100).contains(v)) {
            Some(percent) => playback_command("volume", &json!({"volume": percent})).await.map(|_| None),
            None => Err(bad("volume_percent 0 ile 100 arasında bir tam sayı olmalı.")),
        },
        ["me", "player", "shuffle"] if put => match query.get("state").map(String::as_str) {
            Some(state @ ("true" | "false")) => playback_command("shuffle", &json!({"enabled": state == "true"})).await.map(|_| None),
            _ => Err(bad("state 'true' veya 'false' olmalı.")),
        },
        ["me", "player", "repeat"] if put => match query.get("state").and_then(|s| spotify_compat::repeat_mode(s)) {
            Some(mode) => playback_command("repeat", &json!({"mode": mode})).await.map(|_| None),
            None => Err(bad("state 'track', 'context' veya 'off' olmalı.")),
        },
        _ => Err(not_found(format!("Neptune bu Spotify uç noktasını desteklemiyor: {method} {path}"))),
    };
    match result {
        Ok(Some(value)) => json_response(200, &value),
        Ok(None) => no_content(),
        Err(error) => match error.downcast_ref::<Http>() {
            Some(Http(code, message)) => spotify_error(*code, message),
            None => {
                log::warn!("[api] {method} {path}: {error}");
                spotify_error(500, "Sunucu hatası.")
            }
        },
    }
}

/// `PUT /me/player/play`: gövdesiz çağrı devam ettirir. `uris` ve `context_uri` Neptune adresleriyle
/// (`neptune:track:<kimlik>`, `neptune:playlist:<kimlik veya ad>`) belirli şarkı ya da liste başlatır.
async fn spotify_play(body: &J) -> Result<J> {
    let uris: Vec<String> = body.get("uris").and_then(J::as_array).map(|list| list.iter().filter_map(J::as_str).map(str::to_string).collect()).unwrap_or_default();
    let context = body.get("context_uri").and_then(J::as_str).filter(|c| !c.is_empty());
    if !uris.is_empty() && context.is_some() {
        return Err(bad("uris ve context_uri birlikte verilemez."));
    }
    let unsupported = || bad("Yalnızca neptune:track:<kimlik> ve neptune:playlist:<kimlik veya ad> adresleri çalınabilir; Spotify adresleri desteklenmez.");
    if !uris.is_empty() {
        let ids: Vec<String> = uris.iter().map(|u| spotify_compat::neptune_track_id(u).ok_or_else(unsupported)).collect::<Result<_>>()?;
        if let Some(missing) = ids.iter().find(|id| find_track_anywhere(id).is_none()) {
            return Err(not_found(format!("Şarkı bulunamadı: {missing}")));
        }
        play_track(&json!({"trackId": ids[0]}))?;
        for id in &ids[1..] {
            send_command("enqueueTrack", json!({"trackId": id, "next": false}));
        }
    } else if let Some(context) = context {
        let reference = spotify_compat::neptune_playlist_ref(context).ok_or_else(unsupported)?.to_lowercase();
        let list = playlists::get_all().into_iter().find(|p| text(p, "id").to_lowercase() == reference || spotify_compat::playlist_slug(text(p, "name")) == reference).ok_or_else(|| not_found("Çalma listesi bulunamadı."))?;
        let offset = body.get("offset");
        let from_uri = offset.and_then(|o| o.get("uri")).and_then(J::as_str).and_then(spotify_compat::neptune_track_id);
        let from_position = offset.and_then(|o| o.get("position")).and_then(J::as_u64).and_then(|i| list.get("tracks").and_then(J::as_array).and_then(|t| t.get(i as usize)).and_then(|t| opt_text(t, "id")));
        play_track(&json!({"playlistId": list.get("id"), "trackId": from_uri.or(from_position)}))?;
    } else {
        playback_command("play", &json!({})).await?;
    }
    if let Some(ms) = body.get("position_ms").and_then(J::as_i64).filter(|v| *v >= 0) {
        playback_command("seek", &json!({"position": ms as f64 / 1000.0})).await?;
    }
    Ok(J::Null)
}

/// `POST /me/player/queue?uri=neptune:track:<kimlik>`: şarkıyı kuyruğun sonuna ekler.
fn spotify_enqueue(query: &HashMap<String, String>) -> Result<J> {
    let uri = query.get("uri").filter(|u| !u.is_empty()).ok_or_else(|| bad("uri gerekli."))?;
    let id = spotify_compat::neptune_track_id(uri).ok_or_else(|| bad("uri neptune:track:<kimlik> biçiminde olmalı; Spotify adresleri desteklenmez."))?;
    if find_track_anywhere(&id).is_none() {
        return Err(not_found("Şarkı bulunamadı."));
    }
    send_command("enqueueTrack", json!({"trackId": id, "next": false}));
    Ok(J::Null)
}

/// `GET /search?q=...&type=track`: kütüphanede arar. Yalnızca `track` türü sonuç verir.
fn spotify_search(query: &HashMap<String, String>) -> Result<J> {
    let q = query.get("q").map(|q| q.trim().to_string()).filter(|q| !q.is_empty()).ok_or_else(|| bad("q gerekli."))?;
    if q.chars().count() > 300 {
        return Err(bad("q en fazla 300 karakter olabilir."));
    }
    const KINDS: [&str; 7] = ["track", "album", "artist", "playlist", "show", "episode", "audiobook"];
    let types: Vec<String> = query.get("type").map(|t| t.split(',').map(|s| s.trim().to_lowercase()).filter(|s| KINDS.contains(&s.as_str())).collect::<Vec<_>>()).filter(|t| !t.is_empty()).ok_or_else(|| bad("type gerekli (örneğin track)."))?;
    let limit = query.get("limit").and_then(|l| l.parse::<usize>().ok()).unwrap_or(20).clamp(1, 50);
    let offset = query.get("offset").and_then(|o| o.parse::<usize>().ok()).unwrap_or(0).min(10_000);
    Ok(spotify_compat::search_response(&spotify_compat::filter_tracks(library::get_all(), &q), &types, limit, offset))
}

/// `GET /tracks/{id}` ve `GET /tracks?ids=a,b`.
fn spotify_track(id: &str) -> Option<J> {
    find_track_anywhere(id).map(|t| spotify_compat::track_object(&t, t.get("duration").and_then(J::as_f64).unwrap_or(0.0), opt_text(&t, "coverRemote").as_deref(), ""))
}
async fn dispatch(request: Request) -> Response {
    let method = request.method().clone();
    let raw_path = request.uri().path().to_string();
    let trimmed = raw_path.trim_end_matches('/');
    let pathname = if trimmed.is_empty() { "/" } else { trimmed }.to_string();
    let query = parse_query(request.uri().query());
    let headers = request.headers().clone();
    let port = active_port();
    if method == Method::OPTIONS {
        return Response::builder().status(204).body(Body::empty()).unwrap();
    }
    // Spotify Web API biçimi: /v1/... ve /api/v1/... aynı işleyiciye gider.
    if let Some(compat) = spotify_path(&pathname) {
        if !is_authorized(&headers, &query) {
            return json_response(401, &spotify_compat::error_body(401, "Yetkisiz. Authorization: Bearer <Neptune API anahtarı> başlığı gerekli."));
        }
        let host = headers.get(header::HOST).and_then(|v| v.to_str().ok()).filter(|h| !h.is_empty()).map(str::to_string).unwrap_or_else(|| format!("{HOST}:{port}"));
        let body = if [Method::POST, Method::PUT].contains(&method) {
            match to_bytes(request.into_body(), MAX_BODY_BYTES).await {
                Ok(bytes) if String::from_utf8_lossy(&bytes).trim().is_empty() => json!({}),
                Ok(bytes) => serde_json::from_slice::<J>(&bytes).ok().filter(J::is_object).unwrap_or(json!({})),
                Err(_) => return json_response(413, &spotify_compat::error_body(413, "İstek gövdesi çok büyük.")),
            }
        } else {
            json!({})
        };
        return spotify_dispatch(&method, &compat, &query, &body, &format!("http://{host}")).await;
    }
    if method == Method::GET {
        match pathname.as_str() {
            "/" => {
                let needs = settings::get_flag("localApiRequireToken");
                return text_response("text/html; charset=utf-8", DASHBOARD.replace("__TOKENBOX__", if needs { "block" } else { "none" }), false);
            }
            "/overlay" | "/api/overlay" => return text_response("text/html; charset=utf-8", OVERLAY.replace("__PORT__", &port.to_string()), true),
            "/api/discord-rpc/userscript.js" => return text_response("application/javascript; charset=utf-8", USERSCRIPT.replace("__PORT__", &port.to_string()), true),
            "/api/playback/cover" => return stream_cover(),
            _ => {}
        }
    }
    if !pathname.starts_with("/api") {
        return json_response(404, &json!({"error": "Bulunamadı. Tüm uç noktalar /api altındadır."}));
    }
    if method == Method::GET && pathname == "/api/openapi.json" {
        let spec: J = serde_json::from_str(&OPENAPI.replace("__PORT__", &port.to_string())).unwrap_or(J::Null);
        return json_response(200, &spec);
    }
    if method == Method::GET && pathname == "/api/docs" {
        return text_response("text/html; charset=utf-8", SWAGGER.replace("__PORT__", &port.to_string()), false);
    }
    if !PUBLIC.contains(&pathname.as_str()) && !is_authorized(&headers, &query) {
        return json_response(401, &json!({"error": "Yetkisiz. Authorization: Bearer <token> başlığı gerekli."}));
    }
    if (pathname == "/api/ws" || pathname == "/ws") && method == Method::GET {
        return match WebSocketUpgrade::from_request(request, &()).await {
            Ok(upgrade) => upgrade.on_upgrade(ws_session),
            Err(_) => json_response(400, &json!({"error": "WebSocket yükseltmesi gerekli."})),
        };
    }
    if method == Method::GET && pathname == "/api/events" {
        return sse_response();
    }
    let segments: Vec<&str> = pathname.trim_start_matches('/').split('/').collect();
    if method == Method::GET {
        if let ["api", "library", id, "audio"] = segments.as_slice() {
            let id = percent_encoding::percent_decode_str(id).decode_utf8_lossy().to_string();
            return stream_audio(&id, &headers).await;
        }
    }
    let body = if [Method::POST, Method::PATCH, Method::PUT].contains(&method) {
        let bytes = match to_bytes(request.into_body(), MAX_BODY_BYTES).await {
            Ok(b) => b,
            Err(_) => return json_response(413, &json!({"error": "İstek gövdesi çok büyük."})),
        };
        if String::from_utf8_lossy(&bytes).trim().is_empty() {
            json!({})
        } else {
            match serde_json::from_slice::<J>(&bytes) {
                Ok(v) if v.is_object() => v,
                Ok(_) => return json_response(400, &json!({"error": "Gövde bir JSON nesnesi olmalı."})),
                Err(_) => return json_response(400, &json!({"error": "Geçersiz JSON gövdesi."})),
            }
        }
    } else {
        json!({})
    };
    let params = route_params(segments.get(1..).unwrap_or(&[]));
    let ctx = Ctx { params, body, token_valid: token_valid(&headers, &query), query };
    match route(&method, &segments, ctx).await {
        None => json_response(404, &json!({"error": format!("Bilinmeyen uç nokta: {method} {pathname}")})),
        Some(Ok(value)) => json_response(200, &if value.is_null() { json!({"ok": true}) } else { value }),
        Some(Err(error)) => match error.downcast_ref::<Http>() {
            Some(Http(code, message)) => json_response(*code, &json!({"error": message})),
            None => {
                log::warn!("[api] {method} {pathname}: {error}");
                json_response(500, &json!({"error": "Sunucu hatası."}))
            }
        },
    }
}

pub async fn start() -> Result<u16> {
    if let Some(port) = SERVER.lock().port {
        return Ok(port);
    }
    let s = settings::get_all();
    let requested = s.get("localApiPort").and_then(J::as_u64).unwrap_or(1437) as u16;
    let listener = tokio::net::TcpListener::bind((HOST, requested)).await.map_err(|e| if e.kind() == std::io::ErrorKind::AddrInUse { anyhow!("EADDRINUSE: {e}") } else { e.into() })?;
    let port = listener.local_addr()?.port();
    let app = Router::new().fallback(handle);
    let task = tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    LazyLock::force(&STARTED_AT);
    let mut server = SERVER.lock();
    server.port = Some(port);
    server.task = Some(task);
    log::info!("[api] yerel API dinleniyor: http://{HOST}:{port}");
    Ok(port)
}

pub fn stop() {
    let mut server = SERVER.lock();
    if let Some(task) = server.task.take() {
        task.abort();
    }
    server.port = None;
}

/// Ayarlardaki duruma göre sunucuyu başlatır veya durdurur.
pub async fn sync() {
    let s = settings::get_all();
    let should_run = flag(&s, "localApi");
    let current = SERVER.lock().port;
    let wanted = s.get("localApiPort").and_then(J::as_u64).map(|p| p as u16);
    if should_run && current.is_some() && current == wanted {
        return;
    }
    if current.is_some() {
        stop();
    }
    if !should_run {
        return;
    }
    if let Err(e) = start().await {
        report_app_error("Yerel API", &e.to_string());
        events::main("app:toast", json!({"message": format!("Yerel API başlatılamadı (port {}): {e}", s.get("localApiPort").cloned().unwrap_or(J::Null)), "type": "error"}));
        settings::update(&json!({"localApi": false}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn host_ve_kaynak_denetimi() {
        assert!(is_allowed_local_host("127.0.0.1", "x"));
        assert!(is_allowed_local_host("192.168.1.5", "x"));
        assert!(is_allowed_local_host("172.20.0.1", "x"));
        assert!(!is_allowed_local_host("172.40.0.1", "x"));
        assert!(!is_allowed_local_host("evil.com", "x"));
        assert!(is_allowed_origin("https://discord.com", "x"));
        assert!(is_allowed_origin("https://canary.discord.com", "x"));
        assert!(is_allowed_origin("http://localhost:3000", "x"));
        assert!(!is_allowed_origin("https://evil.com", "x"));
        assert!(!is_allowed_origin("https://notdiscord.com", "x"));
    }

    #[test]
    fn guvenli_cikti_yolu() {
        assert_eq!(assert_safe_output_path(None).unwrap_err().0, 400);
        assert_eq!(assert_safe_output_path(Some(&json!("C:\\Windows\\System32\\x.exe"))).unwrap_err().0, 403);
        assert_eq!(assert_safe_output_path(Some(&json!("C:\\Program Files\\x.exe"))).unwrap_err().0, 403);
        assert_eq!(assert_safe_output_path(Some(&json!("C:\\"))).unwrap_err().0, 403);
        assert!(assert_safe_output_path(Some(&json!("C:\\Users\\u\\cikti.mp4"))).is_ok());
        let appdata = std::env::var("APPDATA").unwrap();
        let startup = format!("{appdata}\\Microsoft\\Windows\\Start Menu\\Programs\\Startup\\x.exe");
        assert_eq!(assert_safe_output_path(Some(&json!(startup))).unwrap_err().0, 403);
    }

    #[test]
    fn api_araligi() {
        assert_eq!(parse_api_range("bytes=0-9", 100), Some((0, 9)));
        assert_eq!(parse_api_range("bytes=90-", 100), Some((90, 99)));
        assert_eq!(parse_api_range("bytes=-10", 100), Some((90, 99)));
        assert_eq!(parse_api_range("bytes=-", 100), None);
        assert_eq!(parse_api_range("bytes=200-", 100), None);
        assert_eq!(parse_api_range("kotu", 100), None);
    }

    #[test]
    fn akilli_kural_dogrulama() {
        assert!(validate_smart_rule(&json!({"name": "A", "field": "artist", "operator": "contains", "value": "x"})).is_ok());
        assert_eq!(validate_smart_rule(&json!({"name": "A", "field": "addedAt", "operator": "after", "value": 5})).unwrap()["value"], "5");
        assert!(validate_smart_rule(&json!({"name": "A", "field": "artist", "operator": "before", "value": "x"})).is_err());
        assert!(validate_smart_rule(&json!({"name": "A", "field": "artist", "operator": "contains", "value": "x", "fazla": 1})).is_err());
        assert!(validate_smart_rule(&json!({"name": "A", "field": "addedAt", "operator": "after", "value": "sayi degil"})).is_err());
    }

    #[test]
    fn rota_parametreleri() {
        assert_eq!(route_params(&["playlists", "a%20b", "tracks", "c"]), vec!["a b".to_string(), "c".to_string()]);
        assert_eq!(route_params(&["downloads", "x", "pause"]), vec!["x".to_string(), "pause".to_string()]);
        assert_eq!(route_params(&["share", "export", "track", "t"]), vec!["t".to_string()]);
        assert!(route_params(&["library"]).is_empty());
    }

    #[test]
    fn sayi_donusumu_js_gibi() {
        assert_eq!(to_number(Some(&json!("5"))), 5.0);
        assert_eq!(to_number(Some(&json!(""))), 0.0);
        assert!(to_number(Some(&json!("x"))).is_nan());
        assert!(to_number(None).is_nan());
    }
}
