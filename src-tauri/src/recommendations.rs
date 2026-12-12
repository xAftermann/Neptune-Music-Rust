//! YouTube araması tabanlı keşif, öneri ve şarkı radyosu.
use crate::track_match::is_same_track;
use crate::util::{opt_text, text, J};
use anyhow::Result;
use futures_util::{stream, StreamExt};
use parking_lot::Mutex;
use rand::seq::SliceRandom;
use serde_json::json;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, LazyLock};

const MAX_DURATION_SEC: f64 = 600.0;
const FALLBACK_QUERY: &str = "en çok dinlenen popüler şarkılar";
const CACHE_TTL_MS: i64 = 10 * 60 * 1000;
const CACHE_LIMIT: usize = 60;

#[derive(Default)]
struct SearchCache {
    order: VecDeque<String>,
    items: HashMap<String, (i64, Vec<J>)>,
}

static CACHE: LazyLock<Mutex<SearchCache>> = LazyLock::new(Default::default);
static IN_FLIGHT: LazyLock<tokio::sync::Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = LazyLock::new(Default::default);

/// YouTube arama sonuçlarının bir kısmı (yeni sayfa düzeni) kanal adını hiç içermez.
/// Bu durumda "Sanatçı - Şarkı" biçimindeki başlığın sol tarafı sanatçı kabul edilir.
fn artist_from_title(title: &str) -> String {
    let cut = [" - ", " – ", " — "].iter().filter_map(|sep| title.find(sep)).min();
    match cut {
        Some(i) => {
            let artist = title[..i].trim();
            if artist.chars().count() <= 60 { artist.to_string() } else { String::new() }
        }
        None => String::new(),
    }
}

pub fn map_entries(entries: &[J]) -> Vec<J> {
    entries
        .iter()
        .filter(|e| !text(e, "id").is_empty() && e.get("duration").and_then(J::as_f64).filter(|d| *d != 0.0).map(|d| d <= MAX_DURATION_SEC).unwrap_or(true))
        .map(|e| {
            let id = text(e, "id");
            let thumb = opt_text(e, "thumbnail").or_else(|| e.get("thumbnails").and_then(J::as_array).and_then(|t| t.last()).and_then(|t| opt_text(t, "url")));
            json!({
                "videoId": id,
                "url": format!("https://www.youtube.com/watch?v={id}"),
                "title": e.get("title"),
                "artist": opt_text(e, "uploader").or_else(|| opt_text(e, "channel")).map(|a| crate::util::clean_channel_artist(&a)).unwrap_or_else(|| artist_from_title(text(e, "title"))),
                "cover": thumb,
                "duration": e.get("duration"),
            })
        })
        .collect()
}

/// Önce yerleşik arama (hızlı, ayarlarını YouTube'dan kendisi tazeler); sonuç gelmezse yt-dlp.
/// yt-dlp de başarısız olursa yt-dlp'nin yeni sürümü sıradaki günlük denetimi beklemeden aranır.
async fn search_uncached(query: &str, count: u32) -> Vec<J> {
    match crate::yt_search::search_videos(query, count as usize).await {
        // Sonuç geldiyse ama hepsi süre sınırını aşıyorsa yt-dlp de aynısını bulur; ona geçilmez.
        Ok(entries) if !entries.is_empty() => return map_entries(&entries),
        Ok(_) => log::info!("[youtube] yerleşik arama sonuç vermedi; yt-dlp deneniyor"),
        Err(e) => log::info!("[youtube] yerleşik arama başarısız ({e}); yt-dlp deneniyor"),
    }
    let flags = crate::ytdlp::s(&["--dump-single-json", "--flat-playlist", "--no-playlist", "--no-warnings", "--ignore-errors", "--skip-download", "--socket-timeout", "12", "--retries", "1", "--extractor-retries", "1"]);
    match crate::ytdlp::run_json(&format!("ytsearch{count}:{query}"), &flags, 30, true).await {
        Ok(info) => map_entries(info.get("entries").and_then(J::as_array).map(Vec::as_slice).unwrap_or(&[])),
        Err(e) => {
            log::warn!("[youtube] yt-dlp araması da başarısız: {e}");
            crate::ytdlp_update::check_after_failure();
            Vec::new()
        }
    }
}

