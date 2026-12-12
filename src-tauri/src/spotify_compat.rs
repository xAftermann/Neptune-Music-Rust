//! Spotify Web API "player" yanıt biçimi. Spotify'a göre yazılmış bot, widget ve araçlar adresi
//! değiştirerek Neptune'dan okuyabilsin diye yerel API şu an çalan şarkıyı bu biçimde de sunar.
//! Buradaki işlevler yalnızca JSON üretir; yönlendirme ve ağ işi `api_server.rs` içindedir.
use crate::util::{opt_text, text, J};
use serde_json::json;

pub const DEVICE_ID: &str = "neptune-music";

/// Neptune tekrar kipini Spotify'ın `repeat_state` değerine çevirir.
pub fn repeat_state(mode: &str) -> &'static str {
    match mode {
        "one" => "track",
        "all" => "context",
        _ => "off",
    }
}

/// Spotify `state` parametresini Neptune tekrar kipine çevirir; geçersizse `None`.
pub fn repeat_mode(state: &str) -> Option<&'static str> {
    match state {
        "track" => Some("one"),
        "context" => Some("all"),
        "off" => Some("off"),
        _ => None,
    }
}

/// Unix milisaniyesini `2026-11-22T10:20:30.123Z` biçimine çevirir (Spotify `played_at`).
pub fn iso_time(ms: i64) -> String {
    let secs = ms.div_euclid(1000);
    let millis = ms.rem_euclid(1000);
    let days = secs.div_euclid(86_400);
    let rest = secs.rem_euclid(86_400);
    // Gün sayısından takvim tarihi (Howard Hinnant algoritması).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}.{millis:03}Z", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// "A, B & C" biçimindeki sanatçı metnini ayrı sanatçılara böler.
pub fn split_artists(artist: &str) -> Vec<String> {
    let names: Vec<String> = artist.split(", ").flat_map(|part| part.split(" & ")).map(|n| n.trim().to_string()).filter(|n| !n.is_empty()).collect();
    if names.is_empty() {
        vec![artist.trim().to_string()].into_iter().filter(|n| !n.is_empty()).collect()
    } else {
        names
    }
}

fn artist_object(name: &str) -> J {
    json!({"external_urls": {}, "href": null, "id": null, "name": name, "type": "artist", "uri": format!("neptune:artist:{}", name.to_lowercase().replace(' ', "-"))})
}

/// Spotify `track` nesnesi. `cover_url` mutlak adres olmalı; `duration_s` saniye cinsindendir.
pub fn track_object(track: &J, duration_s: f64, cover_url: Option<&str>, album_name: &str) -> J {
    let id = opt_text(track, "id").unwrap_or_default();
    let title = text(track, "title");
    let artists: Vec<J> = split_artists(text(track, "artist")).iter().map(|n| artist_object(n)).collect();
    let images: Vec<J> = cover_url.map(|u| vec![json!({"url": u, "height": 640, "width": 640})]).unwrap_or_default();
    let album = json!({
        "album_type": "single", "total_tracks": 1, "available_markets": [], "external_urls": {}, "href": null,
        "id": id, "images": images, "name": if album_name.is_empty() { title } else { album_name },
        "release_date": null, "release_date_precision": "day", "type": "album", "uri": format!("neptune:album:{id}"),
        "artists": artists,
    });
    json!({
        "album": album, "artists": artists, "available_markets": [], "disc_number": 1,
        "duration_ms": (duration_s.max(0.0) * 1000.0).round() as i64, "explicit": false,
        "external_ids": {}, "external_urls": {}, "href": null, "id": id, "is_local": opt_text(track, "filePath").is_some(),
        "name": title, "popularity": 0, "preview_url": null, "track_number": 1, "type": "track", "uri": format!("neptune:track:{id}"),
    })
}

/// Arayüz konumu birkaç saniyede bir bildirir. Çalıyorsa konum, bildirimden bu yana geçen süre kadar
/// ilerletilir (şarkı süresini aşmaz); böylece istemciler gecikmiş bir `progress_ms` görmez.
pub fn extrapolate(state: &J, updated_at_ms: i64, now_ms: i64) -> J {
    let mut out = state.clone();
    let playing = state.get("playing").and_then(J::as_bool).unwrap_or(false);
    if !playing || updated_at_ms <= 0 || now_ms <= updated_at_ms {
        return out;
    }
    let position = state.get("position").and_then(J::as_f64).unwrap_or(0.0);
    let duration = state.get("duration").and_then(J::as_f64).unwrap_or(0.0);
    let rate = state.get("playbackRate").and_then(J::as_f64).filter(|r| *r > 0.0).unwrap_or(1.0);
    let moved = position + (now_ms - updated_at_ms) as f64 / 1000.0 * rate;
    out["position"] = json!(if duration > 0.0 { moved.min(duration) } else { moved });
    out
}

fn current_track(state: &J, base: &str) -> Option<J> {
    let track = state.get("track").filter(|t| t.is_object() && !text(t, "title").is_empty())?;
    let has_cover = opt_text(track, "cover").is_some();
    let cover = has_cover.then(|| format!("{base}/api/playback/cover"));
    let duration = state.get("duration").and_then(J::as_f64).unwrap_or(0.0);
    Some(track_object(track, duration, cover.as_deref(), state.get("playlist").and_then(J::as_str).unwrap_or("")))
}

fn context_object(state: &J) -> J {
    match state.get("playlist").and_then(J::as_str).filter(|p| !p.is_empty()) {
        Some(name) => json!({"type": "playlist", "href": null, "external_urls": {}, "uri": format!("neptune:playlist:{}", playlist_slug(name))}),
        None => J::Null,
    }
}

/// `GET /v1/me/player/currently-playing`. Çalan şarkı yoksa `None` (204 yanıtı).
pub fn currently_playing(state: &J, base: &str, now_ms: i64) -> Option<J> {
    let item = current_track(state, base)?;
    let position = state.get("position").and_then(J::as_f64).unwrap_or(0.0);
    Some(json!({
        "timestamp": now_ms, "context": context_object(state), "progress_ms": (position.max(0.0) * 1000.0).round() as i64,
        "item": item, "currently_playing_type": "track", "actions": {"disallows": {"resuming": false}},
        "is_playing": state.get("playing").and_then(J::as_bool).unwrap_or(false),
    }))
}

pub fn device(state: &J) -> J {
    json!({
        "id": DEVICE_ID, "is_active": true, "is_private_session": false, "is_restricted": false,
        "name": "Neptune Music", "type": "Computer", "supports_volume": true,
        "volume_percent": state.get("volume").filter(|v| v.is_number()).cloned().unwrap_or(J::Null),
    })
}

/// `GET /v1/me/player`: çalan şarkı yanıtına cihaz, karıştırma ve tekrar durumu eklenir.
pub fn player_state(state: &J, base: &str, now_ms: i64) -> Option<J> {
    let mut out = currently_playing(state, base, now_ms)?;
    out["device"] = device(state);
    out["shuffle_state"] = json!(state.get("shuffle").and_then(J::as_bool).unwrap_or(false));
    out["repeat_state"] = json!(repeat_state(state.get("repeat").and_then(J::as_str).unwrap_or("off")));
    out["smart_shuffle"] = json!(false);
    Some(out)
}

pub fn devices(state: &J) -> J {
    json!({"devices": [device(state)]})
}

pub fn me() -> J {
    json!({"id": "neptune", "display_name": "Neptune Music", "product": "open", "type": "user", "uri": "neptune:user:local", "href": null,
        "external_urls": {}, "followers": {"href": null, "total": 0}, "images": [], "country": null, "email": null})
}

/// `GET /v1/me/player/recently-played`: dinleme geçmişi kayıtlarından sayfa üretir.
pub fn recently_played(entries: &[J], resolve: &dyn Fn(&str) -> Option<J>, limit: usize) -> J {
    let items: Vec<J> = entries
        .iter()
        .filter_map(|entry| {
            let track = resolve(text(entry, "trackId"))?;
            let played_at = entry.get("playedAt").and_then(J::as_i64).unwrap_or(0);
            Some(json!({"track": track_object(&track, track.get("duration").and_then(J::as_f64).unwrap_or(0.0), None, ""), "played_at": iso_time(played_at), "context": J::Null}))
        })
        .take(limit)
        .collect();
    json!({"items": items, "next": null, "cursors": null, "limit": limit, "href": null})
}

/// `neptune:track:<kimlik>` adresinden veya çıplak kimlikten şarkı kimliğini çıkarır.
/// Spotify adresleri (`spotify:track:...`) Neptune'da karşılığı olmadığı için `None` döner.
pub fn neptune_track_id(uri: &str) -> Option<String> {
    let uri = uri.trim();
    let id = match uri.strip_prefix("neptune:track:") {
        Some(id) => id,
        None if uri.contains(':') || uri.contains('/') => return None,
        None => uri,
    };
    (!id.is_empty() && id.len() <= 100 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).then(|| id.to_string())
}

/// `neptune:playlist:<kimlik veya ad>` adresinden çalma listesi başvurusunu çıkarır.
pub fn neptune_playlist_ref(uri: &str) -> Option<String> {
    uri.trim().strip_prefix("neptune:playlist:").map(str::to_string).filter(|r| !r.is_empty())
}

/// Çalma listesi adının `context.uri` içindeki biçimi.
pub fn playlist_slug(name: &str) -> String {
    name.to_lowercase().replace(' ', "-")
}

/// Arayüzün kuyruk yanıtından (`{currentIndex, tracks: [...]}`) Spotify `queue` yanıtı üretir.
pub fn queue_response(queue: &J, state: &J, base: &str, now_ms: i64) -> J {
    let tracks = queue.get("tracks").and_then(J::as_array).cloned().unwrap_or_default();
    let index = queue.get("currentIndex").and_then(J::as_i64).filter(|i| *i >= 0).map(|i| i as usize);
    let item = |t: &J| {
        let cover = opt_text(t, "cover").filter(|c| c.starts_with("http://") || c.starts_with("https://"));
        track_object(t, t.get("duration").and_then(J::as_f64).unwrap_or(0.0), cover.as_deref(), "")
    };
    let current = if state.get("track").map(|t| text(t, "id")).filter(|id| !id.is_empty()).is_some() { currently_playing(state, base, now_ms).map(|c| c["item"].clone()) } else { None };
    let current = current.or_else(|| index.and_then(|i| tracks.get(i)).map(item)).unwrap_or(J::Null);
    let upcoming: Vec<J> = match index {
        Some(i) => tracks.iter().skip(i + 1).map(item).collect(),
        None => Vec::new(),
    };
    json!({"currently_playing": current, "queue": upcoming})
}

/// `GET /v1/search`: yalnızca `track` türü desteklenir; diğer istenen türler boş sayfa döner.
pub fn search_response(tracks: &[J], types: &[String], limit: usize, offset: usize) -> J {
    let page = |items: Vec<J>, total: usize| json!({"href": null, "items": items, "limit": limit, "next": null, "offset": offset, "previous": null, "total": total});
    let mut out = serde_json::Map::new();
    for kind in types {
        let key = format!("{kind}s");
        let value = if kind == "track" {
            let items: Vec<J> = tracks.iter().skip(offset).take(limit).map(|t| track_object(t, t.get("duration").and_then(J::as_f64).unwrap_or(0.0), opt_text(t, "coverRemote").as_deref(), "")).collect();
            page(items, tracks.len())
        } else {
            page(Vec::new(), 0)
        };
        out.insert(key, value);
    }
    J::Object(out)
}

/// Sorgu metnine uyan şarkılar: başlıkta veya sanatçıda büyük/küçük harf gözetmeden geçmesi yeterlidir.
pub fn filter_tracks(tracks: Vec<J>, query: &str) -> Vec<J> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Vec::new();
    }
    tracks.into_iter().filter(|t| text(t, "title").to_lowercase().contains(&q) || text(t, "artist").to_lowercase().contains(&q)).collect()
}

