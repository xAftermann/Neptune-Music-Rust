//! Senkron söz arama: önce LRCLIB, bulunamazsa NetEase. Söz parçasından arama Genius ile yapılır.
use crate::lyrics_quality::sanitize_transcribed_line;
use crate::maintenance::clean_track_title;
use crate::net::{client, encode_component};
use crate::util::{js_round, num, opt_text, text, J};
use anyhow::{anyhow, Result};
use parking_lot::Mutex;
use regex::Regex;
use serde_json::json;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::LazyLock;

const LRCLIB_BASE: &str = "https://lrclib.net/api";
const NETEASE_SEARCH_URL: &str = "https://music.163.com/api/search/get/web";
const NETEASE_LYRIC_URL: &str = "https://music.163.com/api/song/lyric";
const GENIUS_SEARCH_URL: &str = "https://genius.com/api/search/multi";
const MIN_MATCH_SCORE: f64 = 0.42;
const MIN_TITLE_SCORE: f64 = 0.40;
const MIN_ARTIST_SCORE: f64 = 0.34;
const MAX_CACHE: usize = 120;

static LRC_LINE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(\d{2}):(\d{2})(?:[.:](\d{2,3}))?\](.*)").unwrap());
static NORM_PAREN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\((?:feat|ft|prod|with)\.?.*?\)").unwrap());
static NORM_BRACKET: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\[(?:feat|ft|prod|with)\.?.*?\]").unwrap());
static NORM_FEAT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)feat\.?\s.*").unwrap());
static NORM_FT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)ft\.?\s.*").unwrap());
static NON_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}\s]").unwrap());
static CHANNEL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(?-u:\b)(müzik|muzik|music|records|record|production|prod|yapım|yapim|medya|media|netd|dokuzsekiz|dokuz\s*sekiz|poll|dmc|avrupa|sony|universal|warner|vevo|topic|official|kanal|channel|tv|label|entertainment|sound|audio|unknown|bilinmeyen)(?-u:\b)").unwrap());
static SEPARATOR: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(.+?)\s+[-–—|]\s+(.+)$").unwrap());
static ARTIST_SPLIT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)[,&/|]|\s+(?:feat|ft|with)\.?\s+").unwrap());

pub fn parse_lrc(lrc: &str) -> Vec<J> {
    let mut lines: Vec<(i64, String)> = Vec::new();
    for raw in lrc.lines() {
        let Some(c) = LRC_LINE.captures(raw.trim()) else { continue };
        let mut ms = c[1].parse::<i64>().unwrap_or(0) * 60000 + c[2].parse::<i64>().unwrap_or(0) * 1000;
        if let Some(frac) = c.get(3) {
            let padded = format!("{:0<3}", frac.as_str());
            ms += padded[..3].parse::<i64>().unwrap_or(0);
        }
        let body = c[4].trim();
        if !body.is_empty() {
            lines.push((ms, sanitize_transcribed_line(body)));
        }
    }
    lines.sort_by_key(|l| l.0);
    lines.into_iter().map(|(ms, t)| json!({"startMs": ms, "text": t})).collect()
}

pub fn parse_plain_lyrics(plain: &str, duration: Option<f64>) -> Option<Vec<J>> {
    let lines: Vec<&str> = plain.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if lines.is_empty() {
        return None;
    }
    let seconds = duration.filter(|d| *d != 0.0).unwrap_or(180.0);
    let total = seconds * 1000.0;
    let step = (total / lines.len() as f64).floor().max(2500.0);
    Some(lines.iter().enumerate().map(|(i, t)| json!({"startMs": num((total - 1000.0).min(i as f64 * step)), "text": sanitize_transcribed_line(t)})).collect())
}

