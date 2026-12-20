//! Discord durumu: masaüstü istemcisine named pipe (RPC) ve isteğe bağlı bot Gateway bağlantısı.
use crate::lyrics;
use crate::records::live_lyrics;
use crate::settings;
use crate::util::{flag, js_round, num, now_ms, opt_text, text, truthy, J};
use anyhow::{anyhow, bail, Result};
use futures_util::{SinkExt, StreamExt};
use parking_lot::Mutex;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::LazyLock;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc;

pub const CLIENT_ID: &str = "1413124017753424052";
const LISTENING: i64 = 2;
const RECONNECT_DELAY_MS: u64 = 5000;
const PAUSED_STATE_TEXT: &str = "⏸ Duraklatıldı";
const BRAND_SUFFIX: &str = " • NeptuneMusic ile dinleniyor";
const SERVER_INVITE_URL: &str = "https://discord.gg/6dAdB9UCun";

#[derive(Default)]
struct State {
    connecting: bool,
    ready: bool,
    user: Option<J>,
    sender: Option<mpsc::UnboundedSender<J>>,
    reconnect_pending: bool,
    web_activity: J,
    current_key: Option<String>,
    lyrics_lines: Option<Vec<J>>,
    lyrics_is_ai: bool,
    last_line_index: i64,
    start_ts: f64,
    end_ts: f64,
    song: String,
    artist: String,
    large_image: Option<String>,
    large_text: String,
    paused: bool,
    current_time: f64,
    rate: f64,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State { rate: 1.0, last_line_index: -2, ..Default::default() }));
static GENERATION: AtomicU64 = AtomicU64::new(0);
static LYRICS_GENERATION: AtomicU64 = AtomicU64::new(0);
/// Yerel şarkılar için bulunan herkese açık kapak adresleri (anahtar: "başlık|sanatçı"). Bulunamayanlar da saklanır.
static COVER_LOOKUP: LazyLock<Mutex<std::collections::HashMap<String, Option<String>>>> = LazyLock::new(Default::default);

/// Discord yalnızca herkese açık https görsellerini gösterir; yerel dosya yolu, `file:` ya da `data:` adresleri
/// gönderilirse kapak boş kalır.
pub fn public_cover(cover: Option<&str>) -> Option<String> {
    cover.map(str::trim).filter(|c| c.len() >= 12 && c.len() <= 256 && c.get(..8).map(|p| p.eq_ignore_ascii_case("https://")).unwrap_or(false)).map(str::to_string)
}

pub fn deezer_cover_from(body: &J) -> Option<String> {
    let album = body.pointer("/data/0/album")?;
    ["cover_xl", "cover_big", "cover_medium"].iter().find_map(|k| album.get(*k).and_then(J::as_str)).filter(|c| c.starts_with("https://")).map(str::to_string)
}

async fn lookup_cover(title: &str, artist: &str) -> Option<String> {
    let queries = [format!("artist:\"{artist}\" track:\"{title}\""), format!("{artist} {title}")];
    for q in queries.iter().filter(|q| !q.trim().is_empty()) {
        let resp = crate::net::client().get("https://api.deezer.com/search").query(&[("q", q.as_str()), ("limit", "1")]).timeout(std::time::Duration::from_secs(8)).send().await.ok()?;
        if !resp.status().is_success() {
            continue;
        }
        if let Some(found) = resp.json::<J>().await.ok().as_ref().and_then(deezer_cover_from) {
            return Some(found);
        }
    }
    None
}

fn slice128(value: &str) -> String {
    String::from_utf16_lossy(&value.encode_utf16().take(128).collect::<Vec<_>>())
}

pub fn format_rate_state(value: &str, rate: f64) -> String {
    if (rate - 1.0).abs() < 0.001 {
        return value.to_string();
    }
    let formatted = format!("{rate:.2}");
    let trimmed = formatted.trim_end_matches('0').trim_end_matches('.');
    if value.is_empty() {
        format!("{trimmed}×")
    } else {
        format!("{value} • {trimmed}×")
    }
}

