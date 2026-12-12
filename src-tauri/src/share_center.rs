//! Paylaşım Merkezi: güvenli, gzip sıkıştırılmış ve özet doğrulamalı liste/şarkı kodları.
use crate::util::{js_round, num, opt_text, text, truthy, utf16_len, J};
use anyhow::{anyhow, bail, Result};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use flate2::read::GzDecoder;
use flate2::write::GzEncoder;
use flate2::Compression;
use regex::Regex;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::io::{Read, Write};
use std::sync::LazyLock;

pub const PREFIX: &str = "NEPTUNE-PL-v1";
pub const TRACK_PREFIX: &str = "NEPTUNE-TR-v1";
const MAX_RAW_CODE_LENGTH: usize = 65536;
const MAX_DECOMPRESSED_BYTES: usize = 256 * 1024;
const MAX_TRACKS: usize = 250;
const MAX_TITLE: usize = 100;
const MAX_DESC: usize = 300;
const MAX_TRACK_TEXT: usize = 150;
const MAX_DAY_MS: f64 = 86_400_000.0;

static DANGEROUS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"(?i)<\s*script",
        r"(?i)<\s*/\s*script",
        r"(?i)javascript\s*:",
        r"(?i)data\s*:\s*text/html",
        r"(?i)vbscript\s*:",
        r"(?i)on[A-Za-z0-9_]+\s*=",
        r#"(?i)\.(exe|bat|cmd|vbs|ps1|scr|dll|hta|msi|com|pif|reg|wsf|cpl|jar)($|\s|["'])"#,
        r"(?i)(?-u:\b)(powershell|cmd\.exe|rundll32|wscript|cscript|curl|wget|bash|sh|exec)(?-u:\b)",
        r"\.\.[/\\]",
        r"[A-Za-z]:[/\\]",
        r"(?i)[/\\](windows|system32|etc|root)[/\\]",
    ]
    .iter()
    .map(|p| Regex::new(p).unwrap())
    .collect()
});
static CONTROL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x00-\x1F\x7F]").unwrap());
static WHITESPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\s+").unwrap());
static PROTO: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?i)"(?:__proto__|constructor|prototype)"\s*:"#).unwrap());

fn slice16(value: &str, max: usize) -> String {
    if utf16_len(value) <= max {
        return value.to_string();
    }
    String::from_utf16_lossy(&value.encode_utf16().take(max).collect::<Vec<_>>())
}

pub fn sanitize_string(input: &str, max: usize) -> String {
    let clean = CONTROL.replace_all(input, " ");
    let clean = clean.trim().replace(['<', '>'], "");
    let clean = WHITESPACE.replace_all(&clean, " ");
    slice16(clean.trim(), max)
}

fn sanitize_value(value: Option<&J>, max: usize) -> String {
    value.and_then(J::as_str).map(|s| sanitize_string(s, max)).unwrap_or_default()
}

fn assert_safe(value: &str, field: &str) -> Result<()> {
    if DANGEROUS.iter().any(|p| p.is_match(value)) {
        bail!("Güvenlik ihlali: \"{field}\" içinde izin verilmeyen zararlı karakter veya kod dizisi tespit edildi.");
    }
    Ok(())
}

fn assert_safe_value(value: Option<&J>, field: &str) -> Result<()> {
    match value.and_then(J::as_str) {
        Some(s) => assert_safe(s, field),
        None => Ok(()),
    }
}

fn js_text(value: Option<&J>) -> String {
    match value {
        Some(v) if truthy(v) => crate::records::js_string(v),
        _ => String::new(),
    }
}

fn first_of(sources: &[Option<&J>]) -> String {
    sources.iter().find_map(|v| v.filter(|x| truthy(x)).map(crate::records::js_string)).unwrap_or_default()
}

fn js_number(value: Option<&J>) -> f64 {
    match value {
        Some(J::Number(n)) => n.as_f64().unwrap_or(f64::NAN),
        Some(J::String(s)) => s.trim().parse().unwrap_or(if s.trim().is_empty() { 0.0 } else { f64::NAN }),
        Some(J::Bool(b)) => f64::from(*b),
        Some(J::Null) => 0.0,
        _ => f64::NAN,
    }
}