pub fn normalize(input: &str) -> String {
    let mut out = input.replace('İ', "i").replace('I', "ı").to_lowercase();
    for pattern in [&*NORM_PAREN, &*NORM_BRACKET, &*NORM_FEAT, &*NORM_FT, &*NON_WORD] {
        out = pattern.replace_all(&out, " ").into_owned();
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn similarity(a: &str, b: &str) -> f64 {
    let (na, nb) = (normalize(a), normalize(b));
    let ta: HashSet<&str> = na.split(' ').filter(|s| !s.is_empty()).collect();
    let tb: HashSet<&str> = nb.split(' ').filter(|s| !s.is_empty()).collect();
    if ta.is_empty() || tb.is_empty() {
        return 0.0;
    }
    ta.iter().filter(|t| tb.contains(*t)).count() as f64 / ta.len().max(tb.len()) as f64
}

pub fn is_likely_channel(artist: &str) -> bool {
    let trimmed = artist.trim();
    if trimmed.is_empty() {
        return true;
    }
    let lower = trimmed.to_lowercase();
    if ["unknown", "bilinmeyen sanatçı", "bilinmeyen", "various artists"].contains(&lower.as_str()) {
        return true;
    }
    CHANNEL.is_match(trimmed)
}

#[derive(Debug, Default, Clone)]
pub struct TitleArtist {
    pub primary_artist: String,
    pub primary_title: String,
    pub title_artist: String,
    pub pure_title: String,
    pub clean_title: String,
    pub raw_artist: String,
    pub candidate_artists: Vec<String>,
    pub candidate_titles: Vec<String>,
}

fn add_unique(list: &mut Vec<String>, value: &str) {
    if !list.iter().any(|x| x.to_lowercase() == value.to_lowercase()) {
        list.push(value.to_string());
    }
}

pub fn extract_title_artist(title: &str, artist: &str) -> TitleArtist {
    let raw_title = title.replace('\u{a0}', " ").trim().to_string();
    let raw_artist = artist.replace('\u{a0}', " ").trim().to_string();
    let cleaned = clean_track_title(&raw_title).trim().to_string();
    let (mut title_artist, mut pure_title) = (String::new(), cleaned.clone());
    if let Some(c) = SEPARATOR.captures(&cleaned) {
        let (left, right) = (c[1].trim().to_string(), c[2].trim().to_string());
        if !left.is_empty() && !right.is_empty() {
            title_artist = left;
            pure_title = right;
        }
    }
    let channel = is_likely_channel(&raw_artist);
    let mut primary_artist = raw_artist.clone();
    let mut primary_title = cleaned.clone();
    if !title_artist.is_empty() && !pure_title.is_empty() {
        if raw_artist.is_empty() || channel || similarity(&raw_artist, &title_artist) < 0.5 {
            primary_artist = title_artist.clone();
        }
        primary_title = pure_title.clone();
    } else if channel {
        primary_artist = String::new();
    }
    let mut artists: Vec<String> = Vec::new();
    let add_artist = |list: &mut Vec<String>, a: &str| {
        let t = a.replace('\u{a0}', " ").trim().to_string();
        let lower = t.to_lowercase();
        if t.is_empty() || lower == "unknown" || lower == "bilinmeyen sanatçı" {
            return;
        }
        add_unique(list, &t);
        let parts: Vec<&str> = ARTIST_SPLIT.split(&t).map(str::trim).filter(|p| !p.is_empty()).collect();
        if parts.len() > 1 {
            for p in parts {
                add_unique(list, p);
            }
        }
    };
    if !title_artist.is_empty() {
        add_artist(&mut artists, &title_artist);
    }
    if !primary_artist.is_empty() {
        add_artist(&mut artists, &primary_artist);
    }
    if !raw_artist.is_empty() && (!is_likely_channel(&raw_artist) || artists.is_empty()) {
        add_artist(&mut artists, &raw_artist);
    }
    let mut titles = Vec::new();
    for t in [&primary_title, &pure_title, &cleaned, &raw_title] {
        let s = t.trim();
        if !s.is_empty() {
            add_unique(&mut titles, s);
        }
    }
    TitleArtist { primary_artist, primary_title, title_artist, pure_title, clean_title: cleaned, raw_artist, candidate_artists: artists, candidate_titles: titles }
}

pub fn artist_score(found: &str, candidates: &[String]) -> f64 {
    if candidates.is_empty() {
        return 0.45;
    }
    let norm_found = normalize(found);
    if norm_found.is_empty() {
        return 0.0;
    }
    let mut best: f64 = 0.0;
    for c in candidates {
        best = best.max(similarity(found, c));
        let norm = normalize(c);
        if !norm.is_empty() && (norm_found.contains(&norm) || norm.contains(&norm_found)) {
            best = best.max(0.75);
        }
    }
    best
}

pub fn title_score(found: &str, candidates: &[String]) -> f64 {
    if found.is_empty() {
        return 0.0;
    }
    candidates.iter().map(|c| similarity(found, c)).fold(0.0, f64::max)
}

async fn fetch_json(url: &str) -> Result<J> {
    let mut last = anyhow!("istek yapılamadı");
    for attempt in 0..=1 {
        let response = client().get(url).header("user-agent", "NeptuneMusic/1.0").header("accept", "application/json").timeout(std::time::Duration::from_secs(6)).send().await;
        match response {
            Ok(resp) => {
                let code = resp.status().as_u16();
                if (code == 503 || code == 429) && attempt == 0 {
                    tokio::time::sleep(std::time::Duration::from_millis(650)).await;
                    continue;
                }
                if !resp.status().is_success() {
                    last = anyhow!("HTTP {code}");
                } else {
                    match resp.json::<J>().await {
                        Ok(v) => return Ok(v),
                        Err(e) => last = e.into(),
                    }
                }
            }
            Err(e) => last = e.into(),
        }
        if attempt == 0 {
            tokio::time::sleep(std::time::Duration::from_millis(650)).await;
        }
    }
    Err(last)
}

fn lines_from_result(r: &J) -> Option<Vec<J>> {
    let mut lines = if let Some(s) = opt_text(r, "syncedLyrics") {
        parse_lrc(&s)
    } else {
        opt_text(r, "plainLyrics").and_then(|p| parse_plain_lyrics(&p, r.get("duration").and_then(J::as_f64)))?
    };
    if let Some(dur) = r.get("duration").and_then(J::as_f64).filter(|d| *d > 10.0) {
        if let Some(first) = lines.first_mut().and_then(J::as_object_mut) {
            first.insert("sourceDurationSec".into(), json!(dur));
        }
    }
    if lines.is_empty() { None } else { Some(lines) }
}

fn lrclib_duration_bonus(result: &J, target_duration: Option<f64>) -> f64 {
    let Some(target) = target_duration.filter(|d| *d > 15.0) else { return 0.0 };
    let Some(found) = result.get("duration").and_then(J::as_f64).filter(|d| *d > 15.0) else { return 0.0 };
    let diff = (found - target).abs();
    if diff <= 2.5 {
        0.12
    } else if diff <= 6.0 {
        0.05
    } else {
        -((diff.min(60.0) - 6.0) * 0.006)
    }
}

async fn try_lrclib(title: &str, artist: &str, target_duration: Option<f64>) -> Option<Vec<J>> {
    let p = extract_title_artist(title, artist);
    let mut direct: Vec<(String, String)> = Vec::new();
    for a in &p.candidate_artists {
        if !p.primary_title.is_empty() {
            direct.push((p.primary_title.clone(), a.clone()));
        }
        if !p.clean_title.is_empty() && p.clean_title != p.primary_title {
            direct.push((p.clean_title.clone(), a.clone()));
        }
    }
    if !p.primary_artist.is_empty() && !p.primary_title.is_empty() && !direct.iter().any(|(t, a)| *t == p.primary_title && *a == p.primary_artist) {
        direct.push((p.primary_title.clone(), p.primary_artist.clone()));
    }
    if !p.raw_artist.is_empty() && !p.clean_title.is_empty() && !direct.iter().any(|(t, a)| *t == p.clean_title && *a == p.raw_artist) {
        direct.push((p.clean_title.clone(), p.raw_artist.clone()));
    }
    let mut direct_fallback: Option<Vec<J>> = None;
    for (t, a) in direct {
        let url = format!("{LRCLIB_BASE}/get?track_name={}&artist_name={}", encode_component(&t), encode_component(&a));
        if let Ok(data) = fetch_json(&url).await {
            let found_artist = text(&data, "artistName");
            if !found_artist.is_empty() && !p.candidate_artists.is_empty() && artist_score(found_artist, &p.candidate_artists) < MIN_ARTIST_SCORE {
                continue;
            }
            if let Some(lines) = lines_from_result(&data) {
                let has_synced = opt_text(&data, "syncedLyrics").is_some();
                let dur_ok = match (target_duration, data.get("duration").and_then(J::as_f64)) {
                    (Some(t_dur), Some(f_dur)) if t_dur > 15.0 && f_dur > 15.0 => (f_dur - t_dur).abs() <= 4.5,
                    _ => true,
                };
                if has_synced && dur_ok {
                    return Some(lines);
                }
                if direct_fallback.is_none() {
                    direct_fallback = Some(lines);
                }
            }
        }
    }
    let mut queries: Vec<String> = Vec::new();
    let add = |list: &mut Vec<String>, q: String| {
        let t = q.trim().to_string();
        if !t.is_empty() && !list.contains(&t) {
            list.push(t);
        }
    };
    if !p.primary_artist.is_empty() && !p.primary_title.is_empty() {
        add(&mut queries, format!("{} {}", p.primary_artist, p.primary_title));
    }
    if !p.title_artist.is_empty() && !p.pure_title.is_empty() {
        add(&mut queries, format!("{} {}", p.title_artist, p.pure_title));
    }
    if !p.raw_artist.is_empty() && !is_likely_channel(&p.raw_artist) && !p.clean_title.is_empty() {
        add(&mut queries, format!("{} {}", p.raw_artist, p.clean_title));
    }
    if queries.is_empty() && !p.clean_title.is_empty() {
        add(&mut queries, p.clean_title.clone());
    }
    for q in queries {
        let url = format!("{LRCLIB_BASE}/search?q={}", encode_component(&q));
        let Ok(results) = fetch_json(&url).await else { continue };
        let Some(items) = results.as_array() else { continue };
        let (mut best, mut best_score, mut best_title) = (None, 0.0, 0.0);
        for r in items {
            if opt_text(r, "syncedLyrics").is_none() && opt_text(r, "plainLyrics").is_none() {
                continue;
            }
            let ts = title_score(text(r, "trackName"), &p.candidate_titles).max(title_score(text(r, "name"), &p.candidate_titles));
            let asc = artist_score(text(r, "artistName"), &p.candidate_artists);
            if !p.candidate_artists.is_empty() && asc < MIN_ARTIST_SCORE {
                continue;
            }
            let synced_bonus = if opt_text(r, "syncedLyrics").is_some() { 0.08 } else { 0.0 };
            let dur_bonus = lrclib_duration_bonus(r, target_duration);
            let score = ts * 0.62 + asc * 0.30 + synced_bonus + dur_bonus;
            if score > best_score {
                best_score = score;
                best_title = ts;
                best = Some(r);
            }
        }
        if let Some(r) = best {
            if best_score >= MIN_MATCH_SCORE && best_title >= MIN_TITLE_SCORE {
                if let Some(lines) = lines_from_result(r) {
                    return Some(lines);
                }
            }
        }
    }
    direct_fallback
}

async fn try_netease(title: &str, artist: &str) -> Option<Vec<J>> {
    let p = extract_title_artist(title, artist);
    let query = if p.primary_artist.is_empty() { p.clean_title.clone() } else { format!("{} {}", p.primary_artist, p.primary_title) };
    let url = format!("{NETEASE_SEARCH_URL}?csrf_token=&s={}&type=1&offset=0&total=true&limit=6", encode_component(&query));
    let data = fetch_json(&url).await.ok()?;
    let songs = data.pointer("/result/songs")?.as_array()?;
    let (mut best, mut best_score, mut best_title) = (None, 0.0, 0.0);
    for s in songs {
        let names: Vec<&str> = s.get("artists").and_then(J::as_array).into_iter().flatten().map(|a| text(a, "name")).collect();
        let ts = title_score(text(s, "name"), &p.candidate_titles);
        let asc = artist_score(&names.join(" "), &p.candidate_artists);
        if !p.candidate_artists.is_empty() && asc < MIN_ARTIST_SCORE {
            continue;
        }
        let score = ts * 0.65 + asc * 0.35;
        if score > best_score {
            best_score = score;
            best_title = ts;
            best = Some(s);
        }
    }
    let best = best?;
    if best_score < MIN_MATCH_SCORE || best_title < MIN_TITLE_SCORE {
        return None;
    }
    let id = best.get("id")?;
    let lyric = fetch_json(&format!("{NETEASE_LYRIC_URL}?os=pc&id={id}&lv=-1&kv=-1&tv=-1")).await.ok()?;
    Some(parse_lrc(lyric.pointer("/lrc/lyric")?.as_str().filter(|l| !l.is_empty())?))
}

#[derive(Default)]
struct LyricsCache {
    order: VecDeque<String>,
    items: HashMap<String, J>,
}

static CACHE: LazyLock<Mutex<LyricsCache>> = LazyLock::new(Default::default);
static OFFSETS: LazyLock<Mutex<crate::store::Store>> = LazyLock::new(|| Mutex::new(crate::store::Store::open("lyrics-offsets", json!({}))));

pub fn clear_cache() {
    *CACHE.lock() = LyricsCache::default();
}

pub async fn get_lyrics(title: &str, artist: &str) -> J {
    get_lyrics_with_duration(title, artist, None).await
}

pub async fn get_lyrics_with_duration(title: &str, artist: &str, target_duration: Option<f64>) -> J {
    let p = extract_title_artist(title, artist);
    let t = if p.primary_title.is_empty() { title.trim().to_string() } else { p.primary_title.clone() };
    let a = if p.primary_artist.is_empty() { artist.trim().to_string() } else { p.primary_artist.clone() };
    let dur_bucket = target_duration.filter(|d| *d > 15.0).map(|d| (d / 5.0).round() as i64).unwrap_or(0);
    let key = format!("{a}|{t}|{dur_bucket}").to_lowercase();
    {
        let mut cache = CACHE.lock();
        if let Some(found) = cache.items.get(&key).cloned() {
            cache.order.retain(|k| k != &key);
            cache.order.push_back(key);
            return found;
        }
    }
    let mut lines = try_lrclib(title, artist, target_duration).await;
    if lines.as_ref().map(Vec::is_empty).unwrap_or(true) {
        lines = try_netease(title, artist).await;
    }
    let Some(lines) = lines.filter(|l| !l.is_empty()) else { return J::Null };
    let result = J::Array(lines);
    let mut cache = CACHE.lock();
    if !cache.items.contains_key(&key) && cache.items.len() >= MAX_CACHE {
        if let Some(oldest) = cache.order.pop_front() {
            cache.items.remove(&oldest);
        }
    }
    cache.order.retain(|k| k != &key);
    cache.order.push_back(key.clone());
    cache.items.insert(key, result.clone());
    result
}

pub async fn search_by_lyrics(query: &str) -> Vec<J> {
    let trimmed = query.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if let Some(matches) = search_genius(trimmed).await {
        if !matches.is_empty() {
            return matches;
        }
    }
    let Ok(results) = fetch_json(&format!("{LRCLIB_BASE}/search?q={}", encode_component(trimmed))).await else { return Vec::new() };
    let mut seen = HashSet::new();
    let mut matches = Vec::new();
    for r in results.as_array().into_iter().flatten() {
        let (t, a) = (text(r, "trackName"), text(r, "artistName"));
        if t.is_empty() || a.is_empty() || !seen.insert(format!("{t}|{a}").to_lowercase()) {
            continue;
        }
        matches.push(json!({"title": t, "artist": a, "cover": null}));
        if matches.len() >= 10 {
            break;
        }
    }
    matches
}

async fn search_genius(query: &str) -> Option<Vec<J>> {
    let resp = client()
        .get(format!("{GENIUS_SEARCH_URL}?q={}", encode_component(query)))
        .header("user-agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .header("accept", "application/json, text/plain, */*")
        .header("referer", "https://genius.com/")
        .header("accept-language", "tr-TR,tr;q=0.9,en-US;q=0.8,en;q=0.7")
        .timeout(std::time::Duration::from_secs(6))
        .send()
        .await
        .ok()?;
    if !resp.status().is_success() {
        return None;
    }
    let data: J = resp.json().await.ok()?;
    let sections = data.pointer("/response/sections")?.as_array()?;
    let mut seen = HashSet::new();
    let mut matches = Vec::new();
    for kind in ["lyric", "top_hit", "song"] {
        let Some(section) = sections.iter().find(|s| text(s, "type") == kind) else { continue };
        for hit in section.get("hits").and_then(J::as_array).into_iter().flatten() {
            let Some(song) = hit.get("result") else { continue };
            let title = text(song, "title");
            let artist = song.pointer("/primary_artist/name").and_then(J::as_str).unwrap_or("");
            if text(hit, "type") != "song" || title.is_empty() || artist.is_empty() || !seen.insert(format!("{title}|{artist}").to_lowercase()) {
                continue;
            }
            matches.push(json!({"title": title, "artist": artist, "cover": opt_text(song, "song_art_image_url").or_else(|| opt_text(song, "header_image_url"))}));
            if matches.len() >= 10 {
                return Some(matches);
            }
        }
    }
    Some(matches)
}

pub fn set_offset(track_id: &str, offset: f64) -> i64 {
    if track_id.is_empty() {
        return 0;
    }
    let value = js_round(if offset.is_finite() { offset } else { 0.0 }) as i64;
    OFFSETS.lock().set(track_id, json!(value));
    value
}

pub fn get_offset(track_id: &str) -> i64 {
    OFFSETS.lock().get(track_id).and_then(J::as_i64).unwrap_or(0)
}

pub fn reset_offset(track_id: &str) {
    let mut store = OFFSETS.lock();
    store.remove_key(track_id);
    store.commit();
}

pub fn format_to_lrc(lines: &[J], metadata: &J) -> String {
    let mut out = Vec::new();
    for (key, tag) in [("title", "ti"), ("artist", "ar"), ("album", "al")] {
        if let Some(v) = opt_text(metadata, key) {
            out.push(format!("[{tag}:{v}]"));
        }
    }
    out.push("[by:Neptune Music]".to_string());
    for line in lines {
        let ms = line.get("startMs").and_then(J::as_f64).unwrap_or(0.0).max(0.0) as i64;
        out.push(format!("[{:02}:{:02}.{:02}]{}", ms / 60000, (ms % 60000) / 1000, (ms % 1000) / 10, text(line, "text")));
    }
    out.join("\n")
}

pub fn export_lrc_file(target: &str, lines: &[J], metadata: &J) -> Result<String> {
    let path = std::path::Path::new(target);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, format_to_lrc(lines, metadata))?;
    Ok(target.to_string())
}

/// `lyrics:exportFile` için zaman damgası.
pub fn format_lrc_timestamp(ms: f64) -> String {
    let total = js_round(ms / 10.0) as i64;
    format!("{:02}:{:02}.{:02}", total / 6000, (total % 6000) / 100, total % 100)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lrc_ayristirma_sirali_ve_temiz() {
        let lines = parse_lrc("[00:02.50] ikinci\n[00:01.50]birinci\n[01:00:123]uc\n[00:03.00]\nmetin\n");
        assert_eq!(lines, vec![json!({"startMs": 1500, "text": "birinci"}), json!({"startMs": 2500, "text": "ikinci"}), json!({"startMs": 60123, "text": "uc"})]);
    }

    #[test]
    fn duz_soz_esit_araliklanir() {
        let lines = parse_plain_lyrics("a\n\nb", Some(10.0)).unwrap();
        assert_eq!(lines[0]["startMs"], 0);
        assert_eq!(lines[1]["startMs"], 5000);
        assert!(parse_plain_lyrics("  \n ", None).is_none());
    }

    #[test]
    fn kanal_adi_yerine_bastaki_sanatci_kullanilir() {
        let p = extract_title_artist("Sansar Salvo - Hey", "DokuzSekiz Müzik");
        assert_eq!(p.primary_artist, "Sansar Salvo");
        assert_eq!(p.primary_title, "Hey");
        assert_eq!(p.candidate_artists[0], "Sansar Salvo");
        assert!(p.candidate_titles.contains(&"Hey".to_string()));
    }

    #[test]
    fn sanatci_alani_gercekse_korunur() {
        let p = extract_title_artist("Sezen Aksu - Yalan", "Sezen Aksu");
        assert_eq!(p.primary_artist, "Sezen Aksu");
        assert_eq!(p.primary_title, "Yalan");
    }

    #[test]
    fn coklu_sanatci_ayrilir() {
        let p = extract_title_artist("Şarkı", "Mlona & Xanthos");
        assert!(p.candidate_artists.contains(&"Mlona".to_string()));
        assert!(p.candidate_artists.contains(&"Xanthos".to_string()));
    }

    #[test]
    fn alakasiz_sanatci_dusuk_puan_alir() {
        let candidates = vec!["Sansar Salvo".to_string()];
        assert!(artist_score("The Lumineers", &candidates) < MIN_ARTIST_SCORE);
        assert!(artist_score("Sansar Salvo", &candidates) >= 0.75);
        assert_eq!(artist_score("x", &[]), 0.45);
    }

    #[test]
    fn lrc_bicimleme() {
        let out = format_to_lrc(&[json!({"startMs": 61230, "text": "a"})], &json!({"title": "T", "artist": "A"}));
        assert_eq!(out, "[ti:T]\n[ar:A]\n[by:Neptune Music]\n[01:01.23]a");
        assert_eq!(format_lrc_timestamp(61230.0), "01:01.23");
    }

    #[test]
    fn gecikme_kaydi() {
        assert_eq!(set_offset("x", 12.6), 13);
        assert_eq!(get_offset("x"), 13);
        reset_offset("x");
        assert_eq!(get_offset("x"), 0);
        assert_eq!(set_offset("", 5.0), 0);
    }

    #[test]
    fn sure_uyumu_puani() {
        let exact = json!({"duration": 202.0});
        let close = json!({"duration": 206.0});
        let far = json!({"duration": 230.0});
        assert!(lrclib_duration_bonus(&exact, Some(202.0)) > 0.1);
        assert!(lrclib_duration_bonus(&close, Some(202.0)) > 0.0);
        assert!(lrclib_duration_bonus(&far, Some(202.0)) < 0.0);
        assert_eq!(lrclib_duration_bonus(&exact, None), 0.0);
    }
}