/// Spotify hata gövdesi: `{"error": {"status": 400, "message": "..."}}`.
pub fn error_body(status: u16, message: &str) -> J {
    json!({"error": {"status": status, "message": message}})
}

#[cfg(test)]
mod tests {
    use super::*;

    fn playing_state() -> J {
        json!({"playing": true, "paused": false, "position": 12.5, "duration": 200.25, "volume": 40, "shuffle": true, "repeat": "all",
            "playlist": "Yol Listesi", "track": {"id": "t1", "title": "Şarkı", "artist": "A, B & C", "cover": "https://k/x.jpg", "filePath": "C:/m/a.opus"}})
    }

    #[test]
    fn calan_sarki_spotify_alanlarini_tasir() {
        let out = currently_playing(&playing_state(), "http://127.0.0.1:1437", 1_700_000_000_000).unwrap();
        assert_eq!(out["is_playing"], true);
        assert_eq!(out["progress_ms"], 12_500);
        assert_eq!(out["timestamp"], 1_700_000_000_000i64);
        assert_eq!(out["currently_playing_type"], "track");
        let item = &out["item"];
        assert_eq!(item["name"], "Şarkı");
        assert_eq!(item["duration_ms"], 200_250);
        assert_eq!(item["type"], "track");
        assert_eq!(item["uri"], "neptune:track:t1");
        let names: Vec<&str> = item["artists"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["A", "B", "C"]);
        assert_eq!(item["album"]["images"][0]["url"], "http://127.0.0.1:1437/api/playback/cover");
        assert_eq!(item["album"]["name"], "Yol Listesi");
        assert_eq!(out["context"]["type"], "playlist");
    }