pub fn build_large_text(name: &str, artist: &str, playlist: &str, show_app: bool, show_playlist: bool) -> String {
    let mut out = format!("{name} - {artist}");
    if show_app {
        out.push_str(BRAND_SUFFIX);
    }
    if show_playlist && !playlist.is_empty() {
        let with = format!("{out} • {playlist}");
        if with.encode_utf16().count() <= 128 {
            out = with;
        }
    }
    slice128(&out)
}

// ---- Masaüstü RPC bağlantısı ---------------------------------------------------------------
pub fn encode_frame(op: u32, payload: &J) -> Vec<u8> {
    let body = payload.to_string().into_bytes();
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(&body);
    frame
}

async fn read_frame<R: AsyncReadExt + Unpin>(reader: &mut R) -> Result<(u32, J)> {
    let mut header = [0u8; 8];
    reader.read_exact(&mut header).await?;
    let op = u32::from_le_bytes(header[0..4].try_into().unwrap());
    let len = u32::from_le_bytes(header[4..8].try_into().unwrap()) as usize;
    if len > 4 * 1024 * 1024 {
        bail!("Discord çerçevesi çok büyük.");
    }
    let mut body = vec![0u8; len];
    reader.read_exact(&mut body).await?;
    Ok((op, serde_json::from_slice(&body)?))
}

#[cfg(windows)]
async fn open_pipe() -> Result<tokio::net::windows::named_pipe::NamedPipeClient> {
    use tokio::net::windows::named_pipe::ClientOptions;
    for i in 0..10 {
        if let Ok(pipe) = ClientOptions::new().open(format!(r"\\.\pipe\discord-ipc-{i}")) {
            return Ok(pipe);
        }
    }
    Err(anyhow!("Discord IPC bulunamadı"))
}

#[cfg(not(windows))]
async fn open_pipe() -> Result<tokio::net::UnixStream> {
    Err(anyhow!("Discord IPC yalnızca Windows'ta destekleniyor"))
}

pub fn avatar_url(user: &J) -> String {
    match (opt_text(user, "avatar"), opt_text(user, "id")) {
        (Some(avatar), Some(id)) => format!("https://cdn.discordapp.com/avatars/{id}/{avatar}.png?size=256"),
        _ => "https://cdn.discordapp.com/embed/avatars/0.png".to_string(),
    }
}

fn map_user(user: &J) -> J {
    let username = text(user, "username");
    let disc = text(user, "discriminator");
    json!({
        "id": text(user, "id"), "username": username,
        "discriminator": if disc.is_empty() || disc == "0" { J::Null } else { json!(disc) },
        "globalName": opt_text(user, "global_name").or_else(|| opt_text(user, "globalName")).unwrap_or_else(|| username.to_string()),
        "avatar": user.get("avatar").cloned().unwrap_or(J::Null),
        "avatarUrl": avatar_url(user),
        "flags": user.get("public_flags").or_else(|| user.get("flags")).cloned().unwrap_or(json!(0)),
    })
}

async fn run_connection(generation: u64, mut outgoing: mpsc::UnboundedReceiver<J>) -> Result<()> {
    let pipe = open_pipe().await?;
    let (mut reader, mut writer) = tokio::io::split(pipe);
    writer.write_all(&encode_frame(0, &json!({"v": 1, "client_id": CLIENT_ID}))).await?;
    let (op, ready) = read_frame(&mut reader).await?;
    if op == 2 || text(&ready, "evt") != "READY" {
        bail!("Discord el sıkışması reddedildi: {ready}");
    }
    if GENERATION.load(Ordering::SeqCst) != generation {
        return Ok(());
    }
    {
        let mut s = STATE.lock();
        s.ready = true;
        s.connecting = false;
        s.user = ready.pointer("/data/user").map(map_user);
    }
    log::info!("[discord-rpc] bağlantı kuruldu");
    push_current_state();
    loop {
        tokio::select! {
            frame = read_frame(&mut reader) => {
                let (op, data) = frame?;
                match op {
                    2 => bail!("Discord bağlantıyı kapattı"),
                    3 => writer.write_all(&encode_frame(4, &data)).await?,
                    _ => {}
                }
            }
            command = outgoing.recv() => {
                let Some(command) = command else { return Ok(()) };
                writer.write_all(&encode_frame(1, &command)).await?;
            }
        }
    }
}

