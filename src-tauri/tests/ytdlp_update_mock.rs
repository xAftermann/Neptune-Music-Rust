//! yt-dlp güncellemesi GitHub'a hiç gitmeden, yerel bir sahte yayın sunucusuyla denenir. Sunucu GitHub
//! gibi davranır: `/latest` sürüm sayfasına yönlendirir, dosya isteği başka bir adrese yönlendirilir.
use axum::extract::{Path as UrlPath, State};
use axum::http::{header, StatusCode};
use axum::response::IntoResponse;
use axum::routing::get;
use axum::Router;
use futures_util::future::BoxFuture;
use neptune_lib::ytdlp_update::{installed, read_meta, update_from, Outcome, ASSET};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const LATEST: &str = "2099.01.01";

#[derive(Clone)]
struct Release {
    base: Arc<Mutex<String>>,
    latest: String,
    exe: Vec<u8>,
    sums: String,
    exe_requests: Arc<AtomicUsize>,
}

fn release(exe: &[u8], sums_hash: Option<String>) -> Release {
    let hash = sums_hash.unwrap_or_else(|| hex::encode(Sha256::digest(exe)));
    Release {
        base: Arc::default(),
        latest: LATEST.into(),
        exe: exe.to_vec(),
        sums: format!("{}  yt-dlp_x86.exe\n{hash}  yt-dlp.exe\n{}  yt-dlp_linux\n", "1".repeat(64), "2".repeat(64)),
        exe_requests: Arc::default(),
    }
}

fn run<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap().block_on(future)
}

async fn serve(release: Release) -> (String, Release) {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}/releases", listener.local_addr().unwrap());
    *release.base.lock().unwrap() = base.clone();
    let app = Router::new()
        .route(
            "/releases/latest",
            get(|State(r): State<Release>| async move {
                let location = format!("{}/tag/{}", r.base.lock().unwrap(), r.latest);
                (StatusCode::FOUND, [(header::LOCATION, location)]).into_response()
            }),
        )
        .route(
            "/releases/download/{tag}/{file}",
            get(|State(r): State<Release>, UrlPath((tag, file)): UrlPath<(String, String)>| async move {
                if tag != r.latest {
                    return StatusCode::NOT_FOUND.into_response();
                }
                match file.as_str() {
                    "SHA2-256SUMS" => r.sums.clone().into_response(),
                    // GitHub dosyayı başka bir sunucuya yönlendirir; burada da öyle.
                    "yt-dlp.exe" => (StatusCode::FOUND, [(header::LOCATION, "/cdn/blob?token=x".to_string())]).into_response(),
                    _ => StatusCode::NOT_FOUND.into_response(),
                }
            }),
        )
        .route(
            "/cdn/blob",
            get(|State(r): State<Release>| async move {
                r.exe_requests.fetch_add(1, Ordering::SeqCst);
                r.exe.clone().into_response()
            }),
        )
        .with_state(release.clone());
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    (base, release)
}

/// Sahte yt-dlp dosyasının içeriği "fake yt-dlp <sürüm>" biçimindedir; sahte `--version` onu okur.
fn probe_reads_file(path: PathBuf) -> BoxFuture<'static, anyhow::Result<String>> {
    Box::pin(async move {
        let body = std::fs::read_to_string(&path)?;
        Ok::<String, anyhow::Error>(body.rsplit(' ').next().unwrap_or("").to_string())
    })
}

fn probe_fails(_: PathBuf) -> BoxFuture<'static, anyhow::Result<String>> {
    Box::pin(async { Err::<String, _>(anyhow::anyhow!("dosya çalışmadı")) })
}

fn no_op(_: &str) {}

fn temp_dir() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("neptune-ytdlp-mock-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn version_dirs(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| entries.flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect())
        .unwrap_or_default();
    names.sort();
    names
}