fn track_duration_ms(t: &J) -> f64 {
    let mut ms = js_number(t.get("durationMs"));
    if !ms.is_finite() || ms <= 0.0 {
        let sec = js_number(t.get("duration"));
        ms = if sec.is_finite() && sec > 0.0 { js_round(sec * 1000.0) } else { 0.0 };
    }
    js_round(ms).clamp(0.0, MAX_DAY_MS)
}

fn pack(prefix: &str, payload: &J) -> Result<String> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(serde_json::to_string(payload)?.as_bytes())?;
    let compressed = encoder.finish()?;
    let checksum = &hex::encode(Sha256::digest(&compressed))[..16];
    Ok(format!("{prefix}.{checksum}.{}", URL_SAFE_NO_PAD.encode(&compressed)))
}

pub fn generate_share_code(playlist: &J, options: &J) -> Result<String> {
    if !playlist.is_object() {
        bail!("Geçersiz çalma listesi nesnesi.");
    }
    let raw_title = first_of(&[playlist.get("name"), playlist.get("title")]);
    let raw_title = if raw_title.is_empty() { "Paylaşılan Liste".to_string() } else { raw_title };
    assert_safe(&raw_title, "Liste Başlığı")?;
    let title = sanitize_string(&raw_title, MAX_TITLE);
    let title = if title.is_empty() { "Paylaşılan Liste".to_string() } else { title };
    let raw_desc = first_of(&[options.get("description"), playlist.get("description")]);
    assert_safe(&raw_desc, "Açıklama")?;
    let raw_author = first_of(&[options.get("author"), playlist.get("author")]);
    assert_safe(&raw_author, "Oluşturan / Sanatçı")?;
    let raw_genre = first_of(&[options.get("genre"), playlist.get("genre")]);
    assert_safe(&raw_genre, "Müzik Türü")?;
    let raw_tags = options.get("tags").filter(|t| truthy(t)).or_else(|| playlist.get("tags"));
    let mut tags: Vec<String> = Vec::new();
    match raw_tags {
        Some(J::Array(list)) => {
            for tag in list.iter().take(5) {
                if let Some(tag) = tag.as_str() {
                    assert_safe(tag, "Etiket")?;
                    let clean = sanitize_string(tag, 30);
                    if !clean.is_empty() {
                        tags.push(clean);
                    }
                }
            }
        }
        Some(J::String(s)) => {
            assert_safe(s, "Etiketler")?;
            tags = s.split(',').map(|t| sanitize_string(t.trim(), 30)).filter(|t| !t.is_empty()).take(5).collect();
        }
        _ => {}
    }
    let empty = Vec::new();
    let raw_tracks = playlist.get("tracks").and_then(J::as_array).unwrap_or(&empty);
    if raw_tracks.is_empty() {
        bail!("Boş bir çalma listesi paylaşılamaz.");
    }
    if raw_tracks.len() > MAX_TRACKS {
        bail!("Bir liste en fazla {MAX_TRACKS} şarkı içerebilir.");
    }
    let mut tracks = Vec::new();
    for (i, t) in raw_tracks.iter().enumerate() {
        if !t.is_object() {
            continue;
        }
        let n = i + 1;
        let tt = opt_text(t, "title").unwrap_or_else(|| "Bilinmeyen Şarkı".into());
        let ta = opt_text(t, "artist").unwrap_or_else(|| "Bilinmeyen Sanatçı".into());
        let album = text(t, "album").to_string();
        let (year, genre, source) = (js_text(t.get("year")), js_text(t.get("genre")), js_text(t.get("source")));
        for (value, label) in [(&tt, format!("Şarkı {n} Başlığı")), (&ta, format!("Şarkı {n} Sanatçısı")), (&album, format!("Şarkı {n} Albümü")), (&year, format!("Şarkı {n} Yılı")), (&genre, format!("Şarkı {n} Türü")), (&source, format!("Şarkı {n} Kaynağı"))] {
            assert_safe(value, &label)?;
        }
        let clean_title = sanitize_string(&tt, MAX_TRACK_TEXT);
        if clean_title.is_empty() {
            continue;
        }
        let clean_artist = sanitize_string(&ta, MAX_TRACK_TEXT);
        tracks.push(json!({
            "title": clean_title,
            "artist": if clean_artist.is_empty() { "Bilinmeyen Sanatçı".to_string() } else { clean_artist },
            "album": sanitize_string(&album, MAX_TRACK_TEXT),
            "durationMs": num(track_duration_ms(t)),
            "year": sanitize_string(&year, 10),
            "genre": sanitize_string(&genre, 40),
            "source": sanitize_string(&source, 20),
        }));
    }
    if tracks.is_empty() {
        bail!("Paylaşılacak geçerli şarkı bulunamadı.");
    }
    pack(PREFIX, &json!({
        "app": "neptune", "v": 1, "type": "playlist", "title": title, "author": sanitize_string(&raw_author, 60), "description": sanitize_string(&raw_desc, MAX_DESC),
        "genre": sanitize_string(&raw_genre, 50), "tags": tags, "created": crate::util::now_ms(), "tracks": tracks,
    }))
}