fn schedule_reconnect() {
    {
        let mut s = STATE.lock();
        if s.reconnect_pending || settings::get("discordRpc") == json!(false) {
            return;
        }
        s.reconnect_pending = true;
    }
    let generation = GENERATION.load(Ordering::SeqCst);
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(RECONNECT_DELAY_MS)).await;
        STATE.lock().reconnect_pending = false;
        if generation == GENERATION.load(Ordering::SeqCst) {
            connect();
        }
    });
}

fn connect_with(force: bool) {
    let s = settings::get_all();
    if let Some(token) = opt_text(&s, "discordBotToken") {
        gateway::connect(&token);
    }
    {
        let mut state = STATE.lock();
        if state.connecting || state.ready || (!force && s["discordRpc"] == json!(false)) {
            return;
        }
        state.connecting = true;
    }
    let generation = GENERATION.load(Ordering::SeqCst);
    let (tx, rx) = mpsc::unbounded_channel();
    STATE.lock().sender = Some(tx);
    tauri::async_runtime::spawn(async move {
        let result = run_connection(generation, rx).await;
        if GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        if let Err(e) = result {
            log::warn!("[discord-rpc] bağlanılamadı (Discord kapalı olabilir): {e}");
        }
        {
            let mut state = STATE.lock();
            state.ready = false;
            state.connecting = false;
            state.sender = None;
            state.user = None;
        }
        schedule_reconnect();
    });
}

pub fn connect() {
    connect_with(false);
}

// ---- Etkinlik gönderimi --------------------------------------------------------------------
fn non_empty(value: String) -> J {
    if value.is_empty() {
        J::Null
    } else {
        json!(value)
    }
}

pub fn build_rpc_activity(details: &str, state: &str, song: &str, timestamps: Option<(f64, f64)>, large_image: Option<&str>, large_text: &str, show_cover: bool, show_button: bool) -> J {
    let mut activity = json!({"type": LISTENING, "name": song});
    if let J::String(v) = non_empty(slice128(if details.is_empty() { song } else { details })) {
        activity["details"] = json!(v);
    }
    if let J::String(v) = non_empty(slice128(state)) {
        activity["state"] = json!(v);
    }
    if let Some((start, end)) = timestamps {
        activity["timestamps"] = json!({"start": js_round(start) as i64, "end": js_round(end) as i64});
    }
    if show_cover {
        let mut assets = serde_json::Map::new();
        if let Some(image) = large_image {
            assets.insert("large_image".into(), json!(image));
        }
        if !large_text.is_empty() {
            assets.insert("large_text".into(), json!(large_text));
        }
        if !assets.is_empty() {
            activity["assets"] = J::Object(assets);
        }
    }
    if show_button {
        activity["buttons"] = json!([{"label": "Discord Sunucusu", "url": SERVER_INVITE_URL}, {"label": "Neptune Music", "url": SERVER_INVITE_URL}]);
    }
    activity
}

fn push_activity(details: &str, state: &str, with_timestamps: bool) {
    let s = settings::get_all();
    let show_elapsed = flag(&s, "discordShowElapsed");
    let show_cover = s["discordShowCover"] != json!(false);
    let show_button = s["discordShowServerButton"] != json!(false);
    let mut st = STATE.lock();
    let details_text = slice128(if details.is_empty() { &st.song } else { details });
    let state_text = slice128(if state.is_empty() { &st.artist } else { state });
    let line = st.lyrics_lines.as_ref().and_then(|l| usize::try_from(st.last_line_index).ok().and_then(|i| l.get(i))).map(|l| text(l, "text").to_string());
    let web = json!({
        "application_id": CLIENT_ID, "name": "Neptune Music", "type": LISTENING, "details": non_empty(details_text), "state": non_empty(state_text),
        "timestamps": if with_timestamps && show_elapsed { json!({"start": js_round(st.start_ts) as i64, "end": js_round(st.end_ts) as i64}) } else { J::Null },
        "assets": {
            "large_image": if show_cover { json!(st.large_image.clone().unwrap_or_else(|| "neptune_icon".to_string())) } else { J::Null },
            "large_text": if show_cover && !st.large_text.is_empty() { json!(st.large_text) } else { J::Null },
            "small_image": "neptune_icon", "small_text": "Neptune Music",
        },
        "buttons": if show_button { json!([{"label": "Discord Sunucusu", "url": SERVER_INVITE_URL}, {"label": "Neptune Music", "url": SERVER_INVITE_URL}]) } else { J::Null },
        "metadata": {"title": st.song, "artist": st.artist, "songName": st.song, "artistName": st.artist, "isPaused": st.paused, "currentTime": st.current_time, "playbackRate": st.rate, "lyricsLine": line, "updatedAt": now_ms()},
    });
    st.web_activity = web.clone();
    let gateway_activity = json!({"songName": st.song, "artistName": st.artist, "details": details, "state": state, "startTs": st.start_ts, "endTs": st.end_ts, "isPaused": st.paused});
    let timestamps = (with_timestamps && show_elapsed).then_some((st.start_ts, st.end_ts));
    let activity = build_rpc_activity(details, state, &st.song, timestamps, st.large_image.as_deref(), &st.large_text, show_cover, show_button);
    let sender = if st.ready { st.sender.clone() } else { None };
    drop(st);
    notify_activity(&web);
    gateway::update_presence(gateway_activity);
    if let Some(sender) = sender {
        let command = json!({"cmd": "SET_ACTIVITY", "args": {"pid": std::process::id(), "activity": activity}, "nonce": uuid::Uuid::new_v4().to_string()});
        let _ = sender.send(command);
    }
}