pub async fn search_tracks(query: &str, count: u32) -> Vec<J> {
    let normalized = crate::records::lower_tr(query.trim());
    let key = format!("{normalized}\0{}", count.clamp(1, 100));
    let gate = IN_FLIGHT.lock().await.entry(key.clone()).or_default().clone();
    let _guard = gate.lock().await;
    {
        let mut cache = CACHE.lock();
        let hit = cache.items.get(&key).cloned();
        if let Some((expires, results)) = hit {
            cache.order.retain(|k| k != &key);
            if expires > crate::util::now_ms() {
                cache.order.push_back(key.clone());
                return results;
            }
            cache.items.remove(&key);
        }
    }
    let results = search_uncached(query, count).await;
    if !results.is_empty() {
        let mut cache = CACHE.lock();
        cache.items.insert(key.clone(), (crate::util::now_ms() + CACHE_TTL_MS, results.clone()));
        cache.order.push_back(key.clone());
        while cache.order.len() > CACHE_LIMIT {
            if let Some(old) = cache.order.pop_front() {
                cache.items.remove(&old);
            }
        }
    }
    IN_FLIGHT.lock().await.remove(&key);
    results
}

pub fn filter_out_existing(results: Vec<J>, library: &[J]) -> Vec<J> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for track in results {
        let id = text(&track, "videoId").to_string();
        if seen.contains(&id) || library.iter().any(|t| is_same_track(t, text(&track, "title"), text(&track, "artist"))) {
            continue;
        }
        seen.insert(id);
        out.push(track);
    }
    out
}

fn strip_marks(value: &str) -> String {
    // normalize('NFD') + birleşen işaretleri silme: Türkçe harfler için taban harfe iner.
    value
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            'ş' => 's',
            'ğ' => 'g',
            'ñ' => 'n',
            'ý' | 'ÿ' => 'y',
            other => other,
        })
        .collect()
}

