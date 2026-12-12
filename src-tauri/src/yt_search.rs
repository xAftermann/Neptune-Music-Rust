//! yt-dlp'ye bağlı olmayan YouTube araması.
//!
//! YouTube'un kendi web sayfasının kullandığı arama isteği doğrudan yapılır. İstemci sürümü gibi
//! değişen ayarlar elle yazılmaz: arama sayfasından okunur, birkaç saatte bir ve her hatada yeniden
//! alınır. Sonuçlar belirli bir sayfa düzenine bağlı kalmadan, yanıtın içindeki video ve liste
//! kartları aranarak çıkarılır; YouTube düzeni değiştirse de kart biçimlerinden biri tanındığı
//! sürece arama çalışmaya devam eder. Bu yol sonuç vermezse çağıran taraf yt-dlp'ye geçer.
use crate::util::{now_ms, J};
use anyhow::{anyhow, bail, Result};
use parking_lot::Mutex;
use regex::Regex;
use serde_json::json;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use std::time::Duration;

pub const DEFAULT_BASE: &str = "https://www.youtube.com";
/// Arama süzgeci: yalnızca videolar.
pub const VIDEO_PARAMS: &str = "EgIQAQ==";
/// Arama süzgeci: yalnızca oynatma listeleri.
pub const PLAYLIST_PARAMS: &str = "EgIQAw==";
const CONFIG_TTL_MS: i64 = 6 * 60 * 60 * 1000;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(8);
const MAX_PAGES: usize = 4;
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
/// Avrupa'daki çerez onay sayfasını atlar.
const CONSENT_COOKIE: &str = "SOCS=CAI";

static CONFIG_VALUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#""(INNERTUBE_CLIENT_VERSION|INNERTUBE_API_KEY|VISITOR_DATA)"\s*:\s*"([^"\\]+)""#).unwrap());
static FIRST_NUMBER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\d[\d.,\u{a0} ]*").unwrap());

/// Arama isteği için gereken, YouTube'un sayfasından okunan ayarlar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClientConfig {
    pub client_version: String,
    pub api_key: Option<String>,
    pub visitor_data: Option<String>,
}

pub fn extract_config(html: &str) -> Option<ClientConfig> {
    let mut values: HashMap<&str, String> = HashMap::new();
    for cap in CONFIG_VALUE.captures_iter(html) {
        let key = cap.get(1).map(|m| m.as_str()).unwrap_or_default();
        values.entry(key).or_insert_with(|| cap[2].to_string());
    }
    let client_version = values.remove("INNERTUBE_CLIENT_VERSION").filter(|v| v.starts_with(|c: char| c.is_ascii_digit()))?;
    Some(ClientConfig { client_version, api_key: values.remove("INNERTUBE_API_KEY"), visitor_data: values.remove("VISITOR_DATA") })
}

/// Sayfadaki `ytInitialData` nesnesini okur. JSON'un nerede bittiği ayrıştırıcıya bırakılır.
pub fn extract_initial_data(html: &str) -> Option<J> {
    for marker in ["var ytInitialData = ", "window[\"ytInitialData\"] = ", "ytInitialData = "] {
        let Some(at) = html.find(marker) else { continue };
        let rest = html[at + marker.len()..].trim_start();
        if !rest.starts_with('{') {
            continue;
        }
        if let Some(Ok(value)) = serde_json::Deserializer::from_str(rest).into_iter::<J>().next() {
            return Some(value);
        }
    }
    None
}

/// YouTube metin alanları düz metin, `simpleText`, `runs` ya da `content` biçiminde gelir.
pub fn text_of(value: &J) -> Option<String> {
    let out = match value {
        J::String(s) => s.clone(),
        J::Object(map) => {
            if let Some(s) = map.get("simpleText").and_then(J::as_str) {
                s.to_string()
            } else if let Some(runs) = map.get("runs").and_then(J::as_array) {
                runs.iter().filter_map(|r| r.get("text").and_then(J::as_str)).collect()
            } else if let Some(s) = map.get("content").and_then(J::as_str) {
                s.to_string()
            } else {
                return None;
            }
        }
        _ => return None,
    };
    let out = out.trim().to_string();
    (!out.is_empty()).then_some(out)
}

