//! Yerleşik YouTube araması YouTube'a hiç gitmeden, yerel bir sahte sunucuyla denenir. Sunucu
//! YouTube gibi davranır: arama sayfası istemci ayarlarını ve ilk sonuçları verir, arama isteği
//! yalnızca güncel istemci sürümünü kabul eder. Sürüm değiştiğinde aramanın kendini toparladığı
//! da denenir.
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::{get, post};
use axum::{Json, Router};
use neptune_lib::yt_search::{search_playlists_at, search_videos_at, PLAYLIST_PARAMS, VIDEO_PARAMS};
use serde_json::{json, Value as J};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

fn fixture(name: &str) -> J {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/youtube").join(name);
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// İkinci sonuç sayfası: devam isteğine verilen yanıt biçiminde.
fn second_page() -> J {
    let items: Vec<J> = (0..4)
        .map(|i| {
            json!({"videoRenderer": {
                "videoId": format!("SAYFA2_{i:04}"),
                "title": {"runs": [{"text": format!("İkinci Sayfa {i}")}]},
                "ownerText": {"runs": [{"text": "Kanal"}]},
                "lengthText": {"simpleText": "3:00"},
                "thumbnail": {"thumbnails": [{"url": "https://i.ytimg.com/x.jpg"}]}
            }})
        })
        .collect();
    json!({"onResponseReceivedCommands": [{"appendContinuationItemsAction": {"continuationItems": [{"itemSectionRenderer": {"contents": items}}]}}]})
}

#[derive(Clone, Default)]
struct Yt {
    version: Arc<Mutex<String>>,
    page_requests: Arc<AtomicUsize>,
    api_requests: Arc<AtomicUsize>,
    rejected: Arc<AtomicUsize>,
    broken: Arc<AtomicBool>,
    last_body: Arc<Mutex<J>>,
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap().block_on(future)
}

async fn serve(yt: Yt) -> String {
    *yt.version.lock().unwrap() = "2.20990101.00.00".into();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let app = Router::new()
        .route(
            "/results",
            get(|State(yt): State<Yt>, Query(q): Query<HashMap<String, String>>| async move {
                yt.page_requests.fetch_add(1, Ordering::SeqCst);
                if yt.broken.load(Ordering::SeqCst) {
                    return "<html>bakımda</html>".to_string().into_response();
                }
                let data = if q.get("sp").map(String::as_str) == Some(PLAYLIST_PARAMS) { fixture("search-playlists.json") } else { fixture("search-videos.json") };
                let version = yt.version.lock().unwrap().clone();
                format!(r#"<html><script>ytcfg.set({{"INNERTUBE_CLIENT_VERSION":"{version}","VISITOR_DATA":"ziyaretci"}});</script><script>var ytInitialData = {data};</script></html>"#).into_response()
            }),
        )
        .route(
            "/youtubei/v1/search",
            post(|State(yt): State<Yt>, Json(body): Json<J>| async move {
                yt.api_requests.fetch_add(1, Ordering::SeqCst);
                *yt.last_body.lock().unwrap() = body.clone();
                if yt.broken.load(Ordering::SeqCst) {
                    return StatusCode::SERVICE_UNAVAILABLE.into_response();
                }
                if body["context"]["client"]["clientVersion"] != *yt.version.lock().unwrap() {
                    yt.rejected.fetch_add(1, Ordering::SeqCst);
                    return StatusCode::BAD_REQUEST.into_response();
                }
                if body["continuation"] == "sayfa-2" {
                    return Json(second_page()).into_response();
                }
                let data = if body["params"] == PLAYLIST_PARAMS { fixture("search-playlists.json") } else { fixture("search-videos.json") };
                Json(data).into_response()
            }),
        )
        .with_state(yt);
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    base
}

#[test]
fn ilk_arama_sayfadan_sonrakiler_dogrudan_istekle() {
    run(async {
        let yt = Yt::default();
        let base = serve(yt.clone()).await;

        // İlk arama: ayar yok, sayfa indirilir; 8 sonuç için ikinci sayfa da istenir.
        let found = search_videos_at(&base, "tarkan", 8).await.unwrap();
        assert_eq!(found.len(), 8);
        assert_eq!(found[0]["id"], "SCZgGVqVsbY");
        assert_eq!(found[6]["id"], "SAYFA2_0000");
        assert_eq!(yt.page_requests.load(Ordering::SeqCst), 1);
        assert_eq!(yt.api_requests.load(Ordering::SeqCst), 1, "yalnızca devam isteği");
        assert_eq!(yt.last_body.lock().unwrap()["context"]["client"]["visitorData"], "ziyaretci");

        // İkinci arama: kayıtlı ayarlarla doğrudan istek, sayfa yeniden indirilmez.
        let found = search_videos_at(&base, "sezen aksu", 5).await.unwrap();
        assert_eq!(found.len(), 5);
        assert_eq!(yt.page_requests.load(Ordering::SeqCst), 1);
        assert_eq!(yt.api_requests.load(Ordering::SeqCst), 2);
        let body = yt.last_body.lock().unwrap().clone();
        assert_eq!(body["query"], "sezen aksu");
        assert_eq!(body["params"], VIDEO_PARAMS);
    });
}

#[test]
fn youtube_surum_degistirince_arama_kendini_gunceller() {
    run(async {
        let yt = Yt::default();
        let base = serve(yt.clone()).await;
        search_videos_at(&base, "ilk", 3).await.unwrap();
        assert_eq!(yt.page_requests.load(Ordering::SeqCst), 1);

        // YouTube eski istemci sürümünü artık kabul etmiyor.
        *yt.version.lock().unwrap() = "2.21000101.00.00".into();
        let found = search_videos_at(&base, "ikinci", 3).await.unwrap();
        assert_eq!(found.len(), 3, "reddedilen istekten sonra sonuçlar sayfadan okunmalı");
        assert_eq!(yt.rejected.load(Ordering::SeqCst), 1);
        assert_eq!(yt.page_requests.load(Ordering::SeqCst), 2, "ayarlar sayfadan tazelenmeli");

        // Yeni sürüm kaydedildi: sonraki arama yine doğrudan istekle ve reddedilmeden yapılır.
        search_videos_at(&base, "üçüncü", 3).await.unwrap();
        assert_eq!(yt.page_requests.load(Ordering::SeqCst), 2);
        assert_eq!(yt.rejected.load(Ordering::SeqCst), 1);
        assert_eq!(yt.last_body.lock().unwrap()["context"]["client"]["clientVersion"], "2.21000101.00.00");
    });
}

#[test]
fn liste_aramasi() {
    run(async {
        let yt = Yt::default();
        let base = serve(yt.clone()).await;
        let lists = search_playlists_at(&base, "tarkan", 3).await.unwrap();
        assert_eq!(lists.len(), 3);
        assert_eq!(lists[0]["title"], "Tarkan - En iyiler");
        assert_eq!(lists[0]["trackCount"], 60);
        // Ayar kaydedildikten sonra liste araması da doğrudan istekle yapılır.
        search_playlists_at(&base, "sezen", 2).await.unwrap();
        assert_eq!(yt.page_requests.load(Ordering::SeqCst), 1);
        assert_eq!(yt.last_body.lock().unwrap()["params"], PLAYLIST_PARAMS);
    });
}

#[test]
fn youtube_bozuksa_hata_doner_ve_bos_sorgu_istek_yapmaz() {
    run(async {
        let yt = Yt::default();
        let base = serve(yt.clone()).await;
        assert!(search_videos_at(&base, "   ", 5).await.unwrap().is_empty());
        assert_eq!(yt.page_requests.load(Ordering::SeqCst) + yt.api_requests.load(Ordering::SeqCst), 0);

        yt.broken.store(true, Ordering::SeqCst);
        assert!(search_videos_at(&base, "tarkan", 5).await.is_err(), "çağıran yt-dlp'ye geçebilsin diye hata dönmeli");
    });
}