fn notify_activity(activity: &J) {
    if crate::api_server::is_running() {
        crate::api_server::broadcast("discord-rpc:activity", activity.clone());
    }
}

fn push_current_state() {
    let (song, artist, paused, rate) = {
        let s = STATE.lock();
        (s.song.clone(), s.artist.clone(), s.paused, s.rate)
    };
    if song.is_empty() {
        return;
    }
    if paused {
        push_activity(&song, &format_rate_state(PAUSED_STATE_TEXT, rate), false);
    } else {
        push_activity(&song, &format_rate_state(&artist, rate), true);
    }
}

async fn resolve_transcribed(id: &str, file: &str, language: Option<&str>) -> Option<J> {
    let s = settings::get_all();
    if s["discordShowAiLyrics"] == json!(false) || !flag(&s, "liveLyricsTranscription") || id.is_empty() || file.is_empty() {
        return None;
    }
    if let Some(cached) = live_lyrics::get(id) {
        return Some(cached);
    }
    let model = opt_text(&s, "aiModel").unwrap_or_else(|| "large-v3-turbo".into());
    match crate::ml::transcribe_file(file, language, json!({"modelName": model, "lowPower": flag(&s, "aiLowPower")}), None).await {
        Ok(lines) => {
            if lines.as_array().map(|l| !l.is_empty()).unwrap_or(false) {
                live_lyrics::save(id, &lines);
            }
            Some(lines)
        }
        Err(e) => {
            log::warn!("[discord-rpc] söz tanıma başarısız: {e}");
            None
        }
    }
}