    #[test]
    fn calan_sarki_yoksa_icerik_yok() {
        let idle = json!({"playing": false, "paused": true, "track": null, "position": 0, "duration": 0});
        assert!(currently_playing(&idle, "http://x", 0).is_none());
        assert!(player_state(&idle, "http://x", 0).is_none());
        let untitled = json!({"playing": true, "track": {"id": "x", "title": "", "artist": "y"}});
        assert!(currently_playing(&untitled, "http://x", 0).is_none());
    }

    #[test]
    fn kapaksiz_sarkida_gorsel_listesi_bos() {
        let mut state = playing_state();
        state["track"]["cover"] = J::Null;
        state["playlist"] = J::Null;
        let out = currently_playing(&state, "http://x", 0).unwrap();
        assert_eq!(out["item"]["album"]["images"], json!([]));
        assert_eq!(out["item"]["album"]["name"], "Şarkı");
        assert!(out["context"].is_null());
    }

    #[test]
    fn oynatici_durumu_cihaz_karistirma_ve_tekrari_ekler() {
        let out = player_state(&playing_state(), "http://x", 0).unwrap();
        assert_eq!(out["shuffle_state"], true);
        assert_eq!(out["repeat_state"], "context");
        assert_eq!(out["device"]["name"], "Neptune Music");
        assert_eq!(out["device"]["volume_percent"], 40);
        assert_eq!(devices(&playing_state())["devices"][0]["id"], DEVICE_ID);
    }