/// "4:02" ya da "1:02:03" biçimindeki süreyi saniyeye çevirir.
pub fn parse_duration(value: &str) -> Option<f64> {
    let parts: Vec<&str> = value.trim().split(':').collect();
    if !(2..=3).contains(&parts.len()) || parts.iter().any(|p| p.is_empty() || !p.chars().all(|c| c.is_ascii_digit())) {
        return None;
    }
    Some(parts.iter().fold(0.0, |acc, p| acc * 60.0 + p.parse::<f64>().unwrap_or(0.0)))
}

/// "60 videos", "1.234 video" gibi metinlerden sayıyı çıkarır.
pub fn parse_count(value: &str) -> Option<u64> {
    let m = FIRST_NUMBER.find(value)?;
    m.as_str().chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()
}

fn at<'a>(value: &'a J, path: &[&str]) -> Option<&'a J> {
    path.iter().try_fold(value, |v, key| v.get(*key))
}

fn https(url: &str) -> String {
    if let Some(rest) = url.strip_prefix("//") { format!("https://{rest}") } else { url.to_string() }
}

fn thumbnails_from(list: Option<&J>) -> Vec<J> {
    list.and_then(J::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| {
            let url = t.get("url").and_then(J::as_str)?;
            Some(json!({"url": https(url), "width": t.get("width"), "height": t.get("height")}))
        })
        .collect()
}

/// Bir alt ağaçta adı verilen anahtarın ilk değerini bulur.
fn find_key<'a>(value: &'a J, key: &str) -> Option<&'a J> {
    match value {
        J::Object(map) => map.get(key).or_else(|| map.values().find_map(|v| find_key(v, key))),
        J::Array(items) => items.iter().find_map(|v| find_key(v, key)),
        _ => None,
    }
}

fn all_badge_texts(value: &J, out: &mut Vec<String>) {
    match value {
        J::Object(map) => {
            for (key, inner) in map {
                if key == "thumbnailBadgeViewModel" || key == "thumbnailOverlayTimeStatusRenderer" {
                    if let Some(t) = inner.get("text").and_then(text_of) {
                        out.push(t);
                    }
                }
                all_badge_texts(inner, out);
            }
        }
        J::Array(items) => items.iter().for_each(|v| all_badge_texts(v, out)),
        _ => {}
    }
}

fn is_live(renderer: &J) -> bool {
    let s = renderer.to_string();
    s.contains("BADGE_STYLE_TYPE_LIVE_NOW") || s.contains("\"style\":\"LIVE\"") || renderer.get("upcomingEventData").is_some()
}

fn video_entry(id: &str, title: Option<String>, channel: Option<String>, duration: Option<f64>, thumbnails: Vec<J>) -> Option<J> {
    let title = title?;
    (id.len() == 11).then(|| json!({"id": id, "title": title, "channel": channel, "duration": duration, "thumbnails": thumbnails}))
}

fn from_video_renderer(v: &J) -> Option<J> {
    if is_live(v) {
        return None;
    }
    let id = v.get("videoId").and_then(J::as_str)?;
    let channel = ["ownerText", "longBylineText", "shortBylineText"].iter().find_map(|k| v.get(*k).and_then(text_of));
    let duration = v.get("lengthText").and_then(text_of).and_then(|t| parse_duration(&t)).or_else(|| {
        let mut badges = Vec::new();
        all_badge_texts(v, &mut badges);
        badges.iter().find_map(|t| parse_duration(t))
    });
    video_entry(id, v.get("title").and_then(text_of), channel, duration, thumbnails_from(at(v, &["thumbnail", "thumbnails"])))
}

fn lockup_channel(v: &J) -> Option<String> {
    let rows = at(v, &["metadata", "lockupMetadataViewModel", "metadata", "contentMetadataViewModel", "metadataRows"])?.as_array()?;
    rows.iter().find_map(|row| row.get("metadataParts")?.as_array()?.first()?.get("text").and_then(text_of))
}

fn lockup_thumbnails(v: &J) -> Vec<J> {
    v.get("contentImage").and_then(|img| find_key(img, "sources")).map(|s| thumbnails_from(Some(s))).unwrap_or_default()
}

