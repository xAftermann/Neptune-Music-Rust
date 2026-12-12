//! Deezer'ın herkese açık API'si: bağlantıdan şarkı, albüm ve çalma listesi bilgisi. Anahtar ve hesap
//! gerekmez; yalnızca herkese açık içerik okunur. Ses Deezer'dan değil, Spotify'da olduğu gibi
//! başlık ve sanatçıyla YouTube'da aranarak indirilir.
use crate::util::{opt_text, J};
use anyhow::{anyhow, bail, Result};
use regex::Regex;
use serde_json::json;
use std::sync::LazyLock;

const API: &str = "https://api.deezer.com";
/// Tek içe aktarmada okunacak en fazla şarkı sayısı.
const MAX_TRACKS: usize = 2000;
const PAGE: usize = 100;

static RESOURCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^/(?:[a-z]{2}(?:-[a-z]{2})?/)?(track|album|playlist)/(\d+)").unwrap());

fn host_of(url: &str) -> Option<String> {
    url::Url::parse(url.trim()).ok().and_then(|u| u.host_str().map(|h| h.to_lowercase()))
}

fn is_short_host(host: &str) -> bool {
    matches!(host, "link.deezer.com" | "deezer.page.link" | "dzr.page.link")
}

pub fn is_deezer_url(url: &str) -> bool {
    host_of(url).map(|h| h == "deezer.com" || h.ends_with(".deezer.com") || is_short_host(&h)).unwrap_or(false)
}

/// (`track`, `album` veya `playlist`, sayısal kimlik). Kısa bağlantılar önce `canonical` ile açılmalıdır.
pub fn parse_resource(url: &str) -> Option<(String, String)> {
    let parsed = url::Url::parse(url.trim()).ok()?;
    let host = parsed.host_str()?.to_lowercase();
    if !(host == "deezer.com" || host.ends_with(".deezer.com")) {
        return None;
    }
    let caps = RESOURCE.captures(parsed.path())?;
    Some((caps[1].to_lowercase(), caps[2].to_string()))
}

/// Albüm veya çalma listesi bağlantısı mı? Kısa bağlantılar içeriği bilinmediği için kabul edilir;
/// açılınca şarkı çıkarsa içe aktarma açık bir mesajla durur.
pub fn is_deezer_playlist_url(url: &str) -> bool {
    match host_of(url) {
        Some(h) if is_short_host(&h) => true,
        Some(_) => matches!(parse_resource(url), Some((kind, _)) if kind != "track"),
        None => false,
    }
}

/// Kısa paylaşım bağlantılarını yönlendirmeleri izleyerek gerçek adrese çevirir.
pub async fn canonical(url: &str) -> Result<String> {
    let host = host_of(url).ok_or_else(|| anyhow!("Geçerli bir Deezer bağlantısı gir."))?;
    if !is_short_host(&host) {
        return Ok(url.trim().to_string());
    }
    let response = crate::net::client().get(url.trim()).timeout(std::time::Duration::from_secs(15)).send().await.map_err(|e| anyhow!("Deezer bağlantısı açılamadı: {e}"))?;
    Ok(response.url().to_string())
}

/// Deezer hata gövdesinden (`{"error": {"code": ..., "message": ...}}`) Türkçe mesaj üretir.
pub fn error_message(body: &J) -> Option<String> {
    let error = body.get("error").filter(|e| e.is_object())?;
    Some(match error.get("code").and_then(J::as_i64) {
        Some(4) => "Deezer istek sınırına ulaşıldı; biraz bekleyip tekrar dene.".to_string(),
        Some(200) => "Bu Deezer içeriği herkese açık değil.".to_string(),
        Some(800) => "Deezer'da bulunamadı veya herkese açık değil.".to_string(),
        _ => format!("Deezer hatası: {}", opt_text(error, "message").unwrap_or_else(|| "bilinmeyen".into())),
    })
}

async fn api(path: &str) -> Result<J> {
    let body: J = crate::net::client().get(format!("{API}{path}")).timeout(std::time::Duration::from_secs(20)).send().await.map_err(|e| anyhow!("Deezer'a ulaşılamadı: {e}"))?.json().await.map_err(|_| anyhow!("Deezer yanıtı okunamadı."))?;
    match error_message(&body) {
        Some(message) => bail!("{message}"),
        None => Ok(body),
    }
}