pub fn generate_track_share_code(track: &J, options: &J) -> Result<String> {
    if !track.is_object() {
        bail!("Geçersiz şarkı nesnesi.");
    }
    let raw_title = opt_text(track, "title").unwrap_or_else(|| "Bilinmeyen Şarkı".into());
    let raw_artist = opt_text(track, "artist").unwrap_or_else(|| "Bilinmeyen Sanatçı".into());
    assert_safe(&raw_title, "Şarkı Başlığı")?;
    assert_safe(&raw_artist, "Sanatçı")?;
    let or_default = |s: String, d: &str| if s.is_empty() { d.to_string() } else { s };
    pack(TRACK_PREFIX, &json!({
        "app": "neptune", "v": 1, "type": "track",
        "title": or_default(sanitize_string(&raw_title, MAX_TRACK_TEXT), "Bilinmeyen Şarkı"),
        "artist": or_default(sanitize_string(&raw_artist, MAX_TRACK_TEXT), "Bilinmeyen Sanatçı"),
        "album": sanitize_string(text(track, "album"), MAX_TRACK_TEXT),
        "genre": sanitize_string(&first_of(&[track.get("genre"), options.get("genre")]), 40),
        "year": sanitize_string(&js_text(track.get("year")), 10),
        "durationMs": num(track_duration_ms(track)),
        "source": sanitize_string(text(track, "source"), 20),
        "author": sanitize_string(text(options, "author"), 60),
        "description": sanitize_string(text(options, "description"), MAX_DESC),
        "created": crate::util::now_ms(),
    }))
}

fn safe_duration(value: Option<&J>) -> f64 {
    let d = js_number(value);
    if d.is_finite() && (0.0..=MAX_DAY_MS).contains(&d) {
        js_round(d)
    } else {
        0.0
    }
}