fn from_lockup_video(v: &J) -> Option<J> {
    if is_live(v) {
        return None;
    }
    let id = v.get("contentId").and_then(J::as_str)?;
    let mut badges = Vec::new();
    all_badge_texts(v, &mut badges);
    let duration = badges.iter().find_map(|t| parse_duration(t));
    let title = at(v, &["metadata", "lockupMetadataViewModel", "title"]).and_then(text_of);
    video_entry(id, title, lockup_channel(v), duration, lockup_thumbnails(v))
}

const SHORTS_KEYS: [&str; 3] = ["shortsLockupViewModel", "reelItemRenderer", "reelShelfRenderer"];
const VIDEO_KEYS: [&str; 4] = ["videoRenderer", "compactVideoRenderer", "gridVideoRenderer", "videoWithContextRenderer"];

fn walk_videos(value: &J, out: &mut Vec<J>) {
    match value {
        J::Object(map) => {
            for (key, inner) in map {
                if SHORTS_KEYS.contains(&key.as_str()) {
                    continue;
                }
                if VIDEO_KEYS.contains(&key.as_str()) {
                    out.extend(from_video_renderer(inner));
                } else if key == "lockupViewModel" && inner.get("contentType").and_then(J::as_str).is_some_and(|t| t.contains("VIDEO")) {
                    out.extend(from_lockup_video(inner));
                } else {
                    walk_videos(inner, out);
                }
            }
        }
        J::Array(items) => items.iter().for_each(|v| walk_videos(v, out)),
        _ => {}
    }
}

/// Tanınan kart bulunamazsa son çare: `videoId` ve başlık taşıyan her nesne bir sonuç sayılır.
fn walk_generic(value: &J, out: &mut Vec<J>) {
    match value {
        J::Object(map) => {
            if let (Some(id), Some(title)) = (map.get("videoId").and_then(J::as_str), map.get("title").and_then(text_of)) {
                if !is_live(value) {
                    let channel = ["ownerText", "longBylineText", "shortBylineText"].iter().find_map(|k| map.get(*k).and_then(text_of));
                    let mut badges = Vec::new();
                    all_badge_texts(value, &mut badges);
                    let duration = map.get("lengthText").and_then(text_of).and_then(|t| parse_duration(&t)).or_else(|| badges.iter().find_map(|t| parse_duration(t)));
                    out.extend(video_entry(id, Some(title), channel, duration, thumbnails_from(at(value, &["thumbnail", "thumbnails"]))));
                }
                return;
            }
            for (key, inner) in map {
                if !SHORTS_KEYS.contains(&key.as_str()) {
                    walk_generic(inner, out);
                }
            }
        }
        J::Array(items) => items.iter().for_each(|v| walk_generic(v, out)),
        _ => {}
    }
}

fn dedupe(items: Vec<J>) -> Vec<J> {
    let mut seen = HashSet::new();
    items.into_iter().filter(|e| seen.insert(e.get("id").and_then(J::as_str).unwrap_or_default().to_string())).collect()
}

/// Arama yanıtındaki videolar, yt-dlp'nin `--flat-playlist` çıktısıyla aynı alan adlarıyla.
pub fn parse_videos(data: &J) -> Vec<J> {
    let mut out = Vec::new();
    walk_videos(data, &mut out);
    if out.is_empty() {
        walk_generic(data, &mut out);
    }
    dedupe(out)
}

fn from_lockup_playlist(v: &J) -> Option<J> {
    let id = v.get("contentId").and_then(J::as_str)?;
    // "RD" ile başlayan karışımlar sonsuz listelerdir; aranan sanatçı listesi değildir.
    if id.starts_with("RD") {
        return None;
    }
    let title = at(v, &["metadata", "lockupMetadataViewModel", "title"]).and_then(text_of)?;
    let mut badges = Vec::new();
    all_badge_texts(v, &mut badges);
    let count = badges.iter().find_map(|t| parse_count(t));
    let thumb = lockup_thumbnails(v).last().and_then(|t| t.get("url").cloned()).unwrap_or(J::Null);
    Some(json!({"id": id, "title": title, "channel": lockup_channel(v).unwrap_or_default(), "thumbnail": thumb, "trackCount": count}))
}

