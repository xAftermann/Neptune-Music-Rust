//! Dinleme kaydı (scrobble): çalan şarkıyı ListenBrainz ve Last.fm hesabına gönderir.
//!
//! Gönderim kuralı Last.fm'inkiyle aynıdır: şarkı en az 30 saniye uzunluğunda olmalı ve yarısı ya da
//! 4 dakikası (hangisi önceyse) dinlenmiş olmalıdır. Dinleme süresi duvar saatiyle ölçülür; ileri
//! sarmak sayacı hızlandırmaz. Ağ hatalarında kayıtlar diskte bir kuyrukta bekler ve sonra yeniden denenir.
//!
//! Anahtarlar ve oturum bilgisi `settings.json` yerine ayrı `scrobble.json` dosyasında tutulur; yerel API,
//! ayar anlık görüntüsü ve yedekler bu dosyayı içermez.
use crate::store::Store;
use crate::util::{now_ms, text, J};
use anyhow::{anyhow, bail, Result};
use md5::{Digest, Md5};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::LazyLock;
use std::time::Duration;

const LISTENBRAINZ: &str = "https://api.listenbrainz.org";
const LASTFM: &str = "https://ws.audioscrobbler.com/2.0/";
const CLIENT_NAME: &str = "Neptune Music";
const MAX_QUEUE: usize = 500;
/// Bir saniyelik olay aralığı bundan uzunsa (uyku, takılma) aradaki süre dinleme sayılmaz.
const MAX_GAP_MS: i64 = 15_000;

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| {
    Mutex::new(Store::open(
        "scrobble",
        json!({
            "listenbrainzEnabled": false, "listenbrainzToken": "", "listenbrainzUser": "",
            "lastfmEnabled": false, "lastfmApiKey": "", "lastfmSecret": "", "lastfmSession": "", "lastfmUser": "",
            "listenbrainzUrl": "", "lastfmUrl": "", "queue": [], "lastError": null
        }),
    ))
});
static TRACKER: LazyLock<Mutex<Tracker>> = LazyLock::new(|| Mutex::new(Tracker::default()));

// ---- Çalan şarkıyı izleme ---------------------------------------------------------------------

#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration: f64,
}

impl Track {
    pub fn from_info(info: &J) -> Option<Track> {
        let title = text(info, "title").trim().to_string();
        let artist = text(info, "artist").trim().to_string();
        if title.is_empty() || artist.is_empty() {
            return None;
        }
        let id = match info.get("id") {
            Some(J::String(s)) if !s.is_empty() => s.clone(),
            Some(J::Number(n)) => n.to_string(),
            _ => format!("{title}\u{1}{artist}"),
        };
        Some(Track { id, title, artist, album: text(info, "album").trim().to_string(), duration: info.get("duration").and_then(J::as_f64).filter(|d| d.is_finite() && *d > 0.0).unwrap_or(0.0) })
    }

    fn to_json(&self, listened_at: i64) -> J {
        json!({"id": self.id, "title": self.title, "artist": self.artist, "album": self.album, "duration": self.duration, "listenedAt": listened_at})
    }