/// Deezer şarkı nesnesinden `{title, artist, cover}`; başlık veya sanatçı yoksa `None`.
pub fn to_track(t: &J, fallback_cover: Option<&str>) -> Option<J> {
    let title = opt_text(t, "title")?;
    let artist = t.pointer("/artist/name").and_then(J::as_str).map(str::to_string).filter(|a| !a.is_empty())?;
    let cover = ["cover_xl", "cover_big", "cover_medium"].iter().find_map(|key| t.pointer(&format!("/album/{key}")).and_then(J::as_str)).or(fallback_cover).filter(|c| !c.is_empty());
    Some(json!({"title": title, "artist": artist, "cover": cover}))
}

fn first_text(value: &J, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|k| opt_text(value, k))
}

/// Sayfalanmış `data` dizilerinden liste oluşturur; hiç şarkı yoksa hata verir.
pub fn playlist_from_pages(name: &str, cover: Option<&str>, pages: &[Vec<J>]) -> Result<J> {
    let tracks: Vec<J> = pages.iter().flatten().filter_map(|t| to_track(t, cover)).take(MAX_TRACKS).collect();
    if tracks.is_empty() {
        bail!("Bu listeden şarkı bilgisi alınamadı.");
    }
    Ok(json!({"name": if name.is_empty() { "Deezer Listesi" } else { name }, "tracks": tracks}))
}

pub async fn resolve_track(url: &str) -> Result<J> {
    let url = canonical(url).await?;
    let (kind, id) = parse_resource(&url).ok_or_else(|| anyhow!("Deezer bağlantısı tanınmadı."))?;
    if kind != "track" {
        bail!("Bu link bir Deezer şarkısına ait değil (albüm/liste için içe aktarmayı kullan).");
    }
    let data = api(&format!("/track/{id}")).await?;
    let track = to_track(&data, None).ok_or_else(|| anyhow!("Deezer şarkı bilgisi eksik."))?;
    Ok(json!({"title": track["title"], "artist": track["artist"], "cover": track["cover"], "sourceUrl": url}))
}

