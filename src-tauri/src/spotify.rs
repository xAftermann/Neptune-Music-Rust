//! Spotify gömme sayfasından meta veri okuma (spotify-url-info mantığı).
use crate::util::{opt_text, text, J};
use anyhow::{anyhow, bail, Result};
use base64::Engine;
use regex::Regex;
use serde_json::json;
use std::sync::LazyLock;

static SPOTIFY: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)open\.spotify\.com|spotify\.link").unwrap());
static SPOTIFY_LIST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)open\.spotify\.com/(?:[^/]+/)*(playlist|album)/").unwrap());
static YOUTUBE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)(youtube\.com|youtu\.be)").unwrap());
static RESOURCE_PATH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)/(album|artist|episode|playlist|track)/([A-Za-z0-9]+)").unwrap());
static SCRIPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"(?is)<script\b([^>]*)>(.*?)</script>"#).unwrap());

const NOT_DATA: &str = "Couldn't find any data in embed page that we know how to parse.";

pub fn is_spotify_url(url: &str) -> bool {
    SPOTIFY.is_match(url)
}

pub fn is_spotify_playlist_url(url: &str) -> bool {
    SPOTIFY_LIST.is_match(url)
}

pub fn is_youtube_url(url: &str) -> bool {
    YOUTUBE.is_match(url)
}

fn embed_url(url: &str) -> Result<String> {
    let caps = RESOURCE_PATH.captures(url).ok_or_else(|| anyhow!("Couldn't parse '{url}' as valid URL"))?;
    Ok(format!("https://open.spotify.com/embed/{}/{}", caps[1].to_lowercase(), &caps[2]))
}

pub fn parse_embed_html(html: &str) -> Result<J> {
    let mut resource: Option<String> = None;
    let mut initial: Option<String> = None;
    let mut next: Option<String> = None;
    for caps in SCRIPT.captures_iter(html) {
        let attrs = &caps[1];
        let body = caps[2].trim().to_string();
        if attrs.contains("\"resource\"") {
            resource.get_or_insert(body);
        } else if attrs.contains("\"initial-state\"") {
            initial.get_or_insert(body);
        } else if attrs.contains("\"__NEXT_DATA__\"") {
            next.get_or_insert(body);
        }
    }
    let decode = |body: &str| -> Result<J> {
        let bytes = base64::engine::general_purpose::STANDARD.decode(body.as_bytes())?;
        Ok(serde_json::from_slice(&bytes)?)
    };
    if let Some(body) = resource {
        return normalize(decode(&body)?);
    }
    if let Some(body) = initial {
        let parsed = decode(&body)?;
        return normalize(parsed.pointer("/data/entity").cloned().unwrap_or(J::Null));
    }
    if let Some(body) = next {
        let parsed: J = serde_json::from_str(&body)?;
        if let Some(data) = parsed.pointer("/props/pageProps/state/data/entity") {
            return normalize(data.clone());
        }
    }
    bail!("{NOT_DATA}")
}

fn normalize(mut data: J) -> Result<J> {
    if text(&data, "type").is_empty() || text(&data, "name").is_empty() {
        bail!("Data doesn't seem to be of the right shape to parse");
    }
    if !["album", "artist", "episode", "playlist", "track"].contains(&text(&data, "type")) {
        bail!("Not an album, artist, episode, playlist, track. Only these types can be parsed");
    }
    if let Some(kind) = text(&data, "uri").split(':').nth(1).map(str::to_string) {
        data["type"] = json!(kind);
    }
    Ok(data)
}

async fn get_data(url: &str) -> Result<J> {
    let embed = embed_url(url)?;
    let html = crate::net::client()
        .get(embed)
        .header("user-agent", "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/120.0.0.0 Safari/537.36")
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await?
        .text()
        .await?;
    parse_embed_html(&html)
}

fn artist_of(track: &J) -> String {
    if let Some(publisher) = track.pointer("/show/publisher").and_then(J::as_str) {
        return publisher.to_string();
    }
    let artists: Vec<String> = match track.get("artists") {
        Some(J::Array(list)) => list.iter().filter_map(|a| opt_text(a, "name")).collect(),
        Some(single) => opt_text(single, "name").into_iter().collect(),
        None => Vec::new(),
    };
    let mut out = String::new();
    for (i, name) in artists.iter().enumerate() {
        if i > 0 {
            out.push_str(if i == artists.len() - 1 { " & " } else { ", " });
        }
        out.push_str(name);
    }
    if out.is_empty() {
        text(track, "subtitle").to_string()
    } else {
        out
    }
}

