//! Söz tanıma ve çeviri modellerinin ürettiği tekrar ve halüsinasyonları temizler.
use crate::util::{merged, text, J};
use regex::Regex;
use serde_json::json;
use std::collections::HashSet;
use std::sync::LazyLock;

static NON_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}]").unwrap());
static TOKEN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\S+").unwrap());
static NON_LATIN: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[\x{0900}-\x{097F}\x{0980}-\x{09FF}\x{0B80}-\x{0BFF}\x{1100}-\x{11FF}\x{3130}-\x{318F}\x{AC00}-\x{D7AF}\x{4E00}-\x{9FFF}]").unwrap());
static SENTENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^.!?]+[.!?]+|\S+[^.!?]*$").unwrap());
static NOT_TEXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^\p{L}\p{N}\s]").unwrap());
static ENGLISH_WORD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)[a-z]{2,}(?-u:\b)").unwrap());

const COMMON_ENGLISH: [&str; 60] = [
    "the", "be", "to", "of", "and", "a", "in", "that", "have", "i", "it", "for", "not", "on", "with", "he", "as", "you", "do", "at", "this", "but", "his", "by", "from", "they", "we", "say", "her", "she", "or", "an", "will", "my", "one", "all", "would",
    "there", "their", "what", "so", "up", "out", "if", "about", "who", "get", "which", "go", "me", "is", "are", "was", "were", "like", "world", "heavy", "novel", "movie", "just",
];

/// Tek satırda dört veya daha fazla tekrar eden ifadeleri ikiye indirir;
/// iki veya üç kez tekrar eden normal nakaratlar olduğu gibi kalır.
pub fn sanitize_transcribed_line(value: &str) -> String {
    let mut text = value.trim().to_string();
    for _ in 0..8 {
        let tokens: Vec<(String, usize, usize)> = TOKEN.find_iter(&text).map(|m| (NON_WORD.replace_all(&m.as_str().to_lowercase(), "").into_owned(), m.start(), m.end())).collect();
        let mut best: Option<(usize, usize)> = None;
        'outer: for start in 0..tokens.len() {
            for size in 1..=10usize.min((tokens.len() - start) / 4) {
                let phrase = &tokens[start..start + size];
                if phrase.iter().all(|t| t.0.is_empty()) {
                    continue;
                }
                let mut repeats = 1;
                while start + (repeats + 1) * size <= tokens.len() && phrase.iter().enumerate().all(|(i, p)| p.0 == tokens[start + repeats * size + i].0) {
                    repeats += 1;
                }
                if repeats < 4 {
                    continue;
                }
                best = Some((tokens[start + 2 * size].1, tokens[start + repeats * size - 1].2));
                break 'outer;
            }
        }
        let Some((from, to)) = best else { break };
        text = format!("{} {}", text[..from].trim_end(), text[to..].trim_start()).trim().to_string();
    }
    text
}

pub fn sanitize_transcribed_lines(lines: &[J]) -> Vec<J> {
    lines.iter().map(|l| merged(l, &json!({"text": sanitize_transcribed_line(text(l, "text"))}))).filter(|l| !text(l, "text").is_empty()).collect()
}