pub async fn get_playlist_tracks(url: &str) -> Result<J> {
    let url = canonical(url).await?;
    let (kind, id) = parse_resource(&url).ok_or_else(|| anyhow!("Deezer bağlantısı tanınmadı."))?;
    if kind == "track" {
        bail!("Bu link bir Deezer şarkısına ait (albüm/liste değil).");
    }
    let head = api(&format!("/{kind}/{id}")).await?;
    let name = opt_text(&head, "title").unwrap_or_default();
    let cover = first_text(&head, &["picture_xl", "cover_xl", "picture_big", "cover_big"]);
    let mut pages: Vec<Vec<J>> = Vec::new();
    let mut index = 0;
    while index < MAX_TRACKS {
        let page = api(&format!("/{kind}/{id}/tracks?index={index}&limit={PAGE}")).await?;
        let data = page.get("data").and_then(J::as_array).cloned().unwrap_or_default();
        let count = data.len();
        // Albüm şarkılarında albüm bilgisi bulunmaz; kapak albümden alınır.
        pages.push(data);
        if count < PAGE || page.get("next").map(|n| n.is_null()).unwrap_or(true) {
            break;
        }
        index += PAGE;
    }
    playlist_from_pages(&name, cover.as_deref(), &pages)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baglanti_turleri() {
        assert!(is_deezer_url("https://www.deezer.com/tr/playlist/123"));
        assert!(is_deezer_url("https://deezer.com/album/5"));
        assert!(is_deezer_url("https://link.deezer.com/s/abc"));
        assert!(is_deezer_url("https://deezer.page.link/xyz"));
        assert!(!is_deezer_url("https://evildeezer.com/playlist/1"));
        assert!(!is_deezer_url("https://deezer.com.evil.test/playlist/1"));
        assert!(!is_deezer_url("https://open.spotify.com/playlist/1"));
        assert!(!is_deezer_url("yok"));
        assert!(is_deezer_playlist_url("https://www.deezer.com/en/playlist/1234567"));
        assert!(is_deezer_playlist_url("https://www.deezer.com/album/302127"));
        assert!(is_deezer_playlist_url("https://link.deezer.com/s/abc"));
        assert!(!is_deezer_playlist_url("https://www.deezer.com/track/3135556"));
        assert!(!is_deezer_playlist_url("https://example.com/playlist/12"));
    }

    #[test]
    fn kaynak_ayristirma() {
        assert_eq!(parse_resource("https://www.deezer.com/tr/playlist/1313621735?utm=x"), Some(("playlist".into(), "1313621735".into())));
        assert_eq!(parse_resource("https://www.deezer.com/pt-br/album/302127"), Some(("album".into(), "302127".into())));
        assert_eq!(parse_resource("https://www.deezer.com/track/3135556"), Some(("track".into(), "3135556".into())));
        assert_eq!(parse_resource("https://www.deezer.com/tr/artist/27"), None);
        assert_eq!(parse_resource("https://example.com/track/1"), None);
        assert_eq!(parse_resource("https://link.deezer.com/s/abc"), None, "kısa bağlantı önce açılmalı");
    }

    #[test]
    fn hata_govdeleri_turkce_mesaja_cevrilir() {
        assert_eq!(error_message(&json!({"error": {"code": 800, "message": "no data"}})).unwrap(), "Deezer'da bulunamadı veya herkese açık değil.");
        assert!(error_message(&json!({"error": {"code": 4, "type": "Exception"}})).unwrap().contains("istek sınırı"));
        assert!(error_message(&json!({"error": {"code": 200}})).unwrap().contains("herkese açık değil"));
        assert!(error_message(&json!({"error": {"code": 999, "message": "x"}})).unwrap().contains("x"));
        assert!(error_message(&json!({"data": []})).is_none());
    }

    #[test]
    fn sarki_nesnesi_donusumu() {
        let full = json!({"title": "Şarkı (Remix)", "artist": {"name": "Ceza"}, "album": {"cover_xl": "https://c/xl.jpg", "cover_big": "https://c/big.jpg"}});
        let track = to_track(&full, Some("https://c/yedek.jpg")).unwrap();
        assert_eq!(track["title"], "Şarkı (Remix)");
        assert_eq!(track["artist"], "Ceza");
        assert_eq!(track["cover"], "https://c/xl.jpg");
        // Albüm şarkılarında albüm kapağı yoktur; yedek kullanılır.
        let bare = json!({"title": "Parça", "artist": {"name": "Sagopa"}});
        assert_eq!(to_track(&bare, Some("https://c/yedek.jpg")).unwrap()["cover"], "https://c/yedek.jpg");
        assert!(to_track(&bare, None).unwrap()["cover"].is_null());
        assert!(to_track(&json!({"title": "", "artist": {"name": "x"}}), None).is_none());
        assert!(to_track(&json!({"title": "x", "artist": {}}), None).is_none());
        assert!(to_track(&json!({"title": "x"}), None).is_none());
    }

    #[test]
    fn liste_sayfalardan_olusur_ve_bos_liste_hata_verir() {
        let page1: Vec<J> = (0..3).map(|i| json!({"title": format!("T{i}"), "artist": {"name": "A"}})).collect();
        let page2 = vec![json!({"title": "T3", "artist": {"name": "B"}}), json!({"title": "", "artist": {"name": "B"}})];
        let list = playlist_from_pages("Deneme", Some("https://c/p.jpg"), &[page1, page2]).unwrap();
        assert_eq!(list["name"], "Deneme");
        assert_eq!(list["tracks"].as_array().unwrap().len(), 4, "başlıksız kayıt atlanmalı");
        assert_eq!(list["tracks"][3]["artist"], "B");
        assert_eq!(playlist_from_pages("", None, &[vec![json!({"title": "x", "artist": {"name": "y"}})]]).unwrap()["name"], "Deezer Listesi");
        assert!(playlist_from_pages("x", None, &[Vec::new()]).is_err());
        let many: Vec<J> = (0..MAX_TRACKS + 30).map(|i| json!({"title": format!("T{i}"), "artist": {"name": "A"}})).collect();
        assert_eq!(playlist_from_pages("x", None, &[many]).unwrap()["tracks"].as_array().unwrap().len(), MAX_TRACKS);
    }
}
