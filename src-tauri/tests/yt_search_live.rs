//! Gerçek YouTube ile yerleşik arama; varsayılan olarak çalışmaz: `node scripts/test-rust.js --ignored`.
use neptune_lib::yt_search::{search_playlists_at, search_videos_at, DEFAULT_BASE};

fn run<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap().block_on(future)
}

#[test]
#[ignore = "ağ gerektirir"]
fn gercek_youtube_aramasi() {
    run(async {
        let started = std::time::Instant::now();
        let videos = search_videos_at(DEFAULT_BASE, "tarkan kuzu kuzu", 24).await.expect("arama başarısız");
        assert_eq!(videos.len(), 24, "ikinci sayfa da okunmalı");
        assert!(videos.iter().all(|v| v["id"].as_str().unwrap().len() == 11 && v["title"].as_str().is_some_and(|t| !t.is_empty())));
        assert!(videos.iter().any(|v| v["title"].as_str().unwrap().to_lowercase().contains("kuzu")));
        assert!(videos.iter().filter(|v| v["duration"].is_number()).count() >= videos.len() / 2);
        let first = started.elapsed();
        let again = search_videos_at(DEFAULT_BASE, "sezen aksu", 10).await.expect("ikinci arama başarısız");
        assert!(again.len() >= 8);
        let lists = search_playlists_at(DEFAULT_BASE, "tarkan", 10).await.expect("liste araması başarısız");
        assert!(!lists.is_empty());
        println!("{} video ({first:?}), ikinci arama {} video, {} liste; toplam {:?}", videos.len(), again.len(), lists.len(), started.elapsed());
        println!("ilk: {} | {} | {}", videos[0]["title"], videos[0]["channel"], videos[0]["duration"]);
    });
}