pub fn now_playing(info: J) {
    let title = text(&info, "title").to_string();
    if title.is_empty() {
        return;
    }
    let artist = text(&info, "artist").to_string();
    let s = settings::get_all();
    let key = format!("{title}|{artist}").to_lowercase();
    let current = info.get("currentTime").and_then(J::as_f64).unwrap_or(0.0);
    let duration = info.get("duration").and_then(J::as_f64).unwrap_or(0.0);
    let rate = info.get("playbackRate").and_then(J::as_f64).filter(|r| (0.5..=2.0).contains(r)).unwrap_or(1.0);
    let now = now_ms() as f64 / 1000.0;
    let needs_lookup = public_cover(opt_text(&info, "cover").as_deref()).is_none() && !COVER_LOOKUP.lock().contains_key(&key);
    if needs_lookup {
        COVER_LOOKUP.lock().insert(key.clone(), None);
        let (lookup_key, lookup_title, lookup_artist) = (key.clone(), title.clone(), artist.clone());
        tauri::async_runtime::spawn(async move {
            let found = lookup_cover(&lookup_title, &lookup_artist).await;
            if found.is_none() {
                return;
            }
            COVER_LOOKUP.lock().insert(lookup_key.clone(), found.clone());
            let still_current = {
                let mut st = STATE.lock();
                let same = st.current_key.as_deref() == Some(lookup_key.as_str());
                if same {
                    st.large_image = found;
                }
                same
            };
            if still_current {
                push_current_state();
            }
        });
    }
    let changed = {
        let mut st = STATE.lock();
        let changed = st.current_key.as_deref() != Some(key.as_str());
        st.song = title.clone();
        st.artist = artist.clone();
        st.large_image = public_cover(opt_text(&info, "cover").as_deref()).or_else(|| COVER_LOOKUP.lock().get(&key).cloned().flatten());
        st.large_text = build_large_text(&title, &artist, text(&info, "playlistName"), flag(&s, "discordShowApp"), flag(&s, "discordShowPlaylist"));
        st.rate = rate;
        st.start_ts = now - current / rate;
        st.end_ts = now + (duration - current).max(0.0) / rate;
        st.paused = flag(&info, "isPaused");
        st.current_time = current;
        st.last_line_index = -2;
        if changed {
            st.current_key = Some(key);
            st.lyrics_lines = None;
            st.lyrics_is_ai = false;
        }
        changed
    };
    if changed {
        let generation = LYRICS_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
        let (id, file, language) = (text(&info, "id").to_string(), text(&info, "filePath").to_string(), opt_text(&info, "language"));
        tauri::async_runtime::spawn(async move {
            let found = lyrics::get_lyrics(&title, &artist).await;
            if generation != LYRICS_GENERATION.load(Ordering::SeqCst) {
                return;
            }
            let mut lines = found.as_array().filter(|l| !l.is_empty()).cloned();
            let mut is_ai = false;
            if lines.is_none() && settings::get("discordShowAiLyrics") != json!(false) {
                lines = resolve_transcribed(&id, &file, language.as_deref()).await.and_then(|l| l.as_array().cloned());
                is_ai = lines.is_some();
                if generation != LYRICS_GENERATION.load(Ordering::SeqCst) {
                    return;
                }
            }
            let (paused, position) = {
                let mut st = STATE.lock();
                st.lyrics_is_ai = is_ai;
                st.lyrics_lines = lines;
                st.last_line_index = -2;
                (st.paused, st.current_time)
            };
            if !paused {
                progress(&json!(position));
            }
        });
    }
    push_current_state();
}

pub fn find_current_line(lines: &[J], progress_ms: f64) -> i64 {
    let mut current = -1;
    for (i, line) in lines.iter().enumerate() {
        if line.get("startMs").and_then(J::as_f64).unwrap_or(f64::MAX) <= progress_ms {
            current = i as i64;
        } else {
            break;
        }
    }
    current
}

pub fn progress(current_time: &J) {
    let time = current_time.as_f64().unwrap_or(0.0);
    let s = settings::get_all();
    let (details, state) = {
        let mut st = STATE.lock();
        st.current_time = time;
        if st.paused || st.song.is_empty() || !flag(&s, "discordShowLyrics") || (st.lyrics_is_ai && s["discordShowAiLyrics"] == json!(false)) {
            return;
        }
        let Some(lines) = st.lyrics_lines.clone().filter(|l| !l.is_empty()) else { return };
        let index = find_current_line(&lines, js_round(time * 1000.0));
        if index == st.last_line_index {
            return;
        }
        st.last_line_index = index;
        let current = usize::try_from(index).ok().map(|i| text(&lines[i], "text").to_string()).unwrap_or_default();
        let next = lines.get((index + 1) as usize).map(|l| text(l, "text").to_string()).unwrap_or_default();
        let state_text = if next.is_empty() { st.artist.clone() } else { format!("→ {next}") };
        (if current.is_empty() { st.song.clone() } else { current }, format_rate_state(&state_text, st.rate))
    };
    push_activity(&details, &state, true);
}

fn clear_rpc_activity(sender: Option<mpsc::UnboundedSender<J>>) {
    if let Some(sender) = sender {
        let _ = sender.send(json!({"cmd": "SET_ACTIVITY", "args": {"pid": std::process::id()}, "nonce": uuid::Uuid::new_v4().to_string()}));
    }
}

pub fn cleared() {
    let sender = {
        let mut st = STATE.lock();
        st.current_key = None;
        st.song = String::new();
        st.lyrics_lines = None;
        st.lyrics_is_ai = false;
        st.web_activity = J::Null;
        if st.ready {
            st.sender.clone()
        } else {
            None
        }
    };
    LYRICS_GENERATION.fetch_add(1, Ordering::SeqCst);
    notify_activity(&J::Null);
    gateway::update_presence(J::Null);
    clear_rpc_activity(sender);
}