pub fn normalize_search_text(value: &str) -> String {
    let lowered = crate::records::lower_tr(value);
    let mapped: String = strip_marks(&lowered).replace('ı', "i").chars().map(|c| if c.is_ascii_alphanumeric() || c == ' ' { c } else { ' ' }).collect();
    mapped.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn fuzzy_match_fast(q: &str, v: &str) -> bool {
    if q.is_empty() || v.is_empty() {
        return false;
    }
    if v.contains(q) {
        return true;
    }
    let head = |s: &str, n: usize| s.chars().take(n).collect::<String>();
    q.split(' ').all(|word| {
        let len = word.chars().count();
        v.split(' ').any(|part| part.starts_with(word) || (len > 3 && head(part, (len - 1).max(2)) == head(word, (len - 1).max(2))))
    })
}

pub async fn search_all(query: &str, library: &[J], count: usize) -> J {
    let q = query.trim();
    if q.is_empty() {
        return json!({"local": [], "online": [], "lyrics": []});
    }
    let norm = normalize_search_text(q);
    let local: Vec<J> = library.iter().filter(|t| fuzzy_match_fast(&norm, &normalize_search_text(&format!("{} {}", text(t, "title"), text(t, "artist"))))).take(8).cloned().collect();
    let (online, lyrics) = tokio::join!(search_tracks(q, (count + 6) as u32), crate::lyrics::search_by_lyrics(q));
    let mut online = filter_out_existing(online, library);
    online.truncate(count);
    let lyrics: Vec<J> = lyrics.into_iter().take(6).collect();
    json!({"local": local, "online": online, "lyrics": lyrics})
}

pub async fn discover_sounds(query: &str, library: &[J], count: usize) -> Vec<J> {
    let mut out = filter_out_existing(search_tracks(query, (count + 8) as u32).await, library);
    out.truncate(count);
    out
}

async fn search_many(queries: Vec<String>, limit: usize, per_query: u32) -> Vec<J> {
    let batches: Vec<(usize, Vec<J>)> = stream::iter(queries.into_iter().enumerate()).map(|(i, q)| async move { (i, search_tracks(&q, per_query).await) }).buffer_unordered(limit).collect().await;
    let mut batches = batches;
    batches.sort_by_key(|b| b.0);
    batches.into_iter().flat_map(|b| b.1).collect()
}

pub async fn get_recommendations(library: &[J], count: usize, exclude: &[String]) -> Result<Vec<J>> {
    let mut counts: Vec<(String, u32)> = Vec::new();
    for t in library {
        let artist = text(t, "artist");
        if artist.is_empty() {
            continue;
        }
        match counts.iter_mut().find(|(a, _)| a == artist) {
            Some(e) => e.1 += 1,
            None => counts.push((artist.to_string(), 1)),
        }
    }
    counts.sort_by(|a, b| b.1.cmp(&a.1));
    let top: Vec<String> = counts.into_iter().take(5).map(|(a, _)| a).collect();
    let mut primary: Vec<String> = top.iter().take(3).map(|a| format!("{a} popüler şarkılar")).collect();
    primary.push(FALLBACK_QUERY.to_string());
    let mut secondary: Vec<String> = top.iter().skip(3).map(|a| format!("{a} popüler şarkılar")).collect();
    secondary.extend(["yeni çıkan Türkçe şarkılar", "Türkçe pop şarkılar", "Türkçe rap şarkılar"].map(String::from));
    let per_query = ((count * 2) as f64 / primary.len() as f64).ceil() as u32;
    let mut pool = search_many(primary, 4, per_query).await;
    if filter_out_existing(pool.clone(), library).len() < count {
        pool.extend(search_many(secondary, 4, per_query).await);
    }
    let available = filter_out_existing(pool, library);
    let (mut fresh, old): (Vec<J>, Vec<J>) = available.into_iter().partition(|t| !exclude.iter().any(|e| e == text(t, "videoId")));
    fresh.extend(old);
    fresh.shuffle(&mut rand::rng());
    fresh.truncate(count);
    Ok(fresh)
}

pub async fn get_song_radio(seed: &J, library: &[J], count: usize) -> Vec<J> {
    let artist = text(seed, "artist");
    let title = text(seed, "title");
    let mut queries = Vec::new();
    if !artist.is_empty() {
        queries.push(format!("{artist} popüler şarkılar"));
        queries.push(format!("{artist} karışık"));
    }
    queries.push(format!("{title} benzer şarkılar"));
    let per_query = ((count * 2) as f64 / queries.len() as f64).ceil() as u32;
    let batches = search_many(queries, 2, per_query).await;
    let mut seen = HashSet::new();
    let mut results: Vec<J> = filter_out_existing(batches, library)
        .into_iter()
        .filter(|r| !is_same_track(seed, text(r, "title"), text(r, "artist")))
        .filter(|r| seen.insert(text(r, "videoId").to_string()))
        .collect();
    results.shuffle(&mut rand::rng());
    results.truncate(count);
    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kanal_adi_yoksa_sanatci_basliktan_alinir() {
        let out = map_entries(&[
            json!({"id": "a", "title": "Sezen Aksu - Gidiyorum (Official Video)"}),
            json!({"id": "b", "title": "TARKAN – Kuzu Kuzu - Akustik"}),
            json!({"id": "c", "title": "SEZEN AKSU (Gidiyorum)"}),
            json!({"id": "d", "title": "Gidiyorum - Sezen Aksu", "uploader": "Sezen Aksu"}),
        ]);
        let artists: Vec<&str> = out.iter().map(|t| text(t, "artist")).collect();
        assert_eq!(artists, ["Sezen Aksu", "TARKAN", "", "Sezen Aksu"]);
        assert_eq!(out[0]["title"], "Sezen Aksu - Gidiyorum (Official Video)");
    }

    #[test]
    fn uzun_derlemeler_elenir_suresiz_kalir() {
        let out = map_entries(&[json!({"id": "a", "title": "x", "duration": 601}), json!({"id": "b", "title": "y", "duration": 200, "channel": "K"}), json!({"id": "c", "title": "z"}), json!({"title": "kimliksiz"})]);
        let ids: Vec<&str> = out.iter().map(|t| text(t, "videoId")).collect();
        assert_eq!(ids, ["b", "c"]);
        assert_eq!(out[0]["artist"], "K");
        assert_eq!(out[0]["url"], "https://www.youtube.com/watch?v=b");
    }

    #[test]
    fn turkce_arama_normallestirme() {
        assert_eq!(normalize_search_text("IŞIK Güneş-Çiçek"), "isik gunes cicek");
    }

    #[test]
    fn esnek_eslesme() {
        assert!(fuzzy_match_fast("sezen", "sezen aksu yalan"));
        assert!(fuzzy_match_fast("aksu sez", "sezen aksu yalan"));
        assert!(fuzzy_match_fast("yalanz", "yalan"));
        assert!(!fuzzy_match_fast("tarkan", "sezen aksu"));
        assert!(!fuzzy_match_fast("", "x"));
    }

    #[test]
    fn kutuphanede_olan_ve_tekrar_edenler_cikar() {
        let library = vec![json!({"title": "Yalan", "artist": "Sezen Aksu"})];
        let results = vec![json!({"videoId": "1", "title": "Sezen Aksu - Yalan", "artist": "Kanal"}), json!({"videoId": "2", "title": "Yeni", "artist": "X"}), json!({"videoId": "2", "title": "Yeni", "artist": "X"})];
        let out = filter_out_existing(results, &library);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0]["videoId"], "2");
    }
}