fn from_playlist_renderer(v: &J) -> Option<J> {
    let id = v.get("playlistId").and_then(J::as_str)?;
    if id.starts_with("RD") {
        return None;
    }
    let title = v.get("title").and_then(text_of)?;
    let channel = ["shortBylineText", "longBylineText", "ownerText"].iter().find_map(|k| v.get(*k).and_then(text_of)).unwrap_or_default();
    let thumbs = v.get("thumbnails").and_then(J::as_array).and_then(|t| t.first()).map(|t| thumbnails_from(t.get("thumbnails"))).unwrap_or_default();
    let thumb = thumbs.last().and_then(|t| t.get("url").cloned()).unwrap_or(J::Null);
    let count = v.get("videoCount").and_then(|c| c.as_str().map(str::to_string).or_else(|| text_of(c))).and_then(|t| parse_count(&t));
    Some(json!({"id": id, "title": title, "channel": channel, "thumbnail": thumb, "trackCount": count}))
}

fn walk_playlists(value: &J, out: &mut Vec<J>) {
    match value {
        J::Object(map) => {
            for (key, inner) in map {
                if key == "lockupViewModel" && inner.get("contentType").and_then(J::as_str).is_some_and(|t| t.contains("PLAYLIST")) {
                    out.extend(from_lockup_playlist(inner));
                } else if key == "playlistRenderer" {
                    out.extend(from_playlist_renderer(inner));
                } else {
                    walk_playlists(inner, out);
                }
            }
        }
        J::Array(items) => items.iter().for_each(|v| walk_playlists(v, out)),
        _ => {}
    }
}

/// Arama yanıtındaki oynatma listeleri: `id`, `title`, `channel`, `thumbnail`, `trackCount`.
pub fn parse_playlists(data: &J) -> Vec<J> {
    let mut out = Vec::new();
    walk_playlists(data, &mut out);
    dedupe(out)
}

/// Sonraki sonuç sayfasının anahtarı. Üstteki süzgeç düğmeleri de aynı biçimde anahtar taşır;
/// bu yüzden yalnızca sonuç listesinin sonundaki `continuationItemRenderer` içindeki alınır.
pub fn continuation_token(data: &J) -> Option<String> {
    fn walk(value: &J, inside: bool, found: &mut Option<String>) {
        if found.is_some() {
            return;
        }
        match value {
            J::Object(map) => {
                if inside {
                    if let Some(token) = map.get("continuationCommand").and_then(|c| c.get("token")).and_then(J::as_str) {
                        *found = Some(token.to_string());
                        return;
                    }
                }
                for (key, inner) in map {
                    walk(inner, inside || key == "continuationItemRenderer", found);
                }
            }
            J::Array(items) => items.iter().for_each(|v| walk(v, inside, found)),
            _ => {}
        }
    }
    let mut found = None;
    walk(data, false, &mut found);
    found
}

/// İstek gövdesi; `visitorData` varsa bölgeye uygun sonuç için eklenir.
pub fn request_body(config: &ClientConfig, query: Option<&str>, params: Option<&str>, continuation: Option<&str>) -> J {
    let mut client = json!({"clientName": "WEB", "clientVersion": config.client_version, "hl": "en"});
    if let Some(visitor) = &config.visitor_data {
        client["visitorData"] = json!(visitor);
    }
    let mut body = json!({"context": {"client": client}});
    if let Some(token) = continuation {
        body["continuation"] = json!(token);
    } else {
        body["query"] = json!(query.unwrap_or_default());
        if let Some(p) = params {
            body["params"] = json!(p);
        }
    }
    body
}

// ---- Ağ ----------------------------------------------------------------------------------

static CONFIG: LazyLock<Mutex<HashMap<String, (i64, ClientConfig)>>> = LazyLock::new(Default::default);

fn cached_config(base: &str) -> Option<ClientConfig> {
    let now = now_ms();
    CONFIG.lock().get(base).filter(|(at, _)| now - at < CONFIG_TTL_MS).map(|(_, c)| c.clone())
}

fn store_config(base: &str, config: ClientConfig) {
    CONFIG.lock().insert(base.to_string(), (now_ms(), config));
}

fn forget_config(base: &str) {
    CONFIG.lock().remove(base);
}

/// Sınama sunucusu için adres ortam değişkeniyle değiştirilebilir (yalnızca bu bilgisayar ya da https).
pub fn base_url() -> String {
    match std::env::var("NEPTUNE_YT_BASE") {
        Ok(value) if crate::ytdlp_update::is_allowed_base(&value) => value.trim_end_matches('/').to_string(),
        _ => DEFAULT_BASE.to_string(),
    }
}

