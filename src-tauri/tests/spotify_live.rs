//! Ağ gerektiren denemeler. Varsayılan olarak çalışmazlar:
//! `node scripts/test-rust.js --ignored` veya `cargo test --test spotify_live -- --ignored`.
use neptune_lib::spotify;

fn run<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap().block_on(future)
}

#[test]
#[ignore = "ağ gerektirir"]
fn herkese_acik_spotify_listesi_okunur() {
    // Spotify'ın herkese açık "Today's Top Hits" listesi.
    let playlist = run(spotify::get_playlist_tracks("https://open.spotify.com/playlist/37i9dQZF1DXcBWIGoYBM5M")).expect("liste okunamadı");
    let tracks = playlist["tracks"].as_array().expect("şarkı listesi yok");
    assert!(!tracks.is_empty(), "liste boş");
    assert!(tracks.iter().all(|t| t["title"].as_str().map(|s| !s.is_empty()).unwrap_or(false) && t["artist"].as_str().map(|s| !s.is_empty()).unwrap_or(false)));
    println!("Spotify listesi: {} ({} şarkı)", playlist["name"], tracks.len());
}

#[test]
#[ignore = "ağ gerektirir"]
fn herkese_acik_spotify_sarkisi_cozulur() {
    let track = run(spotify::resolve_track("https://open.spotify.com/track/4cOdK2wGLETKBW3PvgPWqT")).expect("şarkı okunamadı");
    assert!(!track["title"].as_str().unwrap_or("").is_empty());
    assert!(!track["artist"].as_str().unwrap_or("").is_empty());
    println!("Spotify şarkısı: {} - {}", track["artist"], track["title"]);
}