pub fn shutdown() {
    GENERATION.fetch_add(1, Ordering::SeqCst);
    let sender = {
        let mut st = STATE.lock();
        st.connecting = false;
        st.ready = false;
        st.user = None;
        st.web_activity = J::Null;
        st.sender.take()
    };
    notify_activity(&J::Null);
    gateway::disconnect();
    clear_rpc_activity(sender);
}

pub fn refresh() {
    if !STATE.lock().ready {
        connect();
        return;
    }
    push_current_state();
}

pub fn connected_user() -> J {
    let st = STATE.lock();
    if st.ready {
        st.user.clone().unwrap_or(J::Null)
    } else {
        J::Null
    }
}

pub async fn ensure_connected(timeout_ms: u64) -> J {
    {
        let st = STATE.lock();
        if st.ready && st.user.is_some() {
            return st.user.clone().unwrap();
        }
    }
    if !STATE.lock().connecting {
        connect_with(true);
    }
    let start = now_ms();
    while ((now_ms() - start) as u64) < timeout_ms {
        let user = connected_user();
        if truthy(&user) {
            return user;
        }
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    connected_user()
}

pub fn web_activity() -> J {
    STATE.lock().web_activity.clone()
}

pub fn presence_status() -> J {
    let token = settings::get("discordBotToken");
    let st = STATE.lock();
    json!({
        "desktopConnected": st.ready, "webRpcEnabled": true, "botGatewayConnected": gateway::is_connected(),
        "hasBotToken": token.as_str().map(|t| t.chars().count() > 20).unwrap_or(false),
        "currentTrack": if st.song.is_empty() { J::Null } else { json!({"title": st.song, "artist": st.artist, "isPaused": st.paused}) },
    })
}

pub fn update_custom_activity(custom: J) -> J {
    STATE.lock().web_activity = custom.clone();
    notify_activity(&custom);
    if !text(&custom, "songName").is_empty() {
        gateway::update_presence(custom.clone());
    }
    custom
}

// ---- Bot Gateway ---------------------------------------------------------------------------
pub mod gateway {
    use super::*;
    use tokio_tungstenite::tungstenite::Message;

    const GATEWAY_URL: &str = "wss://gateway.discord.gg/?v=10&encoding=json";
    const RECONNECT_DELAY_MS: u64 = 6000;

    #[derive(Default)]
    struct Gateway {
        running: bool,
        connected: bool,
        token: String,
        activity: J,
        sender: Option<mpsc::UnboundedSender<J>>,
        generation: u64,
    }

    static GATEWAY: LazyLock<Mutex<Gateway>> = LazyLock::new(Default::default);

    pub fn build_presence(act: &J) -> J {
        if text(act, "songName").is_empty() {
            return json!({"since": null, "activities": [{"name": "Neptune Music", "type": 2, "state": "Müzik Dinliyor"}], "status": "online", "afk": false});
        }
        let pick = |a: &str, b: &str| opt_text(act, a).or_else(|| opt_text(act, b)).unwrap_or_default();
        let mut activity = json!({"name": "Neptune Music", "type": 2, "details": slice128(&pick("details", "songName")), "state": slice128(&pick("state", "artistName"))});
        let paused = flag(act, "isPaused");
        if let Some(start) = act.get("startTs").and_then(J::as_f64).filter(|s| *s != 0.0 && !paused) {
            let mut stamps = json!({"start": js_round(start * 1000.0) as i64});
            if let Some(end) = act.get("endTs").and_then(J::as_f64).filter(|e| *e != 0.0) {
                stamps["end"] = json!(js_round(end * 1000.0) as i64);
            }
            activity["timestamps"] = stamps;
        }
        json!({"since": null, "activities": [activity], "status": if paused { "idle" } else { "online" }, "afk": paused})
    }

    pub fn is_connected() -> bool {
        GATEWAY.lock().connected
    }

    pub fn update_presence(act: J) {
        let mut g = GATEWAY.lock();
        g.activity = act.clone();
        if g.connected {
            if let Some(sender) = &g.sender {
                let _ = sender.send(json!({"op": 3, "d": build_presence(&act)}));
            }
        }
    }

    pub fn disconnect() {
        let mut g = GATEWAY.lock();
        g.generation += 1;
        g.connected = false;
        g.running = false;
        g.sender = None;
    }

    pub fn connect(token: &str) {
        let token = token.trim().to_string();
        if token.chars().count() < 20 {
            return;
        }
        let generation = {
            let mut g = GATEWAY.lock();
            g.token = token.clone();
            if g.running {
                return;
            }
            g.running = true;
            g.generation += 1;
            g.generation
        };
        tauri::async_runtime::spawn(async move {
            let result = run(&token, generation).await;
            let again = {
                let mut g = GATEWAY.lock();
                if g.generation != generation {
                    return;
                }
                g.connected = false;
                g.running = false;
                g.sender = None;
                !g.token.is_empty()
            };
            if let Err(e) = result {
                log::warn!("[discord-gateway] Bağlantı kapandı: {e}");
            }
            if again {
                tokio::time::sleep(std::time::Duration::from_millis(RECONNECT_DELAY_MS)).await;
                let current = GATEWAY.lock().generation == generation;
                if current {
                    connect(&token);
                }
            }
        });
    }

    async fn run(token: &str, generation: u64) -> Result<()> {
        let (socket, _) = tokio_tungstenite::connect_async(GATEWAY_URL).await?;
        let (mut write, mut read) = socket.split();
        let (tx, mut rx) = mpsc::unbounded_channel::<J>();
        GATEWAY.lock().sender = Some(tx.clone());
        let mut sequence = J::Null;
        let mut heartbeat = tokio::time::interval(std::time::Duration::from_secs(3600));
        let mut heartbeat_on = false;
        loop {
            if GATEWAY.lock().generation != generation {
                let _ = write.send(Message::Close(None)).await;
                return Ok(());
            }
            tokio::select! {
                message = read.next() => {
                    let Some(message) = message else { bail!("soket kapandı") };
                    let message = message?;
                    let Message::Text(body) = message else {
                        if matches!(message, Message::Close(_)) { bail!("soket kapandı") }
                        continue;
                    };
                    let msg: J = serde_json::from_str(body.as_str())?;
                    if let Some(s) = msg.get("s").filter(|s| !s.is_null()) {
                        sequence = s.clone();
                    }
                    match msg.get("op").and_then(J::as_i64) {
                        Some(10) => {
                            let ms = msg.pointer("/d/heartbeat_interval").and_then(J::as_u64).unwrap_or(41250);
                            heartbeat = tokio::time::interval(std::time::Duration::from_millis(ms));
                            heartbeat_on = true;
                            let activity = GATEWAY.lock().activity.clone();
                            let identify = json!({"op": 2, "d": {"token": token, "intents": 0, "properties": {"os": "windows", "browser": "NeptuneMusic", "device": "NeptuneMusic"}, "presence": build_presence(&activity)}});
                            write.send(Message::text(identify.to_string())).await?;
                        }
                        Some(0) if text(&msg, "t") == "READY" => {
                            let activity = {
                                let mut g = GATEWAY.lock();
                                g.connected = true;
                                g.activity.clone()
                            };
                            log::info!("[discord-gateway] Bot Gateway ile bağlandı");
                            if truthy(&activity) {
                                update_presence(activity);
                            }
                        }
                        Some(9) | Some(7) => bail!("oturum yenilenecek"),
                        _ => {}
                    }
                }
                _ = heartbeat.tick(), if heartbeat_on => {
                    write.send(Message::text(json!({"op": 1, "d": sequence}).to_string())).await?;
                }
                outgoing = rx.recv() => {
                    let Some(outgoing) = outgoing else { return Ok(()) };
                    write.send(Message::text(outgoing.to_string())).await?;
                }
            }
        }
    }
}

#[allow(dead_code)]
fn unused() -> J {
    num(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hiz_metni() {
        assert_eq!(format_rate_state("x", 1.0), "x");
        assert_eq!(format_rate_state("x", 1.25), "x • 1.25×");
        assert_eq!(format_rate_state("", 1.5), "1.5×");
    }

    #[test]
    fn buyuk_gorsel_metni_128_ile_sinirli() {
        assert_eq!(build_large_text("A", "B", "L", true, true), "A - B • NeptuneMusic ile dinleniyor • L");
        assert_eq!(build_large_text("A", "B", "L", false, false), "A - B");
        assert_eq!(build_large_text(&"x".repeat(200), "B", "", false, false).encode_utf16().count(), 128);
    }

    #[test]
    fn rpc_cercevesi() {
        let frame = encode_frame(1, &json!({"a": 1}));
        assert_eq!(&frame[0..4], &1u32.to_le_bytes());
        assert_eq!(&frame[4..8], &7u32.to_le_bytes());
        assert_eq!(&frame[8..], b"{\"a\":1}");
    }

    #[tokio::test]
    async fn cerceve_okuma_gidis_donus() {
        let frame = encode_frame(1, &json!({"evt": "READY"}));
        let mut cursor = std::io::Cursor::new(frame);
        let (op, value) = read_frame(&mut cursor).await.unwrap();
        assert_eq!(op, 1);
        assert_eq!(value["evt"], "READY");
    }

    #[test]
    fn etkinlik_ayarlara_uyar() {
        let a = build_rpc_activity("detay", "durum", "Şarkı", Some((10.4, 20.6)), Some("https://k.jpg"), "büyük", true, true);
        assert_eq!(a["timestamps"], json!({"start": 10, "end": 21}));
        assert_eq!(a["assets"]["large_image"], "https://k.jpg");
        assert_eq!(a["buttons"][0]["label"], "Discord Sunucusu");
        let b = build_rpc_activity("", "", "Şarkı", None, Some("https://k.jpg"), "büyük", false, false);
        assert_eq!(b["details"], "Şarkı");
        assert!(b.get("assets").is_none() && b.get("buttons").is_none() && b.get("timestamps").is_none() && b.get("state").is_none());
    }

    #[test]
    fn gecerli_soz_satiri() {
        let lines = vec![json!({"startMs": 1000}), json!({"startMs": 2000})];
        assert_eq!(find_current_line(&lines, 500.0), -1);
        assert_eq!(find_current_line(&lines, 1500.0), 0);
        assert_eq!(find_current_line(&lines, 9000.0), 1);
    }

    #[test]
    fn gateway_durumu() {
        assert_eq!(gateway::build_presence(&J::Null)["activities"][0]["state"], "Müzik Dinliyor");
        let p = gateway::build_presence(&json!({"songName": "A", "artistName": "B", "startTs": 10.0, "endTs": 20.0, "isPaused": false}));
        assert_eq!(p["activities"][0]["details"], "A");
        assert_eq!(p["activities"][0]["timestamps"]["start"], 10000);
        assert_eq!(p["status"], "online");
        let q = gateway::build_presence(&json!({"songName": "A", "startTs": 10.0, "isPaused": true}));
        assert_eq!(q["status"], "idle");
        assert!(q["activities"][0].get("timestamps").is_none());
    }

    #[test]
    fn discord_yalnizca_herkese_acik_https_kapagi_gonderilir() {
        assert_eq!(public_cover(Some("https://i.ytimg.com/vi/x/hq.jpg")).as_deref(), Some("https://i.ytimg.com/vi/x/hq.jpg"));
        assert_eq!(public_cover(Some("C:\\Muzik\\kapak.jpg")), None);
        assert_eq!(public_cover(Some("file:///C:/covers/a.jpg")), None);
        assert_eq!(public_cover(Some("data:image/jpeg;base64,AAAA")), None);
        assert_eq!(public_cover(Some("http://ornek.test/a.jpg")), None);
        assert_eq!(public_cover(None), None);
    }

    #[test]
    fn deezer_yanitindan_kapak_secilir() {
        let body = json!({"data": [{"album": {"cover_big": "https://c/big.jpg", "cover_xl": "https://c/xl.jpg"}}]});
        assert_eq!(deezer_cover_from(&body).as_deref(), Some("https://c/xl.jpg"));
        assert_eq!(deezer_cover_from(&json!({"data": []})), None);
        assert_eq!(deezer_cover_from(&json!({"data": [{"album": {"cover_xl": "http://c/x.jpg"}}]})), None);
    }
}