/// Arama sayfasını indirir: hem güncel istemci ayarlarını hem de ilk sonuç sayfasını verir.
async fn fetch_results_page(base: &str, query: &str, params: &str) -> Result<J> {
    let url = format!("{base}/results?search_query={}&sp={}", crate::net::encode_component(query), crate::net::encode_component(params));
    let response = crate::net::client()
        .get(url)
        .header("User-Agent", USER_AGENT)
        .header("Accept-Language", "en-US,en;q=0.9")
        .header("Cookie", CONSENT_COOKIE)
        .timeout(REQUEST_TIMEOUT)
        .send()
        .await?;
    if !response.status().is_success() {
        bail!("YouTube arama sayfası {} döndürdü", response.status());
    }
    let html = response.text().await?;
    if let Some(config) = extract_config(&html) {
        store_config(base, config);
    }
    extract_initial_data(&html).ok_or_else(|| anyhow!("YouTube arama sayfasında sonuç verisi bulunamadı"))
}

async fn api_search(base: &str, config: &ClientConfig, body: &J) -> Result<J> {
    let mut url = format!("{base}/youtubei/v1/search?prettyPrint=false");
    if let Some(key) = &config.api_key {
        url.push_str("&key=");
        url.push_str(&crate::net::encode_component(key));
    }
    let response = crate::net::client()
        .post(url)
        .header("User-Agent", USER_AGENT)
        .header("Cookie", CONSENT_COOKIE)
        .header("Origin", base)
        .header("X-YouTube-Client-Name", "1")
        .header("X-YouTube-Client-Version", &config.client_version)
        .json(body)
        .timeout(REQUEST_TIMEOUT)
        .send()
        .await?;
    if !response.status().is_success() {
        bail!("YouTube arama isteği {} döndürdü", response.status());
    }
    Ok(response.json().await?)
}

/// İlk sayfa: kayıtlı ayarlarla istek; ayar yoksa ya da istek başarısızsa (ör. YouTube eski istemci
/// sürümünü artık kabul etmiyorsa) ayarlar arama sayfasından tazelenir ve sonuçlar oradan okunur.
async fn first_page(base: &str, query: &str, params: &str, parse: fn(&J) -> Vec<J>) -> Result<J> {
    if let Some(config) = cached_config(base) {
        match api_search(base, &config, &request_body(&config, Some(query), Some(params), None)).await {
            Ok(data) if !parse(&data).is_empty() => return Ok(data),
            Ok(_) => log::info!("[youtube] arama isteği sonuç vermedi; ayarlar sayfadan tazeleniyor"),
            Err(e) => log::info!("[youtube] arama isteği başarısız ({e}); ayarlar sayfadan tazeleniyor"),
        }
        forget_config(base);
    }
    fetch_results_page(base, query, params).await
}

pub async fn search_videos_at(base: &str, query: &str, count: usize) -> Result<Vec<J>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let first = first_page(base, query, VIDEO_PARAMS, parse_videos).await?;
    let mut results = parse_videos(&first);
    let mut token = continuation_token(&first);
    let mut pages = 1;
    while results.len() < count && pages < MAX_PAGES {
        let (Some(next), Some(config)) = (token.take(), cached_config(base)) else { break };
        let Ok(data) = api_search(base, &config, &request_body(&config, None, None, Some(&next))).await else { break };
        pages += 1;
        let before = results.len();
        results = dedupe(results.into_iter().chain(parse_videos(&data)).collect());
        if results.len() == before {
            break;
        }
        token = continuation_token(&data);
    }
    results.truncate(count);
    Ok(results)
}

pub async fn search_playlists_at(base: &str, query: &str, count: usize) -> Result<Vec<J>> {
    let query = query.trim();
    if query.is_empty() {
        return Ok(Vec::new());
    }
    let data = first_page(base, query, PLAYLIST_PARAMS, parse_playlists).await?;
    let mut results = parse_playlists(&data);
    results.truncate(count);
    Ok(results)
}

pub async fn search_videos(query: &str, count: usize) -> Result<Vec<J>> {
    search_videos_at(&base_url(), query, count).await
}