fn parse_year(value: &str) -> Option<i64> {
    let digits: String = value.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

pub fn validate_and_parse(code: &J) -> Result<J> {
    let Some(raw) = code.as_str() else { bail!("Paylaşım kodu metin olmalıdır.") };
    let trimmed = raw.trim();
    if utf16_len(trimmed) < 24 {
        bail!("Paylaşım kodu çok kısa veya eksik.");
    }
    if utf16_len(trimmed) > MAX_RAW_CODE_LENGTH {
        bail!("Paylaşım kodu izin verilen maksimum boyuttan büyük.");
    }
    let parts: Vec<&str> = trimmed.split('.').collect();
    if parts.len() != 3 || (parts[0] != PREFIX && parts[0] != TRACK_PREFIX) {
        bail!("Geçersiz paylaşım kodu biçimi. Kod \"NEPTUNE-PL-v1.\" veya \"NEPTUNE-TR-v1.\" ile başlamalıdır.");
    }
    let (header, expected, payload) = (parts[0], parts[1], parts[2]);
    if expected.len() != 16 || !expected.chars().all(|c| c.is_ascii_hexdigit()) {
        bail!("Bozuk güvenlik doğrulaması (sahte veya geçersiz imza).");
    }
    // Node Buffer'ı base64url çözerken dolgu karakterlerini de kabul eder.
    let compressed = URL_SAFE_NO_PAD.decode(payload.trim_end_matches('=')).map_err(|_| anyhow!("Kod verisi çözülemedi (geçersiz Base64 formatı)."))?;
    if compressed.is_empty() {
        bail!("Paylaşım kodu boş veri içeriyor.");
    }
    let actual = &hex::encode(Sha256::digest(&compressed))[..16];
    if !actual.eq_ignore_ascii_case(expected) {
        bail!("Güvenlik ihlali: Kod üzerinde oynanmış veya bozulmuş (imza doğrulaması başarısız).");
    }
    let mut decoded = Vec::new();
    GzDecoder::new(&compressed[..]).take(MAX_DECOMPRESSED_BYTES as u64 + 1).read_to_end(&mut decoded).map_err(|_| anyhow!("Sıkıştırılmış veri açılamadı veya boyut sınırını aştı."))?;
    if decoded.len() > MAX_DECOMPRESSED_BYTES {
        bail!("Sıkıştırılmış veri açılamadı veya boyut sınırını aştı.");
    }
    let json_text = String::from_utf8_lossy(&decoded);
    if PROTO.is_match(&json_text) {
        bail!("Güvenlik ihlali: İzin verilmeyen nesne yapısı.");
    }
    let data: J = serde_json::from_str(&json_text).map_err(|_| anyhow!("Ayrıştırılamayan JSON verisi."))?;
    if !data.is_object() {
        bail!("Geçersiz veri yapısı.");
    }
    let kind = text(&data, "type");
    if text(&data, "app") != "neptune" || data.get("v").and_then(J::as_i64) != Some(1) || (kind != "playlist" && kind != "track") {
        bail!("Uyumsuz veya bilinmeyen paylaşım türü.");
    }
    let created = data.get("created").filter(|c| c.as_f64().map(f64::is_finite).unwrap_or(false)).cloned().unwrap_or_else(|| json!(crate::util::now_ms()));
    if header == TRACK_PREFIX || kind == "track" {
        return parse_track(&data, created);
    }
    parse_playlist(&data, created)
}

fn parse_track(data: &J, created: J) -> Result<J> {
    for (key, label) in [("title", "Şarkı Başlığı"), ("artist", "Sanatçı"), ("album", "Albüm"), ("description", "Açıklama"), ("author", "Paylaşan"), ("genre", "Müzik Türü")] {
        assert_safe_value(data.get(key), label)?;
    }
    let or_default = |s: String, d: &str| if s.is_empty() { d.to_string() } else { s };
    let title = or_default(sanitize_value(data.get("title"), MAX_TRACK_TEXT), "Bilinmeyen Şarkı");
    let artist = or_default(sanitize_value(data.get("artist"), MAX_TRACK_TEXT), "Bilinmeyen Sanatçı");
    let album = sanitize_value(data.get("album"), MAX_TRACK_TEXT);
    let genre = sanitize_value(data.get("genre"), 40);
    let year = sanitize_value(data.get("year"), 10);
    let source = sanitize_value(data.get("source"), 20);
    let author = sanitize_value(data.get("author"), 60);
    let description = sanitize_value(data.get("description"), MAX_DESC);
    let duration = safe_duration(data.get("durationMs"));
    let track = json!({"title": title, "artist": artist, "album": album, "genre": genre, "year": year, "source": source, "durationMs": num(duration)});
    let total = (duration / 1000.0).floor() as i64;
    let decades: Vec<J> = parse_year(&year).map(|y| json!({"decade": format!("{}'lar", y / 10 * 10), "count": 1})).into_iter().collect();
    Ok(json!({
        "safe": true, "type": "track", "title": title, "artist": artist, "album": album, "genre": genre, "year": year, "source": source,
        "author": if author.is_empty() { "Anonim".to_string() } else { author }, "description": description, "created": created, "trackCount": 1, "count": 1,
        "totalDurationMs": num(duration), "tracks": [track.clone()], "track": track,
        "stats": {"artistCount": 1, "albumCount": if album.is_empty() { 0 } else { 1 }, "topArtists": [{"artist": artist, "count": 1}], "topDecades": decades, "durationFormatted": format!("{}:{:02}", total / 60, total % 60)},
    }))
}

fn parse_playlist(data: &J, created: J) -> Result<J> {
    for (key, label) in [("title", "Başlık"), ("description", "Açıklama"), ("author", "Oluşturan / Sanatçı"), ("genre", "Müzik Türü")] {
        assert_safe_value(data.get(key), label)?;
    }
    let title = sanitize_value(data.get("title"), MAX_TITLE);
    let title = if title.is_empty() { "Paylaşılan Liste".to_string() } else { title };
    let author = sanitize_value(data.get("author"), 60);
    let mut tags = Vec::new();
    for tag in data.get("tags").and_then(J::as_array).into_iter().flatten().take(5) {
        if let Some(tag) = tag.as_str() {
            assert_safe(tag, "Etiket")?;
            let clean = sanitize_string(tag, 30);
            if !clean.is_empty() {
                tags.push(clean);
            }
        }
    }
    let list = data.get("tracks").and_then(J::as_array).filter(|t| !t.is_empty()).ok_or_else(|| anyhow!("Paylaşım kodunda şarkı bulunamadı."))?;
    if list.len() > MAX_TRACKS {
        bail!("Maksimum {MAX_TRACKS} şarkı sınırı aşıldı.");
    }
    let mut verified = Vec::new();
    let mut total = 0.0;
    let mut artists: Vec<(String, i64)> = Vec::new();
    let mut albums: HashSet<String> = HashSet::new();
    let mut decades: Vec<(String, i64)> = Vec::new();
    let bump = |list: &mut Vec<(String, i64)>, key: String| match list.iter_mut().find(|(k, _)| *k == key) {
        Some(e) => e.1 += 1,
        None => list.push((key, 1)),
    };
    for (i, item) in list.iter().enumerate() {
        let Some(map) = item.as_object() else { continue };
        if map.keys().any(|k| ["__proto__", "constructor", "prototype"].contains(&k.as_str())) {
            bail!("Güvenlik ihlali: İzin verilmeyen anahtar.");
        }
        let n = i + 1;
        for (key, label) in [("title", format!("Şarkı {n}")), ("artist", format!("Şarkı {n} Sanatçı")), ("album", format!("Şarkı {n} Albüm")), ("year", format!("Şarkı {n} Yılı")), ("genre", format!("Şarkı {n} Türü")), ("source", format!("Şarkı {n} Kaynağı"))] {
            assert_safe_value(item.get(key), &label)?;
        }
        let track_title = sanitize_value(item.get("title"), MAX_TRACK_TEXT);
        if track_title.is_empty() {
            continue;
        }
        let artist = sanitize_value(item.get("artist"), MAX_TRACK_TEXT);
        let artist = if artist.is_empty() { "Bilinmeyen Sanatçı".to_string() } else { artist };
        let album = sanitize_value(item.get("album"), MAX_TRACK_TEXT);
        let year = sanitize_value(item.get("year"), 10);
        let duration = safe_duration(item.get("durationMs"));
        verified.push(json!({"title": track_title, "artist": artist, "album": album, "durationMs": num(duration), "year": year, "genre": sanitize_value(item.get("genre"), 40), "source": sanitize_value(item.get("source"), 20)}));
        total += duration;
        bump(&mut artists, artist);
        if !album.is_empty() {
            albums.insert(album);
        }
        if let Some(y) = parse_year(&year).filter(|y| (1950..=2035).contains(y)) {
            bump(&mut decades, format!("{}'lar", y / 10 * 10));
        }
    }
    if verified.is_empty() {
        bail!("Geçerli hiçbir şarkı verisi bulunamadı.");
    }
    let artist_count = artists.len();
    artists.sort_by(|a, b| b.1.cmp(&a.1));
    decades.sort_by(|a, b| b.1.cmp(&a.1));
    let minutes = js_round(total / 60000.0) as i64;
    let formatted = if minutes / 60 > 0 { format!("{} sa {} dk", minutes / 60, minutes % 60) } else { format!("{minutes} dk") };
    Ok(json!({
        "safe": true, "type": "playlist", "title": title, "author": if author.is_empty() { "Anonim".to_string() } else { author }, "description": sanitize_value(data.get("description"), MAX_DESC), "genre": sanitize_value(data.get("genre"), 50),
        "tags": tags, "created": created, "trackCount": verified.len(), "count": verified.len(), "totalDurationMs": num(total), "tracks": verified,
        "stats": {"artistCount": artist_count, "albumCount": albums.len(), "topArtists": artists.iter().take(3).map(|(a, c)| json!({"artist": a, "count": c})).collect::<Vec<_>>(), "topDecades": decades.iter().map(|(d, c)| json!({"decade": d, "count": c})).collect::<Vec<_>>(), "durationFormatted": formatted},
    }))
}

pub fn format_social_template(p: &J, code: &str) -> String {
    if !truthy(p) || code.is_empty() {
        return String::new();
    }
    let mut lines: Vec<String> = Vec::new();
    let opt = |label: &str, key: &str| {
        let value = text(p, key);
        if !value.is_empty() {
            Some(format!("{label}: {value}"))
        } else {
            None
        }
    };
    let author = text(p, "author");
    let author_line = |label: &str| if !author.is_empty() && author != "Anonim" { Some(format!("{label}: {author}")) } else { None };
    let duration = p.pointer("/stats/durationFormatted").and_then(J::as_str).unwrap_or("");
    if text(p, "type") == "track" {
        let artist = opt_text(p, "artist").unwrap_or_else(|| "Bilinmeyen Sanatçı".into());
        lines.push(format!("[Şarkı] **{}** — *{artist}*", text(p, "title")));
        lines.extend(opt("Albüm", "album"));
        lines.extend(opt("Tür", "genre"));
        if !duration.is_empty() {
            lines.push(format!("Süre: {duration}"));
        }
        lines.extend(author_line("Paylaşan"));
        lines.extend(opt("Not", "description"));
        lines.extend(["".to_string(), "**Neptune Paylaşım Kodu:**".to_string(), format!("```\n{code}\n```"), "_Neptune Music > Paylaşım Merkezi sekmesinden kodu yapıştırıp hemen dinleyebilirsiniz._".to_string()]);
        return lines.join("\n");
    }
    let top: Vec<&str> = p.pointer("/stats/topArtists").and_then(J::as_array).into_iter().flatten().map(|a| text(a, "artist")).collect();
    lines.push(format!("[Liste] **{}** — Neptune Çalma Listesi", text(p, "title")));
    lines.extend(author_line("Oluşturan"));
    lines.extend(opt("Tür", "genre"));
    lines.push(format!("Toplam: {} Şarkı • {duration}", p.get("trackCount").cloned().unwrap_or(J::Null)));
    if !top.is_empty() {
        lines.push(format!("Öne Çıkan Sanatçılar: {}", top.join(", ")));
    }
    lines.extend(opt("Açıklama", "description"));
    lines.extend(["".to_string(), "**Neptune Paylaşım Kodu:**".to_string(), format!("```\n{code}\n```"), "_Neptune Music uygulamasını açıp Paylaşım Merkezi sekmesinden bu listeyi tek tıkla kütüphanenize aktarabilirsiniz._".to_string()]);
    lines.join("\n")
}

pub fn export_share_file(code: &str) -> Result<String> {
    let parsed = validate_and_parse(&json!(code))?;
    Ok(serde_json::to_string_pretty(&json!({
        "neptune_share_file": true, "version": 1, "code": code, "type": parsed.get("type"), "title": parsed.get("title"), "author": parsed.get("author"), "trackCount": parsed.get("trackCount"), "totalDurationMs": parsed.get("totalDurationMs"), "exportedAt": crate::util::now_ms(),
    }))?)
}

pub fn parse_share_file_content(content: &str) -> Result<String> {
    let trimmed = content.trim().trim_start_matches('\u{feff}');
    if trimmed.starts_with(PREFIX) || trimmed.starts_with(TRACK_PREFIX) {
        return Ok(trimmed.to_string());
    }
    if let Ok(parsed) = serde_json::from_str::<J>(trimmed) {
        if let Some(code) = parsed.get("code").and_then(J::as_str).map(str::trim) {
            if code.starts_with(PREFIX) || code.starts_with(TRACK_PREFIX) {
                return Ok(code.to_string());
            }
        }
    }
    bail!("Geçerli bir Neptune paylaşım dosyası (.neptuneplay) veya kodu bulunamadı.")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> J {
        json!({"name": "Yol Listesi", "tracks": [{"title": "Yalan", "artist": "Sezen Aksu", "album": "Albüm", "year": 1995, "duration": 200}, {"title": "Şımarık", "artist": "Tarkan", "durationMs": 180000, "genre": "pop"}]})
    }

    #[test]
    fn liste_kodu_gidis_donus() {
        let code = generate_share_code(&sample(), &json!({"description": "not", "tags": ["a", "b"], "author": "Ben"})).unwrap();
        assert!(code.starts_with("NEPTUNE-PL-v1."));
        let p = validate_and_parse(&json!(code)).unwrap();
        assert_eq!(p["title"], "Yol Listesi");
        assert_eq!(p["trackCount"], 2);
        assert_eq!(p["totalDurationMs"], 380000);
        assert_eq!(p["author"], "Ben");
        assert_eq!(p["tags"], json!(["a", "b"]));
        assert_eq!(p["stats"]["durationFormatted"], "6 dk");
        assert_eq!(p["stats"]["topDecades"][0]["decade"], "1990'lar");
        assert_eq!(p["tracks"][0]["year"], "1995");
    }

    #[test]
    fn sarki_kodu_gidis_donus() {
        let code = generate_track_share_code(&json!({"title": "Yalan", "artist": "Sezen Aksu", "duration": 125}), &json!({})).unwrap();
        let p = validate_and_parse(&json!(code)).unwrap();
        assert_eq!(p["type"], "track");
        assert_eq!(p["author"], "Anonim");
        assert_eq!(p["stats"]["durationFormatted"], "2:05");
    }

    #[test]
    fn oynanmis_kod_reddedilir() {
        let code = generate_share_code(&sample(), &json!({})).unwrap();
        let parts: Vec<&str> = code.split('.').collect();
        let tampered = format!("{}.{}.{}AAAA", parts[0], parts[1], parts[2]);
        assert!(validate_and_parse(&json!(tampered)).unwrap_err().to_string().contains("imza doğrulaması"));
        assert!(validate_and_parse(&json!("kisa")).is_err());
        assert!(validate_and_parse(&json!(5)).is_err());
        assert!(validate_and_parse(&json!("NEPTUNE-XX-v1.0000000000000000.aaaaaaaaaaaaaaaa")).is_err());
    }

    #[test]
    fn zararli_icerik_reddedilir() {
        for title in ["<script>x</script>", "javascript:alert(1)", "kur.exe", "C:\\Windows\\x", "../../etc", "powershell -c", "img onerror=x"] {
            let playlist = json!({"name": "Liste", "tracks": [{"title": title, "artist": "A"}]});
            assert!(generate_share_code(&playlist, &json!({})).unwrap_err().to_string().contains("Güvenlik ihlali"), "{title}");
        }
    }

    #[test]
    fn prototip_kirliligi_reddedilir() {
        let payload = json!({"app": "neptune", "v": 1, "type": "playlist", "__proto__": {"x": 1}, "title": "T", "tracks": [{"title": "A"}]});
        let code = pack(PREFIX, &payload).unwrap();
        assert!(validate_and_parse(&json!(code)).unwrap_err().to_string().contains("nesne yapısı"));
    }

    #[test]
    fn sikistirma_bombasi_reddedilir() {
        let payload = json!({"app": "neptune", "v": 1, "type": "playlist", "title": "x".repeat(MAX_DECOMPRESSED_BYTES + 10), "tracks": [{"title": "A"}]});
        let code = pack(PREFIX, &payload).unwrap();
        assert!(validate_and_parse(&json!(code)).unwrap_err().to_string().contains("boyut sınırını"));
    }

    #[test]
    fn eski_surum_kodu_okunur() {
        // Node ile üretilmiş base64url biçimi gibi: yalnızca dolgusuz alfabe kullanılır.
        let code = generate_share_code(&sample(), &json!({})).unwrap();
        assert!(!code.split('.').nth(2).unwrap().contains(['+', '/', '=']));
    }

    #[test]
    fn dosya_icerigi_ayristirma() {
        let code = generate_share_code(&sample(), &json!({})).unwrap();
        assert_eq!(parse_share_file_content(&format!("  {code}\n")).unwrap(), code);
        let file = export_share_file(&code).unwrap();
        assert_eq!(parse_share_file_content(&file).unwrap(), code);
        assert!(parse_share_file_content("{\"code\": \"kotu\"}").is_err());
    }

    #[test]
    fn sosyal_sablon() {
        let code = generate_share_code(&sample(), &json!({"author": "Ben"})).unwrap();
        let p = validate_and_parse(&json!(code)).unwrap();
        let out = format_social_template(&p, &code);
        assert!(out.starts_with("[Liste] **Yol Listesi** — Neptune Çalma Listesi\nOluşturan: Ben\nToplam: 2 Şarkı • 6 dk"));
        assert!(out.contains(&code));
    }

    #[test]
    fn metin_temizleme() {
        assert_eq!(sanitize_string("  a\x00b  <c>  d ", 100), "a b c d");
        assert_eq!(sanitize_string("abcdef", 3), "abc");
    }
}