pub fn split_text_for_translation(value: &str, max_chars: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    for word in value.split_whitespace() {
        if !current.is_empty() && current.encode_utf16().count() + word.encode_utf16().count() + 1 > max_chars {
            chunks.push(std::mem::take(&mut current));
        }
        if current.is_empty() {
            current = word.to_string();
        } else {
            current.push(' ');
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}

fn likely_english(sentence: &str) -> bool {
    let lower = sentence.to_lowercase();
    let words: Vec<&str> = ENGLISH_WORD.find_iter(&lower).map(|m| m.as_str()).collect();
    if words.len() < 2 {
        return false;
    }
    let hits = words.iter().filter(|w| COMMON_ENGLISH.contains(w)).count();
    hits as f64 / words.len() as f64 >= 0.55
}

pub fn sanitize_translation_line(translated: &str, source: &str, target: &str) -> String {
    let text = translated.trim();
    if text.is_empty() {
        return String::new();
    }
    if ["en", "tr", "de", "fr", "es", "it", "hu", "pt", "nl"].contains(&target) && NON_LATIN.is_match(text) {
        return String::new();
    }
    let raw: Vec<String> = {
        let found: Vec<String> = SENTENCE.find_iter(text).map(|m| m.as_str().trim().to_string()).filter(|s| !s.is_empty()).collect();
        if found.is_empty() {
            vec![text.to_string()]
        } else {
            found
        }
    };
    if raw.len() <= 1 {
        return sanitize_transcribed_line(text);
    }
    let source_words = source.split_whitespace().count();
    let mut cleaned: Vec<String> = Vec::new();
    let mut seen: Vec<(HashSet<String>, HashSet<String>)> = Vec::new();
    for s in raw {
        let clean = NOT_TEXT.replace_all(&s.to_lowercase(), "").trim().to_string();
        let words: Vec<&str> = clean.split_whitespace().collect();
        if words.is_empty() {
            continue;
        }
        if !target.is_empty() && target != "en" && !cleaned.is_empty() && likely_english(&s) {
            break;
        }
        let ngrams: HashSet<String> = words.windows(2).map(|w| format!("{} {}", w[0], w[1])).collect();
        let overlap: usize = seen.iter().map(|(prev, _)| ngrams.iter().filter(|n| prev.contains(*n)).count()).sum();
        let ratio = if ngrams.is_empty() { 0.0 } else { overlap as f64 / ngrams.len() as f64 };
        if ratio > 0.55 && cleaned.len() >= 2 {
            break;
        }
        let word_set: HashSet<String> = words.iter().map(|w| w.to_string()).collect();
        let word_overlap: usize = seen.iter().map(|(_, prev)| word_set.iter().filter(|w| prev.contains(*w)).count()).sum();
        if !word_set.is_empty() && word_overlap as f64 / word_set.len() as f64 > 0.75 && cleaned.len() >= 2 {
            break;
        }
        let total: usize = cleaned.iter().map(|c| c.split_whitespace().count()).sum();
        if source_words > 0 && source_words <= 12 && total as f64 >= source_words as f64 * 3.5 && cleaned.len() >= 2 {
            break;
        }
        cleaned.push(s);
        seen.push((ngrams, word_set));
    }
    sanitize_transcribed_line(&cleaned.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dort_tekrar_ikiye_iner_uc_tekrar_kalir() {
        assert_eq!(sanitize_transcribed_line("la la la la la la"), "la la");
        assert_eq!(sanitize_transcribed_line("oh baby oh baby oh baby"), "oh baby oh baby oh baby");
        assert_eq!(sanitize_transcribed_line("hey you hey you hey you hey you çık"), "hey you hey you çık");
    }

    #[test]
    fn bos_satirlar_atilir() {
        let lines = sanitize_transcribed_lines(&[json!({"startMs": 1, "text": "  "}), json!({"startMs": 2, "text": " a "})]);
        assert_eq!(lines, vec![json!({"startMs": 2, "text": "a"})]);
    }

    #[test]
    fn ceviri_parcalara_bolunur() {
        assert_eq!(split_text_for_translation("aaa bbb ccc", 7), ["aaa bbb", "ccc"]);
        assert!(split_text_for_translation("   ", 7).is_empty());
    }

    #[test]
    fn latin_hedefte_yabanci_alfabe_reddedilir() {
        assert_eq!(sanitize_translation_line("안녕하세요", "merhaba", "tr"), "");
        assert_eq!(sanitize_translation_line("안녕하세요", "merhaba", "ko"), "안녕하세요");
    }

    #[test]
    fn hedef_dil_turkceyken_ingilizce_kuyruk_kesilir() {
        assert_eq!(sanitize_translation_line("Merhaba dünya. This is what you would like to get.", "hello", "tr"), "Merhaba dünya.");
    }
}
