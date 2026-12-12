//! Ağ gerektiren Deezer denemeleri; varsayılan olarak çalışmazlar:
//! `node scripts/test-rust.js --ignored`.
use neptune_lib::deezer;

fn run<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap().block_on(future)
}

#[test]
#[ignore = "ağ gerektirir"]
fn herkese_acik_album_okunur() {
    // Daft Punk - Discovery.
    let list = run(deezer::get_playlist_tracks("https://www.deezer.com/en/album/302127")).expect("albüm okunamadı");
    let tracks = list["tracks"].as_array().unwrap();
    assert!(tracks.len() >= 10, "albüm şarkıları eksik: {}", tracks.len());
    assert!(tracks.iter().all(|t| !t["title"].as_str().unwrap_or("").is_empty() && !t["artist"].as_str().unwrap_or("").is_empty()));
    assert!(tracks.iter().any(|t| t["artist"].as_str().unwrap_or("").contains("Daft Punk")));
    assert!(tracks[0]["cover"].as_str().unwrap_or("").starts_with("http"), "albüm kapağı yedek olarak verilmeli");
    println!("Deezer albümü: {} ({} şarkı)", list["name"], tracks.len());
}

#[test]
#[ignore = "ağ gerektirir"]
fn herkese_acik_sarki_cozulur() {
    let track = run(deezer::resolve_track("https://www.deezer.com/track/3135556")).expect("şarkı okunamadı");
    assert!(!track["title"].as_str().unwrap_or("").is_empty());
    assert!(!track["artist"].as_str().unwrap_or("").is_empty());
    println!("Deezer şarkısı: {} - {}", track["artist"], track["title"]);
}

#[test]
#[ignore = "ağ gerektirir"]
fn herkese_acik_liste_sayfalanarak_okunur() {
    // Deezer'ın güncel liste sıralamasından ilk herkese açık liste.
    let chart: serde_json::Value = run(async { neptune_lib::net::client().get("https://api.deezer.com/chart").send().await.unwrap().json().await.unwrap() });
    let id = chart["playlists"]["data"][0]["id"].as_u64().expect("sıralamada liste yok");
    let list = run(deezer::get_playlist_tracks(&format!("https://www.deezer.com/tr/playlist/{id}"))).expect("liste okunamadı");
    let tracks = list["tracks"].as_array().unwrap();
    assert!(!tracks.is_empty());
    println!("Deezer listesi: {} ({} şarkı)", list["name"], tracks.len());
}

#[test]
#[ignore = "ağ gerektirir"]
fn olmayan_ve_sarki_baglantilari_anlasilir_hata_verir() {
    let missing = run(deezer::get_playlist_tracks("https://www.deezer.com/playlist/1")).unwrap_err().to_string();
    assert!(missing.contains("Deezer"), "{missing}");
    let track = run(deezer::get_playlist_tracks("https://www.deezer.com/track/3135556")).unwrap_err().to_string();
    assert!(track.contains("şarkısına"), "{track}");
}