fn to_track(t: &J) -> J {
    json!({"artist": artist_of(t), "name": t.get("title")})
}

fn tracks_of(data: &J) -> Vec<J> {
    match data.get("trackList").and_then(J::as_array) {
        Some(list) => list.iter().map(to_track).collect(),
        None => vec![to_track(data)],
    }
}

fn largest_image(data: &J) -> Option<String> {
    let images = data.pointer("/coverArt/sources").or_else(|| data.get("images")).or_else(|| data.pointer("/visualIdentity/image"))?.as_array()?;
    let mut best: Option<&J> = None;
    for image in images {
        let w = |v: &J| v.get("width").and_then(J::as_f64).unwrap_or(0.0);
        best = Some(match best {
            Some(current) if w(current) > w(image) => current,
            _ => image,
        });
    }
    best.and_then(|b| opt_text(b, "url"))
}

pub async fn resolve_track(url: &str) -> Result<J> {
    let data = get_data(url).await?;
    if text(&data, "type") != "track" {
        bail!("Bu link bir Spotify şarkısına ait değil (albüm/playlist henüz desteklenmiyor).");
    }
    let first = tracks_of(&data).into_iter().next().unwrap_or(J::Null);
    Ok(json!({"title": first.get("name"), "artist": first.get("artist"), "cover": largest_image(&data), "sourceUrl": url}))
}

pub fn playlist_from_data(data: &J) -> Result<J> {
    let preview_image = largest_image(data);
    let list = tracks_of(data);
    let tracks: Vec<J> = list
        .iter()
        .filter_map(|t| {
            let title = opt_text(t, "name")?;
            let artist = opt_text(t, "artist")?;
            Some(json!({"title": title, "artist": artist, "cover": preview_image}))
        })
        .collect();
    if tracks.is_empty() {
        bail!("Bu listeden şarkı bilgisi alınamadı.");
    }
    let name = opt_text(data, "name").or_else(|| list.first().and_then(|t| opt_text(t, "name"))).unwrap_or_else(|| "Spotify Listesi".into());
    Ok(json!({"name": name, "tracks": tracks}))
}

pub async fn get_playlist_tracks(url: &str) -> Result<J> {
    playlist_from_data(&get_data(url).await?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn baglanti_turleri() {
        assert!(is_spotify_url("https://open.spotify.com/track/x"));
        assert!(is_spotify_url("https://spotify.link/x"));
        assert!(is_spotify_playlist_url("https://open.spotify.com/intl-tr/playlist/abc"));
        assert!(is_spotify_playlist_url("https://open.spotify.com/album/abc"));
        assert!(!is_spotify_playlist_url("https://open.spotify.com/track/abc"));
        assert!(is_youtube_url("https://youtu.be/x"));
    }

    #[test]
    fn gomme_adresi_dil_onekini_atar() {
        assert_eq!(embed_url("https://open.spotify.com/intl-tr/playlist/abc123?si=x").unwrap(), "https://open.spotify.com/embed/playlist/abc123");
        assert!(embed_url("https://example.com/").is_err());
    }

    #[test]
    fn next_data_ayristirma_ve_sarki_listesi() {
        let entity = json!({"type": "playlist", "name": "Liste", "uri": "spotify:playlist:abc",
            "coverArt": {"sources": [{"width": 64, "url": "small"}, {"width": 640, "url": "big"}]},
            "trackList": [
                {"title": "Şarkı", "subtitle": "Sanatçı A, Sanatçı B"},
                {"title": "Diğer", "artists": [{"name": "X"}, {"name": "Y"}, {"name": "Z"}]},
                {"title": "Sanatçısız"}
            ]});
        let page = json!({"props": {"pageProps": {"state": {"data": {"entity": entity}}}}});
        let html = format!("<html><body><script id=\"__NEXT_DATA__\" type=\"application/json\">{page}</script></body></html>");
        let data = parse_embed_html(&html).unwrap();
        let out = playlist_from_data(&data).unwrap();
        assert_eq!(out["name"], "Liste");
        let tracks = out["tracks"].as_array().unwrap();
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0]["artist"], "Sanatçı A, Sanatçı B");
        assert_eq!(tracks[1]["artist"], "X, Y & Z");
        assert_eq!(tracks[0]["cover"], "big");
    }

    #[test]
    fn taninmayan_sayfa_hata_verir() {
        let error = parse_embed_html("<html><body></body></html>").unwrap_err().to_string();
        assert!(error.contains("Couldn't find any data in embed page"));
    }
}