    fn from_json(value: &J) -> Option<(Track, i64)> {
        let track = Track::from_info(value)?;
        Some((Track { id: text(value, "id").to_string(), duration: value.get("duration").and_then(J::as_f64).unwrap_or(0.0), ..track }, value.get("listenedAt").and_then(J::as_i64).unwrap_or(0)))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Action {
    NowPlaying(Track),
    /// Şarkı ve dinlemeye başlama zamanı (Unix saniyesi).
    Scrobble(Track, i64),
}

struct Play {
    track: Track,
    started_at: i64,
    played_ms: i64,
    last_tick: Option<i64>,
    last_position: f64,
    scrobbled: bool,
}

#[derive(Default)]
pub struct Tracker {
    current: Option<Play>,
}

/// Şarkı sayılması için gereken dinleme süresi geçti mi?
pub fn should_scrobble(played_ms: i64, duration_s: f64) -> bool {
    duration_s >= 30.0 && played_ms >= ((duration_s / 2.0).min(240.0) * 1000.0) as i64
}

impl Tracker {
    fn advance(&mut self, now: i64) {
        if let Some(play) = self.current.as_mut() {
            if let Some(last) = play.last_tick {
                play.played_ms += (now - last).clamp(0, MAX_GAP_MS);
                play.last_tick = Some(now);
            }
        }
    }

    fn check_threshold(&mut self) -> Option<Action> {
        let play = self.current.as_mut()?;
        if !play.scrobbled && should_scrobble(play.played_ms, play.track.duration) {
            play.scrobbled = true;
            return Some(Action::Scrobble(play.track.clone(), play.started_at));
        }
        None
    }

    /// Arayüzden gelen "çalan şarkı" bilgisini işler.
    pub fn update(&mut self, info: &J, now: i64) -> Vec<Action> {
        self.advance(now);
        let mut actions = Vec::new();
        let Some(track) = Track::from_info(info) else {
            self.current = None;
            return actions;
        };
        let paused = info.get("isPaused").and_then(J::as_bool).unwrap_or(false);
        let position = info.get("currentTime").and_then(J::as_f64).unwrap_or(0.0);
        let same = self.current.as_ref().map(|p| p.track.id == track.id).unwrap_or(false);
        // Aynı şarkı başa sarıldıysa (tek şarkı tekrarı) yeni bir dinleme sayılır.
        let restarted = same && self.current.as_ref().map(|p| position + 10.0 < p.last_position && position < 5.0).unwrap_or(false);
        if same && !restarted {
            if let Some(play) = self.current.as_mut() {
                // Süre bazen ilk bilgide 0 gelir; sonradan öğrenilince güncellenir.
                if track.duration > 0.0 {
                    play.track.duration = track.duration;
                }
                play.last_tick = if paused { None } else { play.last_tick.or(Some(now)) };
                play.last_position = position;
            }
        } else {
            self.current = Some(Play { track: track.clone(), started_at: now / 1000, played_ms: 0, last_tick: if paused { None } else { Some(now) }, last_position: position, scrobbled: false });
            if !paused {
                actions.push(Action::NowPlaying(track));
            }
        }
        actions.extend(self.check_threshold());
        actions
    }

    /// Düzenli zamanlayıcı: olay gelmese de eşik aşıldığında kaydı gönderir.
    pub fn tick(&mut self, now: i64) -> Vec<Action> {
        self.advance(now);
        self.check_threshold().into_iter().collect()
    }

    pub fn clear(&mut self) {
        self.current = None;
    }
}

// ---- İstek oluşturma (saf işlevler) --------------------------------------------------------------

/// Last.fm imzası: `api_sig` dışındaki parametreler ada göre sıralanıp `ad+değer` olarak birleştirilir,
/// sona gizli anahtar eklenir ve MD5 alınır. `format` ve `callback` imzaya girmez.
pub fn lastfm_signature(params: &BTreeMap<String, String>, secret: &str) -> String {
    let mut raw = String::new();
    for (k, v) in params {
        if k == "format" || k == "callback" || k == "api_sig" {
            continue;
        }
        raw.push_str(k);
        raw.push_str(v);
    }
    raw.push_str(secret);
    hex::encode(Md5::digest(raw.as_bytes()))
}

fn lastfm_track_params(track: &Track, method: &str, listened_at: Option<i64>) -> BTreeMap<String, String> {
    let mut p = BTreeMap::new();
    let (artist, title, album, ts, dur) = match listened_at {
        Some(_) => ("artist[0]", "track[0]", "album[0]", "timestamp[0]", "duration[0]"),
        None => ("artist", "track", "album", "timestamp", "duration"),
    };
    p.insert("method".to_string(), method.to_string());
    p.insert(artist.to_string(), track.artist.clone());
    p.insert(title.to_string(), track.title.clone());
    if !track.album.is_empty() {
        p.insert(album.to_string(), track.album.clone());
    }
    if track.duration >= 1.0 {
        p.insert(dur.to_string(), (track.duration.round() as i64).to_string());
    }
    if let Some(at) = listened_at {
        p.insert(ts.to_string(), at.to_string());
    }
    p
}

/// ListenBrainz `submit-listens` gövdesi. `listened_at` yoksa "şu an çalıyor" bildirimi olur.
pub fn listenbrainz_body(track: &Track, listened_at: Option<i64>) -> J {
    let mut info = json!({"media_player": CLIENT_NAME, "submission_client": CLIENT_NAME, "submission_client_version": crate::APP_VERSION});
    if track.duration >= 1.0 {
        info["duration_ms"] = json!((track.duration * 1000.0).round() as i64);
    }
    let mut metadata = json!({"artist_name": track.artist, "track_name": track.title, "additional_info": info});
    if !track.album.is_empty() {
        metadata["release_name"] = json!(track.album);
    }
    match listened_at {
        Some(at) => json!({"listen_type": "single", "payload": [{"listened_at": at, "track_metadata": metadata}]}),
        None => json!({"listen_type": "playing_now", "payload": [{"track_metadata": metadata}]}),
    }
}

// ---- Ağ çağrıları ------------------------------------------------------------------------------------

/// `retry` doğruysa kayıt kuyrukta kalır; değilse (ör. geçersiz anahtar) atılır.
#[derive(Debug)]
pub struct CallError {
    pub retry: bool,
    pub message: String,
}

impl CallError {
    fn new(retry: bool, message: impl Into<String>) -> Self {
        Self { retry, message: message.into() }
    }
}

fn network_error(service: &str, e: reqwest::Error) -> CallError {
    CallError::new(true, format!("{service} sunucusuna ulaşılamadı: {e}"))
}

pub async fn listenbrainz_submit(base: &str, token: &str, body: &J) -> Result<(), CallError> {
    let response = crate::net::client()
        .post(format!("{}/1/submit-listens", base.trim_end_matches('/')))
        .header("Authorization", format!("Token {token}"))
        .timeout(Duration::from_secs(20))
        .json(body)
        .send()
        .await
        .map_err(|e| network_error("ListenBrainz", e))?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let detail = response.json::<J>().await.ok().map(|v| text(&v, "error").to_string()).unwrap_or_default();
    let retry = status.as_u16() == 429 || status.is_server_error();
    Err(CallError::new(retry, format!("ListenBrainz hatası ({}): {}", status.as_u16(), if detail.is_empty() { "yanıt alınamadı" } else { &detail })))
}

/// Kullanıcı anahtarını doğrular; geçerliyse kullanıcı adını döndürür.
pub async fn listenbrainz_validate(base: &str, token: &str) -> Result<String> {
    let response = crate::net::client()
        .get(format!("{}/1/validate-token", base.trim_end_matches('/')))
        .header("Authorization", format!("Token {token}"))
        .timeout(Duration::from_secs(15))
        .send()
        .await
        .map_err(|e| anyhow!("ListenBrainz sunucusuna ulaşılamadı: {e}"))?;
    let body: J = response.json().await.map_err(|_| anyhow!("ListenBrainz geçersiz yanıt verdi."))?;
    if body.get("valid").and_then(J::as_bool).unwrap_or(false) {
        Ok(text(&body, "user_name").to_string())
    } else {
        bail!("ListenBrainz anahtarı geçersiz. Profil sayfanızdaki kullanıcı anahtarını girin.")
    }
}

pub async fn lastfm_call(base: &str, mut params: BTreeMap<String, String>, secret: &str) -> Result<J, CallError> {
    let signature = lastfm_signature(&params, secret);
    params.insert("api_sig".to_string(), signature);
    params.insert("format".to_string(), "json".to_string());
    let response = crate::net::client().post(base).timeout(Duration::from_secs(20)).form(&params).send().await.map_err(|e| network_error("Last.fm", e))?;
    let status = response.status();
    let body: J = response.json().await.map_err(|_| CallError::new(status.is_server_error(), format!("Last.fm geçersiz yanıt verdi ({}).", status.as_u16())))?;
    if let Some(code) = body.get("error").and_then(J::as_i64) {
        // 11 hizmet kapalı, 16 geçici hata, 29 istek sınırı: sonra yeniden denenir.
        let message = text(&body, "message");
        return Err(CallError::new(matches!(code, 11 | 16 | 29), format!("Last.fm hatası ({code}): {message}")));
    }
    if !status.is_success() {
        return Err(CallError::new(status.is_server_error(), format!("Last.fm hatası ({}).", status.as_u16())));
    }
    Ok(body)
}

/// Kullanıcı adı ve parolayla oturum anahtarı alır. Parola saklanmaz.
pub async fn lastfm_login(base: &str, api_key: &str, secret: &str, username: &str, password: &str) -> Result<(String, String)> {
    let mut p = BTreeMap::new();
    p.insert("method".to_string(), "auth.getMobileSession".to_string());
    p.insert("username".to_string(), username.to_string());
    p.insert("password".to_string(), password.to_string());
    p.insert("api_key".to_string(), api_key.to_string());
    let body = lastfm_call(base, p, secret).await.map_err(|e| anyhow!(e.message))?;
    let session = body.get("session").ok_or_else(|| anyhow!("Last.fm oturum anahtarı vermedi."))?;
    let key = text(session, "key");
    if key.is_empty() {
        bail!("Last.fm oturum anahtarı vermedi.");
    }
    Ok((key.to_string(), text(session, "name").to_string()))
}

// ---- Yapılandırma ve gönderim ----------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Debug)]
enum Service {
    ListenBrainz,
    LastFm,
}

impl Service {
    fn key(self) -> &'static str {
        match self {
            Service::ListenBrainz => "listenbrainz",
            Service::LastFm => "lastfm",
        }
    }
}

fn configured(store: &Store, service: Service) -> bool {
    let flag = |k: &str| store.get(k).and_then(J::as_bool).unwrap_or(false);
    let filled = |k: &str| store.get(k).and_then(J::as_str).map(|s| !s.is_empty()).unwrap_or(false);
    match service {
        Service::ListenBrainz => flag("listenbrainzEnabled") && filled("listenbrainzToken"),
        Service::LastFm => flag("lastfmEnabled") && filled("lastfmApiKey") && filled("lastfmSecret") && filled("lastfmSession"),
    }
}

/// Hizmet adresi. ListenBrainz uyumlu kendi sunucusunu kullananlar için `scrobble.json` içindeki
/// `listenbrainzUrl` / `lastfmUrl` ile değiştirilebilir; yalnızca https veya yerel adres kabul edilir.
fn service_url(key: &str, default: &str) -> String {
    let configured = STORE.lock().get(key).and_then(J::as_str).unwrap_or("").trim().to_string();
    let local = configured.starts_with("http://127.0.0.1") || configured.starts_with("http://localhost") || configured.starts_with("http://[::1]");
    if !configured.is_empty() && (configured.starts_with("https://") || local) {
        configured
    } else {
        default.to_string()
    }
}

fn active_services() -> Vec<Service> {
    let store = STORE.lock();
    [Service::ListenBrainz, Service::LastFm].into_iter().filter(|s| configured(&store, *s)).collect()
}

fn record_error(message: Option<String>) {
    let mut store = STORE.lock();
    store.set("lastError", message.map(J::from).unwrap_or(J::Null));
}

async fn send(service: Service, action: &Action) -> Result<(), CallError> {
    let (token, api_key, secret, session) = {
        let s = STORE.lock();
        let g = |k: &str| s.get(k).and_then(J::as_str).unwrap_or("").to_string();
        (g("listenbrainzToken"), g("lastfmApiKey"), g("lastfmSecret"), g("lastfmSession"))
    };
    match service {
        Service::ListenBrainz => {
            let body = match action {
                Action::NowPlaying(t) => listenbrainz_body(t, None),
                Action::Scrobble(t, at) => listenbrainz_body(t, Some(*at)),
            };
            listenbrainz_submit(&service_url("listenbrainzUrl", LISTENBRAINZ), &token, &body).await
        }
        Service::LastFm => {
            let mut p = match action {
                Action::NowPlaying(t) => lastfm_track_params(t, "track.updateNowPlaying", None),
                Action::Scrobble(t, at) => lastfm_track_params(t, "track.scrobble", Some(*at)),
            };
            p.insert("api_key".to_string(), api_key);
            p.insert("sk".to_string(), session);
            lastfm_call(&service_url("lastfmUrl", LASTFM), p, &secret).await.map(|_| ())
        }
    }
}

fn enqueue(service: Service, track: &Track, listened_at: i64) {
    let mut store = STORE.lock();
    let mut queue = store.array("queue");
    let mut entry = track.to_json(listened_at);
    entry["service"] = json!(service.key());
    queue.push(entry);
    if queue.len() > MAX_QUEUE {
        let excess = queue.len() - MAX_QUEUE;
        queue.drain(..excess);
    }
    store.set("queue", J::Array(queue));
}

async fn dispatch_action(action: Action) {
    for service in active_services() {
        match send(service, &action).await {
            Ok(()) => {}
            Err(e) => {
                log::warn!("[scrobble] {}: {}", service.key(), e.message);
                record_error(Some(e.message.clone()));
                if let (true, Action::Scrobble(track, at)) = (e.retry, &action) {
                    enqueue(service, track, *at);
                }
            }
        }
    }
}

/// Kuyruktaki kayıtları gönderir; ağ hatasında durur ve kalanı saklar. Gönderilen sayıyı döndürür.
pub async fn flush_queue() -> usize {
    let entries = STORE.lock().array("queue");
    if entries.is_empty() {
        return 0;
    }
    let mut remaining: Vec<J> = Vec::new();
    let mut sent = 0;
    let mut blocked: Vec<Service> = Vec::new();
    for entry in entries {
        let service = match text(&entry, "service") {
            "listenbrainz" => Service::ListenBrainz,
            "lastfm" => Service::LastFm,
            _ => continue,
        };
        let Some((track, at)) = Track::from_json(&entry) else { continue };
        if blocked.contains(&service) {
            remaining.push(entry);
            continue;
        }
        if !configured(&STORE.lock(), service) {
            remaining.push(entry);
            continue;
        }
        match send(service, &Action::Scrobble(track, at)).await {
            Ok(()) => sent += 1,
            Err(e) if e.retry => {
                record_error(Some(e.message));
                blocked.push(service);
                remaining.push(entry);
            }
            Err(e) => {
                // Kalıcı hata (ör. geçersiz kayıt): bu kayıt atılır, hata gösterilir.
                record_error(Some(e.message));
            }
        }
    }
    STORE.lock().set("queue", J::Array(remaining));
    if sent > 0 {
        record_error(None);
    }
    sent
}

fn run(actions: Vec<Action>) {
    for action in actions {
        tauri::async_runtime::spawn(dispatch_action(action));
    }
}

/// `core::now_playing` içinden çağrılır.
pub fn on_now_playing(info: &J) {
    if active_services().is_empty() {
        TRACKER.lock().clear();
        return;
    }
    run(TRACKER.lock().update(info, now_ms()));
}

pub fn on_cleared() {
    TRACKER.lock().clear();
}

/// Açılışta bir kez çağrılır: eşik denetimi ve kuyruk yeniden denemesi için zamanlayıcıyı başlatır.
pub fn start() {
    tauri::async_runtime::spawn(async {
        let mut ticks: u32 = 0;
        loop {
            tokio::time::sleep(Duration::from_secs(5)).await;
            ticks = ticks.wrapping_add(1);
            if active_services().is_empty() {
                continue;
            }
            run(TRACKER.lock().tick(now_ms()));
            // Kuyruk her dakika bir kez denenir.
            if ticks % 12 == 0 && !STORE.lock().array("queue").is_empty() {
                flush_queue().await;
            }
        }
    });
}

pub fn status() -> J {
    let s = STORE.lock();
    let filled = |k: &str| s.get(k).and_then(J::as_str).map(|v| !v.is_empty()).unwrap_or(false);
    json!({
        "listenbrainz": {"enabled": configured(&s, Service::ListenBrainz), "wanted": s.get("listenbrainzEnabled").and_then(J::as_bool).unwrap_or(false), "hasToken": filled("listenbrainzToken"), "user": text(&s.all(), "listenbrainzUser")},
        "lastfm": {"enabled": configured(&s, Service::LastFm), "wanted": s.get("lastfmEnabled").and_then(J::as_bool).unwrap_or(false), "hasKey": filled("lastfmApiKey") && filled("lastfmSecret"), "loggedIn": filled("lastfmSession"), "user": text(&s.all(), "lastfmUser")},
        "queued": s.array("queue").len(),
        "lastError": s.get_or_null("lastError"),
    })
}

fn string_arg(args: &J, key: &str) -> String {
    text(args, key).trim().to_string()
}

pub async fn dispatch(channel: &str, args: &J) -> Result<J> {
    match channel {
        "scrobble:getStatus" => Ok(status()),
        "scrobble:setListenBrainz" => {
            let token = string_arg(args, "token");
            if token.is_empty() {
                let mut s = STORE.lock();
                s.put("listenbrainzToken", json!(""));
                s.put("listenbrainzUser", json!(""));
                s.set("listenbrainzEnabled", json!(false));
            } else {
                let user = listenbrainz_validate(&service_url("listenbrainzUrl", LISTENBRAINZ), &token).await?;
                let mut s = STORE.lock();
                s.put("listenbrainzToken", json!(token));
                s.put("listenbrainzUser", json!(user));
                s.set("listenbrainzEnabled", json!(args.get("enabled").and_then(J::as_bool).unwrap_or(true)));
            }
            Ok(status())
        }
        "scrobble:setLastfmKeys" => {
            let mut s = STORE.lock();
            let (key, secret) = (string_arg(args, "apiKey"), string_arg(args, "secret"));
            // Anahtarlar değişirse eski oturum geçersizdir.
            if text(&s.all(), "lastfmApiKey") != key || text(&s.all(), "lastfmSecret") != secret {
                s.put("lastfmSession", json!(""));
                s.put("lastfmUser", json!(""));
                s.put("lastfmEnabled", json!(false));
            }
            s.put("lastfmApiKey", json!(key));
            s.set("lastfmSecret", json!(secret));
            drop(s);
            Ok(status())
        }
        "scrobble:lastfmLogin" => {
            let (api_key, secret) = {
                let s = STORE.lock();
                (text(&s.all(), "lastfmApiKey").to_string(), text(&s.all(), "lastfmSecret").to_string())
            };
            if api_key.is_empty() || secret.is_empty() {
                bail!("Önce Last.fm API anahtarını ve gizli anahtarı kaydedin.");
            }
            let (username, password) = (string_arg(args, "username"), text(args, "password").to_string());
            if username.is_empty() || password.is_empty() {
                bail!("Last.fm kullanıcı adı ve parolası gerekli.");
            }
            let (session, name) = lastfm_login(&service_url("lastfmUrl", LASTFM), &api_key, &secret, &username, &password).await?;
            let mut s = STORE.lock();
            s.put("lastfmSession", json!(session));
            s.put("lastfmUser", json!(name));
            s.set("lastfmEnabled", json!(true));
            drop(s);
            Ok(status())
        }
        "scrobble:lastfmLogout" => {
            let mut s = STORE.lock();
            s.put("lastfmSession", json!(""));
            s.put("lastfmUser", json!(""));
            s.set("lastfmEnabled", json!(false));
            drop(s);
            Ok(status())
        }
        "scrobble:setEnabled" => {
            let on = args.get("enabled").and_then(J::as_bool).unwrap_or(false);
            let key = match text(args, "service") {
                "listenbrainz" => "listenbrainzEnabled",
                "lastfm" => "lastfmEnabled",
                _ => bail!("Bilinmeyen hizmet."),
            };
            STORE.lock().set(key, json!(on));
            Ok(status())
        }
        "scrobble:flush" => {
            let sent = flush_queue().await;
            let mut out = status();
            out["sent"] = json!(sent);
            Ok(out)
        }
        other => bail!("Bilinmeyen işlem: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(id: &str, paused: bool, pos: f64, duration: f64) -> J {
        json!({"id": id, "title": "Şarkı", "artist": "Sanatçı", "album": "Albüm", "isPaused": paused, "currentTime": pos, "duration": duration})
    }

    #[test]
    fn esik_yarisi_veya_dort_dakika() {
        assert!(!should_scrobble(100_000, 29.0));
        assert!(!should_scrobble(14_000, 30.0));
        assert!(should_scrobble(15_000, 30.0));
        assert!(!should_scrobble(99_000, 200.0));
        assert!(should_scrobble(100_000, 200.0));
        // 10 dakikalık şarkıda eşik 4 dakikadır.
        assert!(!should_scrobble(239_000, 600.0));
        assert!(should_scrobble(240_000, 600.0));
        assert!(!should_scrobble(1_000_000, 0.0));
    }

    #[test]
    fn yeni_sarki_simdi_caliyor_bildirir() {
        let mut t = Tracker::default();
        let a = t.update(&info("a", false, 0.0, 200.0), 1_000_000);
        assert_eq!(a.len(), 1);
        assert!(matches!(a[0], Action::NowPlaying(_)));
        // Aynı şarkının ilerleme bilgisi yeni bildirim üretmez.
        assert!(t.update(&info("a", false, 5.0, 200.0), 1_005_000).is_empty());
    }

    #[test]
    fn yarisi_dinlenince_bir_kez_gonderilir() {
        let mut t = Tracker::default();
        t.update(&info("a", false, 0.0, 100.0), 0);
        let mut sent = 0;
        let mut now = 0;
        while now < 120_000 {
            now += 5_000;
            for action in t.tick(now) {
                if let Action::Scrobble(track, at) = action {
                    sent += 1;
                    assert_eq!(track.title, "Şarkı");
                    assert_eq!(at, 0);
                    assert!(now >= 50_000 && now <= 55_000, "{now}");
                }
            }
        }
        assert_eq!(sent, 1);
    }

    #[test]
    fn duraklatma_ve_atlama_sayilmaz() {
        let mut t = Tracker::default();
        t.update(&info("a", false, 0.0, 100.0), 0);
        t.tick(10_000);
        // Duraklatılan sürede sayaç ilerlemez.
        t.update(&info("a", true, 10.0, 100.0), 10_000);
        assert!(t.tick(500_000).is_empty());
        // 30 saniye çalıp geçilen şarkı gönderilmez; yenisi başlar.
        t.update(&info("a", false, 10.0, 100.0), 500_000);
        t.tick(510_000);
        let next = t.update(&info("b", false, 0.0, 100.0), 520_000);
        assert!(matches!(next.as_slice(), [Action::NowPlaying(tr)] if tr.id == "b"));
    }

    #[test]
    fn uyku_bosluklari_dinleme_sayilmaz() {
        let mut t = Tracker::default();
        t.update(&info("a", false, 0.0, 100.0), 0);
        // Bilgisayar bir saat uyudu: yalnızca üst sınır kadar süre sayılır.
        assert!(t.tick(3_600_000).is_empty());
    }

    #[test]
    fn tek_sarki_tekrari_yeni_dinleme_sayilir() {
        let mut t = Tracker::default();
        t.update(&info("a", false, 0.0, 40.0), 0);
        let mut now = 0;
        let mut scrobbles = 0;
        for _ in 0..6 {
            now += 5_000;
            scrobbles += t.update(&info("a", false, now as f64 / 1000.0, 40.0), now).iter().filter(|a| matches!(a, Action::Scrobble(..))).count();
        }
        assert_eq!(scrobbles, 1);
        // Şarkı başa sardı.
        let again = t.update(&info("a", false, 0.5, 40.0), now + 1_000);
        assert!(matches!(again.as_slice(), [Action::NowPlaying(_)]));
    }

    #[test]
    fn sanatcisiz_veya_basliksiz_sarki_izlenmez() {
        let mut t = Tracker::default();
        assert!(t.update(&json!({"id": "x", "title": "Parça", "artist": "", "duration": 100.0}), 0).is_empty());
        assert!(t.tick(60_000).is_empty());
    }

    #[test]
    fn lastfm_imzasi_siralama_ve_gizli_anahtari_kullanir() {
        let mut p = BTreeMap::new();
        p.insert("method".to_string(), "auth.getSession".to_string());
        p.insert("token".to_string(), "yyy".to_string());
        p.insert("api_key".to_string(), "xxx".to_string());
        p.insert("format".to_string(), "json".to_string());
        // md5("api_keyxxxmethodauth.getSessiontokenyyyZZZ")
        assert_eq!(lastfm_signature(&p, "ZZZ"), hex::encode(Md5::digest(b"api_keyxxxmethodauth.getSessiontokenyyyZZZ")));
        // format imzaya girmez.
        let mut q = p.clone();
        q.remove("format");
        assert_eq!(lastfm_signature(&p, "ZZZ"), lastfm_signature(&q, "ZZZ"));
    }

    #[test]
    fn lastfm_toplu_alanlari_dizinlidir() {
        let track = Track { id: "1".into(), title: "T".into(), artist: "A".into(), album: String::new(), duration: 200.4 };
        let p = lastfm_track_params(&track, "track.scrobble", Some(1700000000));
        assert_eq!(p["artist[0]"], "A");
        assert_eq!(p["timestamp[0]"], "1700000000");
        assert_eq!(p["duration[0]"], "200");
        assert!(!p.contains_key("album[0]"));
        let now = lastfm_track_params(&track, "track.updateNowPlaying", None);
        assert_eq!(now["track"], "T");
        assert!(!now.contains_key("timestamp"));
    }

    #[test]
    fn listenbrainz_govdesi() {
        let track = Track { id: "1".into(), title: "T".into(), artist: "A".into(), album: "Al".into(), duration: 180.0 };
        let single = listenbrainz_body(&track, Some(1700000000));
        assert_eq!(single["listen_type"], "single");
        assert_eq!(single["payload"][0]["listened_at"], 1700000000);
        assert_eq!(single["payload"][0]["track_metadata"]["release_name"], "Al");
        assert_eq!(single["payload"][0]["track_metadata"]["additional_info"]["duration_ms"], 180000);
        let playing = listenbrainz_body(&track, None);
        assert_eq!(playing["listen_type"], "playing_now");
        assert!(playing["payload"][0].get("listened_at").is_none());
    }

    #[test]
    fn kuyruk_kaydi_gidis_donus() {
        let track = Track { id: "7".into(), title: "T".into(), artist: "A".into(), album: "Al".into(), duration: 90.0 };
        let (back, at) = Track::from_json(&track.to_json(42)).unwrap();
        assert_eq!(back, track);
        assert_eq!(at, 42);
    }
}
