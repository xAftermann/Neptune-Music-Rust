//! Kütüphanede zaten olan bir şarkıyı tanımak için ortak eşleştirme kuralları.
use crate::util::{text, J};
use regex::Regex;
use std::collections::HashSet;
use std::sync::LazyLock;

macro_rules! re {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern).unwrap());
    };
}

re!(OFFICIAL_P, r"(?i)\(official\s*(video|audio|music video|lyric video)?\)");
re!(OFFICIAL_B, r"(?i)\[official\s*(video|audio|music video|lyric video)?\]");
re!(LYRICS_P, r"(?i)\(lyrics?\)");
re!(LYRICS_B, r"(?i)\[lyrics?\]");
re!(FEAT_P, r"(?i)\(feat\.?[^)]*\)");
re!(FEAT_B, r"(?i)\[feat\.?[^\]]*\]");
re!(FEAT_TAIL, r"(?i)(?-u:\b)feat\.?\s.*");
re!(FT_TAIL, r"(?i)(?-u:\b)ft\.?\s.*");
re!(NON_WORD, r"[^\p{L}\p{N}\s]");
re!(YOUTUBE_ID, r"(?:v=|youtu\.be/)([a-zA-Z0-9_-]{11})");

pub fn normalize_for_match(input: &str) -> String {
    let mut out = input.to_lowercase();
    for pattern in [&*OFFICIAL_P, &*OFFICIAL_B, &*LYRICS_P, &*LYRICS_B, &*FEAT_P, &*FEAT_B, &*FEAT_TAIL, &*FT_TAIL, &*NON_WORD] {
        out = pattern.replace_all(&out, " ").into_owned();
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn token_set(input: &str) -> HashSet<String> {
    normalize_for_match(input).split(' ').filter(|s| !s.is_empty()).map(str::to_string).collect()
}

fn contains_most(haystack: &HashSet<String>, needle: &HashSet<String>) -> bool {
    if needle.is_empty() {
        return false;
    }
    let matched = needle.iter().filter(|t| haystack.contains(*t)).count();
    matched as f64 / needle.len() as f64 >= 0.8
}

const RECORDING_TAGS: [&str; 10] = ["live", "canlı", "remix", "acoustic", "akustik", "instrumental", "enstrümantal", "karaoke", "cover", "slowed"];

fn tags(title: &str) -> Vec<String> {
    let mut found: Vec<String> = token_set(title).into_iter().filter(|w| RECORDING_TAGS.contains(&w.as_str())).collect();
    found.sort();
    found
}

pub fn is_same_track(library_track: &J, candidate_title: &str, candidate_artist: &str) -> bool {
    let lib_title = text(library_track, "title");
    if tags(lib_title) != tags(candidate_title) {
        return false;
    }
    let title_tokens = token_set(lib_title);
    let artist_tokens = token_set(text(library_track, "artist"));
    if title_tokens.is_empty() {
        return false;
    }
    let candidate = token_set(&format!("{candidate_artist} {candidate_title}"));
    contains_most(&candidate, &title_tokens) && (artist_tokens.is_empty() || contains_most(&candidate, &artist_tokens))
}

pub fn extract_youtube_id(url: &str) -> Option<String> {
    YOUTUBE_ID.captures(url).map(|c| c[1].to_string())
}

pub fn find_existing_track<'a>(tracks: &'a [J], title: &str, artist: &str, video_id: Option<&str>, source_url: Option<&str>) -> Option<&'a J> {
    let vid = video_id.map(str::to_string).or_else(|| extract_youtube_id(source_url.unwrap_or("")));
    if let Some(vid) = vid {
        if let Some(found) = tracks.iter().find(|t| extract_youtube_id(text(t, "sourceUrl")).as_deref() == Some(vid.as_str())) {
            return Some(found);
        }
    }
    tracks.iter().find(|t| is_same_track(t, title, artist))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normalize_gurultuyu_temizler() {
        assert_eq!(normalize_for_match("Song (Official Video) [Lyrics]"), "song");
        assert_eq!(normalize_for_match("Song feat. Someone Else"), "song");
        assert_eq!(normalize_for_match("Şarkı - Güzel!"), "şarkı güzel");
    }

    #[test]
    fn youtube_basligi_sanatci_ve_sarki_icerdiginde_eslesir() {
        let lib = json!({"title": "Yalan", "artist": "Sezen Aksu"});
        assert!(is_same_track(&lib, "Sezen Aksu - Yalan (Official Video)", "Ateş Müzik"));
        assert!(!is_same_track(&lib, "Başka Şarkı", "Sezen Aksu"));
    }

    #[test]
    fn canli_ve_remix_ayri_kayit_sayilir() {
        let lib = json!({"title": "Yalan", "artist": "Sezen Aksu"});
        assert!(!is_same_track(&lib, "Yalan Live", "Sezen Aksu"));
        assert!(!is_same_track(&lib, "Yalan Remix", "Sezen Aksu"));
    }

    #[test]
    fn video_kimligi_oncelikli_eslesir() {
        let tracks = vec![json!({"id":"1","title":"X","artist":"Y","sourceUrl":"https://youtu.be/abcdefghijk"})];
        let found = find_existing_track(&tracks, "farklı", "başlık", None, Some("https://www.youtube.com/watch?v=abcdefghijk"));
        assert_eq!(found.unwrap()["id"], "1");
    }
}