pub async fn search_playlists(query: &str, count: usize) -> Result<Vec<J>> {
    search_playlists_at(&base_url(), query, count).await
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> J {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/youtube").join(name);
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    #[test]
    fn sure_metni_saniyeye_cevrilir() {
        assert_eq!(parse_duration("4:02"), Some(242.0));
        assert_eq!(parse_duration("1:02:03"), Some(3723.0));
        assert_eq!(parse_duration("LIVE"), None);
        assert_eq!(parse_duration("4:"), None);
        assert_eq!(parse_duration("1:2:3:4"), None);
    }

    #[test]
    fn sayi_metinden_okunur() {
        assert_eq!(parse_count("60 videos"), Some(60));
        assert_eq!(parse_count("1,234 videos"), Some(1234));
        assert_eq!(parse_count("1.234 video"), Some(1234));
        assert_eq!(parse_count("Playlist"), None);
    }

    #[test]
    fn metin_alanlarinin_tum_bicimleri() {
        assert_eq!(text_of(&json!({"runs": [{"text": "A"}, {"text": "B"}]})), Some("AB".into()));
        assert_eq!(text_of(&json!({"simpleText": " X "})), Some("X".into()));
        assert_eq!(text_of(&json!({"content": "Y"})), Some("Y".into()));
        assert_eq!(text_of(&json!("Z")), Some("Z".into()));
        assert_eq!(text_of(&json!({"runs": []})), None);
    }

    #[test]
    fn sayfadan_ayarlar_ve_sonuclar_okunur() {
        let data = fixture("search-videos.json");
        let html = format!(
            r#"<html><script>ytcfg.set({{"INNERTUBE_API_KEY":"anahtar","INNERTUBE_CLIENT_VERSION":"2.20990101.00.00","VISITOR_DATA":"ziyaretci"}});</script><script nonce="x">var ytInitialData = {};</script><script>var sonraki = {{"a": 1}};</script></html>"#,
            data
        );
        let config = extract_config(&html).unwrap();
        assert_eq!(config, ClientConfig { client_version: "2.20990101.00.00".into(), api_key: Some("anahtar".into()), visitor_data: Some("ziyaretci".into()) });
        assert_eq!(extract_initial_data(&html).unwrap(), data);
        assert!(extract_config("<html></html>").is_none());
        assert!(extract_initial_data("<html>var ytInitialData = '\\x7b';</html>").is_none());
    }

    #[test]
    fn gercek_yanittan_videolar_cikarilir() {
        let videos = parse_videos(&fixture("search-videos.json"));
        assert_eq!(videos.len(), 6);
        let first = &videos[0];
        assert_eq!(first["id"], "SCZgGVqVsbY");
        assert_eq!(first["title"], "TARKAN - Dudu (Official Music Video)");
        assert_eq!(first["channel"], "Tarkan");
        assert_eq!(first["duration"], 264.0);
        assert!(first["thumbnails"].as_array().unwrap().last().unwrap()["url"].as_str().unwrap().starts_with("https://i.ytimg.com/vi/SCZgGVqVsbY/"));
        // yt-dlp çıktısıyla aynı alan adları: mevcut eşleme olduğu gibi kullanılır.
        let mapped = crate::recommendations::map_entries(&videos);
        assert_eq!(mapped.len(), 6);
        assert_eq!(mapped[0]["artist"], "Tarkan");
        assert_eq!(mapped[0]["url"], "https://www.youtube.com/watch?v=SCZgGVqVsbY");
        assert_eq!(continuation_token(&fixture("search-videos.json")).as_deref(), Some("sayfa-2"));
    }

    #[test]
    fn suzgec_dugmelerinin_anahtari_alinmaz() {
        // Gerçek yanıtta "header" anahtarı sonuç listesinden sonra gelir ve süzgeç düğmeleri de
        // continuationCommand taşır.
        let data = json!({
            "contents": {"sectionListRenderer": {"contents": [
                {"itemSectionRenderer": {"contents": []}},
                {"continuationItemRenderer": {"continuationEndpoint": {"continuationCommand": {"token": "dogru"}}}}
            ]}},
            "header": {"chipCloudRenderer": {"chips": [{"chipCloudChipRenderer": {"navigationEndpoint": {"continuationCommand": {"token": "suzgec"}}}}]}}
        });
        assert_eq!(continuation_token(&data).as_deref(), Some("dogru"));
        assert_eq!(continuation_token(&json!({"header": {"continuationCommand": {"token": "x"}}})), None);
    }

    #[test]
    fn gercek_yanittan_listeler_cikarilir() {
        let lists = parse_playlists(&fixture("search-playlists.json"));
        assert_eq!(lists.len(), 4);
        assert_eq!(lists[0]["id"], "PLbITJT-3jGnZ7KyIeEcVzK6EI3diis_6f");
        assert_eq!(lists[0]["title"], "Tarkan - En iyiler");
        assert_eq!(lists[0]["channel"], "Mert Tunca");
        assert_eq!(lists[0]["trackCount"], 60);
        assert_eq!(lists[1]["trackCount"], 188);
        assert!(lists[0]["thumbnail"].as_str().unwrap().starts_with("https://"));
    }

    #[test]
    fn yeni_kart_bicimi_ve_shorts_ve_canli_yayin() {
        let data = json!({"items": [
            {"lockupViewModel": {"contentId": "AAAAAAAAAAA", "contentType": "LOCKUP_CONTENT_TYPE_VIDEO",
                "contentImage": {"thumbnailViewModel": {"image": {"sources": [{"url": "//i.ytimg.com/a.jpg"}]},
                    "overlays": [{"thumbnailOverlayBadgeViewModel": {"thumbnailBadges": [{"thumbnailBadgeViewModel": {"text": "3:15"}}]}}]}},
                "metadata": {"lockupMetadataViewModel": {"title": {"content": "Yeni Düzen"},
                    "metadata": {"contentMetadataViewModel": {"metadataRows": [{"metadataParts": [{"text": {"content": "Kanal"}}]}]}}}}}},
            {"lockupViewModel": {"contentId": "RDxxxxxxxxx", "contentType": "LOCKUP_CONTENT_TYPE_PLAYLIST",
                "metadata": {"lockupMetadataViewModel": {"title": {"content": "Mix"}}}}},
            {"shortsLockupViewModel": {"onTap": {"videoId": "SSSSSSSSSSS", "title": "kısa"}}},
            {"videoRenderer": {"videoId": "LLLLLLLLLLL", "title": {"runs": [{"text": "Canlı"}]}, "badges": [{"metadataBadgeRenderer": {"style": "BADGE_STYLE_TYPE_LIVE_NOW"}}]}},
            {"videoRenderer": {"videoId": "AAAAAAAAAAA", "title": {"runs": [{"text": "Tekrar"}]}}}
        ]});
        let videos = parse_videos(&data);
        assert_eq!(videos.len(), 1, "{videos:?}");
        assert_eq!(videos[0]["title"], "Yeni Düzen");
        assert_eq!(videos[0]["channel"], "Kanal");
        assert_eq!(videos[0]["duration"], 195.0);
        assert_eq!(videos[0]["thumbnails"][0]["url"], "https://i.ytimg.com/a.jpg");
        assert!(parse_playlists(&data).is_empty(), "karışımlar liste sayılmaz");
    }

    #[test]
    fn taninmayan_duzende_genel_arama_devreye_girer() {
        let data = json!({"tamamenYeni": {"liste": [
            {"birKart": {"videoId": "BBBBBBBBBBB", "title": {"simpleText": "Bilinmeyen Düzen"}, "lengthText": {"simpleText": "2:00"}, "longBylineText": {"runs": [{"text": "Sanatçı"}]}}},
            {"birKart": {"videoId": "kisa", "title": "geçersiz kimlik"}}
        ]}});
        let videos = parse_videos(&data);
        assert_eq!(videos.len(), 1);
        assert_eq!(videos[0]["id"], "BBBBBBBBBBB");
        assert_eq!(videos[0]["channel"], "Sanatçı");
        assert_eq!(videos[0]["duration"], 120.0);
    }

    #[test]
    fn istek_govdesi() {
        let config = ClientConfig { client_version: "2.1".into(), api_key: None, visitor_data: Some("v".into()) };
        let body = request_body(&config, Some("tarkan"), Some(VIDEO_PARAMS), None);
        assert_eq!(body["query"], "tarkan");
        assert_eq!(body["params"], VIDEO_PARAMS);
        assert_eq!(body["context"]["client"]["clientVersion"], "2.1");
        assert_eq!(body["context"]["client"]["visitorData"], "v");
        let next = request_body(&config, None, None, Some("t"));
        assert_eq!(next["continuation"], "t");
        assert!(next.get("query").is_none());
    }
}