#[test]
fn yeni_surum_indirilir_dogrulanir_ve_kaydedilir() {
    run(async {
        let body: &[u8] = b"fake yt-dlp 2099.01.01";
        let (base, rel) = serve(release(body, None)).await;
        let dir = temp_dir();
        // Önceki yarım bir denemeden kalan dosya engel olmaz.
        std::fs::create_dir_all(dir.join(LATEST)).unwrap();
        std::fs::write(dir.join(LATEST).join("yt-dlp.exe.part"), b"yarim").unwrap();
        let outcome = update_from(&base, &dir, Some("2026.10.26"), probe_reads_file, no_op).await.expect("güncelleme başarısız");
        let path = dir.join(LATEST).join(ASSET);
        let expected = hex::encode(Sha256::digest(body));
        assert_eq!(outcome, Outcome::Updated { version: LATEST.into(), path: path.clone(), sha256: expected.clone() });
        assert_eq!(std::fs::read(&path).unwrap(), body);
        assert!(!dir.join(LATEST).join("yt-dlp.exe.part").exists());
        let meta = read_meta(&dir);
        assert_eq!(meta.version.as_deref(), Some(LATEST));
        assert_eq!(meta.sha256.as_deref(), Some(expected.as_str()));
        assert!(meta.last_check.is_some() && meta.installed_at.is_some());
        assert_eq!(installed(&dir), Some((LATEST.to_string(), path)));
        assert_eq!(rel.exe_requests.load(Ordering::SeqCst), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    });
}

#[test]
fn uygulamayla_gelen_surum_bilinmiyorsa_en_yenisi_indirilir() {
    run(async {
        let (base, rel) = serve(release(b"fake yt-dlp 2099.01.01", None)).await;
        let dir = temp_dir();
        let outcome = update_from(&format!("{base}/"), &dir, None, probe_reads_file, no_op).await.unwrap();
        assert!(matches!(outcome, Outcome::Updated { ref version, .. } if version == LATEST));
        assert_eq!(rel.exe_requests.load(Ordering::SeqCst), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    });
}

#[test]
fn guncelse_dosya_indirilmez() {
    run(async {
        let (base, rel) = serve(release(b"fake yt-dlp 2099.01.01", None)).await;
        let dir = temp_dir();
        for current in [LATEST, "2099.02.01"] {
            let outcome = update_from(&base, &dir, Some(current), probe_reads_file, no_op).await.unwrap();
            assert_eq!(outcome, Outcome::UpToDate { latest: LATEST.into() });
        }
        assert_eq!(rel.exe_requests.load(Ordering::SeqCst), 0);
        assert!(version_dirs(&dir).is_empty());
        let meta = read_meta(&dir);
        assert!(meta.last_check.is_some(), "başarılı denetim zamanı kaydedilir");
        assert_eq!(meta.version, None);
        std::fs::remove_dir_all(&dir).unwrap();
    });
}

#[test]
fn karma_tutmazsa_dosya_silinir() {
    run(async {
        let (base, rel) = serve(release(b"fake yt-dlp 2099.01.01", Some("f".repeat(64)))).await;
        let dir = temp_dir();
        let err = update_from(&base, &dir, Some("2026.10.26"), probe_reads_file, no_op).await.unwrap_err();
        assert_eq!(err.code, "hash");
        assert_eq!(rel.exe_requests.load(Ordering::SeqCst), 1);
        assert!(version_dirs(&dir).is_empty(), "yarım ya da bozuk dosya kalmaz");
        assert_eq!(installed(&dir), None);
        std::fs::remove_dir_all(&dir).unwrap();
    });
}

#[test]
fn yanlis_surum_bildiren_ya_da_calismayan_dosya_reddedilir() {
    run(async {
        let (base, _) = serve(release(b"fake yt-dlp 2026.01.01", None)).await;
        let dir = temp_dir();
        let err = update_from(&base, &dir, Some("2026.10.26"), probe_reads_file, no_op).await.unwrap_err();
        assert_eq!(err.code, "probe");
        assert!(err.detail.contains("2026.01.01"), "{}", err.detail);
        let err = update_from(&base, &dir, None, probe_fails, no_op).await.unwrap_err();
        assert_eq!(err.code, "probe");
        assert!(version_dirs(&dir).is_empty());
        assert_eq!(read_meta(&dir).version, None);
        std::fs::remove_dir_all(&dir).unwrap();
    });
}

#[test]
fn karma_listesinde_dosya_yoksa_indirilmez() {
    run(async {
        let mut rel = release(b"fake yt-dlp 2099.01.01", None);
        rel.sums = format!("{}  yt-dlp_x86.exe\n", "1".repeat(64));
        let (base, rel) = serve(rel).await;
        let dir = temp_dir();
        let err = update_from(&base, &dir, Some("2026.10.26"), probe_reads_file, no_op).await.unwrap_err();
        assert_eq!(err.code, "sums");
        assert_eq!(rel.exe_requests.load(Ordering::SeqCst), 0);
        std::fs::remove_dir_all(&dir).unwrap();
    });
}

#[test]
fn basarisiz_denemede_kullanilan_surum_korunur() {
    run(async {
        let dir = temp_dir();
        let mut older = release(b"fake yt-dlp 2098.01.01", None);
        older.latest = "2098.01.01".into();
        let (base, _) = serve(older).await;
        update_from(&base, &dir, Some("2026.10.26"), probe_reads_file, no_op).await.unwrap();
        // Sonraki yayının karması tutmaz: kullanılan sürüme dokunulmaz.
        let (base, _) = serve(release(b"fake yt-dlp 2099.01.01", Some("f".repeat(64)))).await;
        let err = update_from(&base, &dir, Some("2098.01.01"), probe_reads_file, no_op).await.unwrap_err();
        assert_eq!(err.code, "hash");
        assert_eq!(installed(&dir).map(|(v, _)| v).as_deref(), Some("2098.01.01"));
        assert_eq!(version_dirs(&dir), vec!["2098.01.01".to_string()]);
        std::fs::remove_dir_all(&dir).unwrap();
    });
}

#[test]
fn ulasilamayan_sunucu_ve_bozuk_yanitlar_hata_koduyla_doner() {
    run(async {
        let dir = temp_dir();
        // Dinlenmeyen bir kapı: bağlantı reddedilir.
        let err = update_from("http://127.0.0.1:9/releases", &dir, None, probe_reads_file, no_op).await.unwrap_err();
        assert_eq!(err.code, "network");
        let (base, _) = serve(release(b"x", None)).await;
        let err = update_from(&format!("{base}/yok"), &dir, None, probe_reads_file, no_op).await.unwrap_err();
        assert_eq!(err.code, "http");
        let mut odd = release(b"x", None);
        odd.latest = "nightly".into();
        let (base, _) = serve(odd).await;
        let err = update_from(&base, &dir, None, probe_reads_file, no_op).await.unwrap_err();
        assert_eq!(err.code, "tag");
        assert!(version_dirs(&dir).is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    });
}
