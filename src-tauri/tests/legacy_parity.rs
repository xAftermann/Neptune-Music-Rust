//! Eski JavaScript test paketindeki davranış beklentileri. Rust modülleri aynı sonucu vermelidir.
use neptune_lib::lyrics_quality::{sanitize_transcribed_line, sanitize_transcribed_lines, sanitize_translation_line, split_text_for_translation};
use neptune_lib::maintenance::{clean_track_title, parse_playlist_source};
use neptune_lib::misc::updater::{compare_versions, parse_semver};
use neptune_lib::records::normalize_lyric_lines;
use neptune_lib::track_match::find_existing_track;
use serde_json::json;
use std::cmp::Ordering;

#[test]
fn baslik_temizleyici() {
    for (raw, clean) in [
        ("Dua Lipa - Levitating [Official Music Video]", "Dua Lipa - Levitating"),
        ("The Weeknd - Blinding Lights (Official Audio)", "The Weeknd - Blinding Lights"),
        ("Imagine Dragons - Believer (Lyrics)", "Imagine Dragons - Believer"),
        ("Queen - Bohemian Rhapsody [4K Remastered]", "Queen - Bohemian Rhapsody"),
        ("Tarkan - Yolla [Klip] (Official Video)", "Tarkan - Yolla"),
        ("\"In the End\" [Lyric Video]", "In the End"),
        ("Normal Song Title", "Normal Song Title"),
    ] {
        assert_eq!(clean_track_title(raw), clean, "{raw}");
    }
}

#[test]
fn canli_ve_studyo_kayitlari_birlesmez() {
    let tracks = vec![json!({"id": "studio", "title": "Şarkı", "artist": "Sanatçı"})];
    assert!(find_existing_track(&tracks, "Şarkı (Live)", "Sanatçı", None, None).is_none());
    assert_eq!(find_existing_track(&tracks, "Şarkı", "Sanatçı", None, None).unwrap()["id"], "studio");
}

#[test]
fn kelime_zamanlari_siralanir() {
    let lines = normalize_lyric_lines(&json!([{"startMs": 1000, "text": "Merhaba dünya", "words": [
        {"startMs": 1500, "endMs": 1800, "text": "dünya"},
        {"startMs": 1000, "endMs": 1400, "text": "Merhaba"}
    ]}]));
    assert_eq!(lines[0]["words"][0]["text"], "Merhaba");
    assert_eq!(lines[0]["words"][1]["text"], "dünya");
}

#[test]
fn calma_listesi_kaynagi() {
    let parsed = parse_playlist_source(&json!("https://www.youtube.com/playlist?list=PL1234567890")).unwrap();
    assert_eq!(parsed, json!({"type": "youtube", "url": "PL1234567890"}));
    let error = parse_playlist_source(&json!("https://open.spotify.com.evil.test/playlist/abc")).unwrap_err();
    assert!(error.to_string().contains("Bağlantı"), "{error}");
}

#[test]
fn asiri_tekrar_iki_ile_sinirlanir() {
    let repeated = vec!["I know."; 12].join(" ");
    assert_eq!(sanitize_transcribed_line(&repeated), "I know. I know.");
    assert_eq!(sanitize_transcribed_line("I know. I know."), "I know. I know.");
    assert_eq!(sanitize_transcribed_line("This is a distinct lyric line."), "This is a distinct lyric line.");
    let lines = sanitize_transcribed_lines(&[json!({"startMs": 1000, "text": repeated})]);
    assert_eq!(lines, vec![json!({"startMs": 1000, "text": "I know. I know."})]);
}

#[test]
fn uzun_satir_sozcukleri_koruyarak_bolunur() {
    let text = vec!["different words are spoken"; 35].join(" ");
    let chunks = split_text_for_translation(&text, 80);
    assert!(chunks.len() > 1);
    assert!(chunks.iter().all(|c| c.chars().count() <= 80));
    assert_eq!(chunks.join(" "), text);
}

#[test]
fn ceviri_ciktisi_temizlenir() {
    let repeated = vec!["Kısa çeviri."; 9].join(" ");
    assert_eq!(sanitize_translation_line(&repeated, "A short original line.", "tr"), "Kısa çeviri. Kısa çeviri.");
    let hallucinated = "A filmben a világ egy olyan nehéz regény. The world is a world like a movie. Like a movie. The world like a heavy novel. Like a heavy novel. Like a heavy novel. Like the movie. Like the movie. Like the world like the movie. The world like a heavy novel. Like the movie. Like the movie. The world like the movie. The world like the world like a heavy novel. Like the movie. The world like the world like a heavy novel.";
    assert_eq!(sanitize_translation_line(hallucinated, "Filmdeki gibi dünya benzer ağır romana", "hu"), "A filmben a világ egy olyan nehéz regény.");
}

#[test]
fn surum_karsilastirma() {
    assert_eq!(parse_semver("v27.0.1"), [27, 0, 1]);
    assert_eq!(compare_versions("27.0.0", "26.2.0"), Ordering::Greater);
    assert_eq!(compare_versions("26.2.0", "27.0.0"), Ordering::Less);
    assert_eq!(compare_versions("27.0", "27.0.0"), Ordering::Equal);
}