    #[test]
    fn tekrar_kipleri_iki_yonde_cevrilir() {
        for (neptune, spotify) in [("off", "off"), ("all", "context"), ("one", "track")] {
            assert_eq!(repeat_state(neptune), spotify);
            assert_eq!(repeat_mode(spotify), Some(neptune));
        }
        assert_eq!(repeat_mode("bilinmeyen"), None);
        assert_eq!(repeat_state("bilinmeyen"), "off");
    }

    #[test]
    fn sanatci_bolme() {
        assert_eq!(split_artists("Ceza"), ["Ceza"]);
        assert_eq!(split_artists("A, B & C"), ["A", "B", "C"]);
        assert_eq!(split_artists("  "), Vec::<String>::new());
    }

    #[test]
    fn iso_zaman_bilinen_ornekler() {
        assert_eq!(iso_time(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(iso_time(1_700_000_000_123), "2023-11-14T22:13:20.123Z");
        assert_eq!(iso_time(951_782_400_000), "2000-02-29T00:00:00.000Z");
        assert_eq!(iso_time(-1), "1969-12-31T23:59:59.999Z");
    }

    #[test]
    fn son_calinanlar_kayitsiz_sarkilari_atlar_ve_sinirlar() {
        let entries = vec![json!({"trackId": "a", "playedAt": 1_700_000_000_000i64}), json!({"trackId": "yok", "playedAt": 1}), json!({"trackId": "b", "playedAt": 0})];
        let resolve = |id: &str| (id != "yok").then(|| json!({"id": id, "title": format!("T-{id}"), "artist": "X", "duration": 10}));
        let out = recently_played(&entries, &resolve, 10);
        let items = out["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["track"]["name"], "T-a");
        assert_eq!(items[0]["played_at"], "2023-11-14T22:13:20.000Z");
        assert_eq!(items[0]["track"]["duration_ms"], 10_000);
        assert_eq!(recently_played(&entries, &resolve, 1)["items"].as_array().unwrap().len(), 1);
    }

    #[test]
    fn konum_bildirimden_gecen_sure_kadar_ilerletilir() {
        let state = json!({"playing": true, "position": 10.0, "duration": 100.0, "playbackRate": 1});
        assert_eq!(extrapolate(&state, 1_000, 3_500)["position"], json!(12.5));
        // Hız 2x ise iki kat ilerler.
        let fast = json!({"playing": true, "position": 10.0, "duration": 100.0, "playbackRate": 2});
        assert_eq!(extrapolate(&fast, 1_000, 3_000)["position"], json!(14.0));
        // Süreyi aşmaz.
        assert_eq!(extrapolate(&state, 1_000, 500_000)["position"], json!(100.0));
        // Duraklatılmışsa, hiç bildirim yoksa veya saat geriye gittiyse değişmez.
        let paused = json!({"playing": false, "position": 10.0, "duration": 100.0});
        assert_eq!(extrapolate(&paused, 1_000, 9_000)["position"], json!(10.0));
        assert_eq!(extrapolate(&state, 0, 9_000)["position"], json!(10.0));
        assert_eq!(extrapolate(&state, 5_000, 4_000)["position"], json!(10.0));
        // Süre bilinmiyorsa sınırsız ilerler.
        let open = json!({"playing": true, "position": 1.0, "duration": 0});
        assert_eq!(extrapolate(&open, 0, 0)["position"], json!(1.0));
        assert_eq!(extrapolate(&open, 1_000, 2_000)["position"], json!(2.0));
    }

    #[test]
    fn adresten_kimlik_cikarma() {
        assert_eq!(neptune_track_id("neptune:track:abc-123_X").as_deref(), Some("abc-123_X"));
        assert_eq!(neptune_track_id("abc-123").as_deref(), Some("abc-123"));
        assert_eq!(neptune_track_id("spotify:track:4cOdK2wGLETKBW3PvgPWqT"), None);
        assert_eq!(neptune_track_id("https://open.spotify.com/track/x"), None);
        assert_eq!(neptune_track_id("neptune:track:"), None);
        assert_eq!(neptune_track_id("neptune:track:../x"), None);
        assert_eq!(neptune_track_id(""), None);
        assert_eq!(neptune_playlist_ref("neptune:playlist:yol-listesi").as_deref(), Some("yol-listesi"));
        assert_eq!(neptune_playlist_ref("spotify:playlist:x"), None);
        assert_eq!(playlist_slug("Yol Listesi"), "yol-listesi");
    }

    #[test]
    fn kuyruk_yaniti_siradakileri_ayirir() {
        let queue = json!({"source": "library", "currentIndex": 1, "count": 4, "tracks": [
            {"id": "a", "title": "A", "artist": "X", "cover": null}, {"id": "b", "title": "B", "artist": "Y", "cover": "https://k/b.jpg"},
            {"id": "c", "title": "C", "artist": "Z", "cover": "file:///C:/k.jpg"}, {"id": "d", "title": "D", "artist": "W"}]});
        let idle = json!({"playing": false, "track": null});
        let out = queue_response(&queue, &idle, "http://x", 0);
        assert_eq!(out["currently_playing"]["name"], "B");
        let names: Vec<&str> = out["queue"].as_array().unwrap().iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, ["C", "D"]);
        assert_eq!(out["queue"][0]["album"]["images"], json!([]), "yerel kapak adresi sızdırılmamalı");
        // Çalan şarkı varsa süre ve kapak durumdan gelir.
        let state = json!({"playing": true, "position": 5.0, "duration": 90.0, "track": {"id": "b", "title": "B", "artist": "Y", "cover": "https://k/b.jpg"}});
        let with_state = queue_response(&queue, &state, "http://x", 0);
        assert_eq!(with_state["currently_playing"]["duration_ms"], 90_000);
        // Boş kuyruk.
        let empty = queue_response(&json!({"tracks": [], "currentIndex": -1}), &idle, "http://x", 0);
        assert!(empty["currently_playing"].is_null());
        assert_eq!(empty["queue"], json!([]));
    }

    #[test]
    fn arama_yaniti_sayfalar_ve_desteklenmeyen_turleri_bos_doner() {
        let tracks: Vec<J> = (0..5).map(|i| json!({"id": format!("t{i}"), "title": format!("Şarkı {i}"), "artist": "Ceza"})).collect();
        let out = search_response(&tracks, &["track".into(), "album".into()], 2, 1);
        assert_eq!(out["tracks"]["total"], 5);
        assert_eq!(out["tracks"]["offset"], 1);
        let items = out["tracks"]["items"].as_array().unwrap();
        assert_eq!(items.len(), 2);
        assert_eq!(items[0]["name"], "Şarkı 1");
        assert_eq!(out["albums"]["items"], json!([]));
        assert_eq!(out["albums"]["total"], 0);
        assert!(out.get("artists").is_none(), "istenmeyen tür dönmemeli");
    }

    #[test]
    fn sarki_suzme_buyuk_kucuk_harf_gozetmez() {
        let tracks = vec![json!({"title": "Şarkı Bir", "artist": "Ceza"}), json!({"title": "Başka", "artist": "SAGOPA"}), json!({"title": "Üçüncü", "artist": "x"})];
        assert_eq!(filter_tracks(tracks.clone(), "ceza").len(), 1);
        assert_eq!(filter_tracks(tracks.clone(), "sagopa").len(), 1);
        assert_eq!(filter_tracks(tracks.clone(), "  ").len(), 0);
        assert_eq!(filter_tracks(tracks, "yok").len(), 0);
    }

    #[test]
    fn hata_govdesi_spotify_bicimindedir() {
        assert_eq!(error_body(400, "x"), json!({"error": {"status": 400, "message": "x"}}));
    }
}
