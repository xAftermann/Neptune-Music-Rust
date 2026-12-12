//! ListenBrainz ve Last.fm istemcileri, gerçek hizmetlere dokunmadan yerel bir sahte sunucuyla denenir.
use axum::{extract::State, http::HeaderMap, routing::post, Form, Json, Router};
use neptune_lib::scrobble::{lastfm_call, lastfm_login, lastfm_signature, listenbrainz_body, listenbrainz_submit, listenbrainz_validate, Track};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex};

#[derive(Default, Clone)]
struct Seen {
    lb: Arc<Mutex<Vec<(String, Value)>>>,
    lf: Arc<Mutex<Vec<HashMap<String, String>>>>,
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap().block_on(future)
}

fn track() -> Track {
    Track { id: "1".into(), title: "Şarkı Adı".into(), artist: "Sanatçı & Ortak".into(), album: "Albüm".into(), duration: 215.0 }
}

async fn serve(seen: Seen) -> String {
    let app = Router::new()
        .route(
            "/1/submit-listens",
            post(|State(s): State<Seen>, headers: HeaderMap, Json(body): Json<Value>| async move {
                let auth = headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
                if auth != "Token iyi-anahtar" {
                    return (axum::http::StatusCode::UNAUTHORIZED, Json(json!({"code": 401, "error": "Invalid authorization token."})));
                }
                s.lb.lock().unwrap().push((auth, body));
                (axum::http::StatusCode::OK, Json(json!({"status": "ok"})))
            }),
        )
        .route(
            "/1/validate-token",
            axum::routing::get(|headers: HeaderMap| async move {
                let auth = headers.get("authorization").and_then(|v| v.to_str().ok()).unwrap_or("");
                if auth == "Token iyi-anahtar" {
                    Json(json!({"valid": true, "user_name": "deneme_kullanici"}))
                } else {
                    Json(json!({"valid": false, "message": "Invalid token."}))
                }
            }),
        )
        .route(
            "/2.0/",
            post(|State(s): State<Seen>, Form(form): Form<HashMap<String, String>>| async move {
                // İmza, sunucu tarafında aynı gizli anahtarla yeniden hesaplanıp doğrulanır.
                let mut params: BTreeMap<String, String> = form.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                let sig = params.remove("api_sig").unwrap_or_default();
                let valid = sig == lastfm_signature(&params, "gizli");
                s.lf.lock().unwrap().push(form.clone());
                if !valid {
                    return Json(json!({"error": 13, "message": "Invalid method signature supplied"}));
                }
                match form.get("method").map(String::as_str) {
                    Some("auth.getMobileSession") => {
                        if form.get("password").map(String::as_str) == Some("dogru") {
                            Json(json!({"session": {"name": "kullanici", "key": "oturum-anahtari", "subscriber": 0}}))
                        } else {
                            Json(json!({"error": 4, "message": "Invalid authentication token supplied"}))
                        }
                    }
                    Some("track.scrobble") => Json(json!({"scrobbles": {"@attr": {"accepted": 1, "ignored": 0}}})),
                    Some("track.updateNowPlaying") => Json(json!({"nowplaying": {}})),
                    _ => Json(json!({"error": 3, "message": "Invalid Method"})),
                }
            }),
        )
        .with_state(seen);
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

#[test]
fn listenbrainz_dinleme_ve_simdi_caliyor_gonderir() {
    run(async {
        let seen = Seen::default();
        let base = serve(seen.clone()).await;
        listenbrainz_submit(&base, "iyi-anahtar", &listenbrainz_body(&track(), Some(1_700_000_000))).await.expect("dinleme gönderilemedi");
        listenbrainz_submit(&base, "iyi-anahtar", &listenbrainz_body(&track(), None)).await.expect("şimdi çalıyor gönderilemedi");
        let got = seen.lb.lock().unwrap().clone();
        assert_eq!(got.len(), 2);
        assert_eq!(got[0].1["listen_type"], "single");
        assert_eq!(got[0].1["payload"][0]["track_metadata"]["artist_name"], "Sanatçı & Ortak");
        assert_eq!(got[0].1["payload"][0]["listened_at"], 1_700_000_000);
        assert_eq!(got[1].1["listen_type"], "playing_now");
    });
}

#[test]
fn listenbrainz_gecersiz_anahtar_kalici_hata_sayilir() {
    run(async {
        let base = serve(Seen::default()).await;
        let err = listenbrainz_submit(&base, "kotu", &listenbrainz_body(&track(), Some(1))).await.unwrap_err();
        assert!(!err.retry, "geçersiz anahtarla yeniden denemek anlamsız");
        assert!(err.message.contains("401"), "{}", err.message);
    });
}

#[test]
fn listenbrainz_anahtar_dogrulanir() {
    run(async {
        let base = serve(Seen::default()).await;
        assert_eq!(listenbrainz_validate(&base, "iyi-anahtar").await.unwrap(), "deneme_kullanici");
        assert!(listenbrainz_validate(&base, "kotu").await.is_err());
    });
}

#[test]
fn listenbrainz_ulasilamayan_sunucu_yeniden_denenir() {
    run(async {
        // Dinlenmeyen bir kapı: bağlantı reddedilir, kayıt kuyrukta kalmalı.
        let err = listenbrainz_submit("http://127.0.0.1:9", "iyi-anahtar", &listenbrainz_body(&track(), Some(1))).await.unwrap_err();
        assert!(err.retry);
    });
}

#[test]
fn lastfm_oturum_ve_imzali_dinleme() {
    run(async {
        let seen = Seen::default();
        let base = format!("{}/2.0/", serve(seen.clone()).await);
        let (key, name) = lastfm_login(&base, "api-anahtari", "gizli", "kullanici", "dogru").await.expect("giriş başarısız");
        assert_eq!((key.as_str(), name.as_str()), ("oturum-anahtari", "kullanici"));
        // Yanlış parola kalıcı hatadır.
        assert!(lastfm_login(&base, "api-anahtari", "gizli", "kullanici", "yanlis").await.is_err());
        // Yanlış gizli anahtar imza hatası verir.
        assert!(lastfm_login(&base, "api-anahtari", "baska", "kullanici", "dogru").await.is_err());

        let mut p = BTreeMap::new();
        p.insert("method".to_string(), "track.scrobble".to_string());
        p.insert("artist[0]".to_string(), "Sanatçı & Ortak".to_string());
        p.insert("track[0]".to_string(), "Şarkı Adı".to_string());
        p.insert("timestamp[0]".to_string(), "1700000000".to_string());
        p.insert("api_key".to_string(), "api-anahtari".to_string());
        p.insert("sk".to_string(), key);
        let body = lastfm_call(&base, p, "gizli").await.expect("scrobble reddedildi");
        assert_eq!(body["scrobbles"]["@attr"]["accepted"], 1);
        let last = seen.lf.lock().unwrap().last().cloned().unwrap();
        assert_eq!(last["format"], "json");
        assert_eq!(last["artist[0]"], "Sanatçı & Ortak", "özel karakterler form kodlamasından sağ çıkmalı");
    });
}
