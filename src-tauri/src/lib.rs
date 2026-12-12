#![recursion_limit = "512"]

pub mod ai_lyrics;
pub mod api_server;
pub mod auto_backup;
pub mod beatmap_cache;
pub mod core;
pub mod deezer;
pub mod covers;
pub mod dialogs;
pub mod discord_auth;
pub mod events;
pub mod file_drop;
pub mod game_detect;
pub mod gpu;
pub mod ipc;
pub mod library;
pub mod lyrics;
pub mod lyrics_quality;
pub mod maintenance;
pub mod migration;
pub mod misc;
pub mod ml;
pub mod ml_audio;
pub mod ml_worker;
pub mod net;
pub mod paths;
pub mod playlists;
pub mod plugins;
pub mod presence;
pub mod protocol;
pub mod recommendations;
pub mod records;
pub mod rhythm;
pub mod scrobble;
pub mod settings;
pub mod share_center;
pub mod spotify;
pub mod spotify_compat;
pub mod startup;
pub mod stats;
pub mod stems;
pub mod store;
pub mod stream_proxy;
pub mod thumbbar;
pub mod toolkit;
pub mod track_match;
pub mod util;
pub mod windows;
pub mod ytdlp;
pub mod ytdlp_update;
pub mod yt_search;

use serde_json::json;
use std::sync::LazyLock;
use std::time::Duration;
use tauri::{Emitter, Manager};
use util::J;

pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

static RUNTIME_STATUS: LazyLock<parking_lot::Mutex<J>> = LazyLock::new(|| parking_lot::Mutex::new(J::Null));

pub fn runtime_status() -> J {
    RUNTIME_STATUS.lock().clone()
}

async fn check_tool(path: std::path::PathBuf, args: &[&str]) -> anyhow::Result<String> {
    if !path.exists() {
        anyhow::bail!("Kurulum dosyası eksik: {}. Kurulumu yeniden çalıştırın.", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default());
    }
    let mut cmd = tokio::process::Command::new(&path);
    cmd.args(args);
    util::hide_console(&mut cmd);
    let out = tokio::time::timeout(Duration::from_secs(20), cmd.output()).await??;
    Ok(String::from_utf8_lossy(&out.stdout).trim().lines().next().unwrap_or("").to_string())
}

async fn ensure_runtime_dependencies() -> anyhow::Result<J> {
    // İlk yt-dlp çağrısı beklemesin diye ağ denetimi açılışta arka planda yapılır.
    tauri::async_runtime::spawn(async {
        net::youtube_needs_ipv4().await;
    });
    let (node, bundled_yt, ffmpeg) = tokio::join!(
        check_tool(paths::js_runtime(), &["--version"]),
        check_tool(paths::bundled_yt_dlp(), &["--version"]),
        check_tool(paths::ffmpeg(), &["-version"])
    );
    let bundled_version = bundled_yt.as_ref().ok().filter(|v| ytdlp_update::is_version_tag(v)).cloned();
    // Doğrulanmış daha yeni bir indirme varsa o kullanılır; uygulamayla gelen dosya bozuk olsa bile.
    let yt = match ytdlp_update::start(bundled_version).await {
        Some(downloaded) => downloaded,
        None => bundled_yt?,
    };
    let (node, _ffmpeg) = (node?, ffmpeg?);
    Ok(json!({"ok": true, "denoVersion": format!("Node {node}"), "ytDlpVersion": yt, "updateWarning": null}))
}

fn after_window_created(app: tauri::AppHandle) {
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(Duration::from_secs(5)).await;
        core::cache_existing_covers().await;
    });
    tauri::async_runtime::spawn(ipc::migrate_existing_background_video());
    tauri::async_runtime::spawn(async {
        if maintenance::sync_optional_media().await {
            events::main_empty("library:changed");
        }
    });
    misc::capture_guard::start();
    if let Some(dir) = records::WATCH_STORE.lock().get("directory").and_then(J::as_str).map(str::to_string) {
        if let Err(e) = misc::watched_folder::start(&dir) {
            core::report_app_error("Klasör izleme", &e.to_string());
        }
    }
    tauri::async_runtime::spawn(core::adopt_existing_playlist_tracks());
    if let Err(e) = windows::create_tray(&app) {
        log::warn!("[tray] oluşturulamadı: {e}");
    }
    windows::sync_lyrics_overlay();
    let s = settings::get_all();
    if util::flag(&s, "discordRpc") {
        presence::connect();
    }
    if util::flag(&s, "mediaKeys") {
        windows::register_media_keys();
    }
    if s["startOnBoot"] != json!(false) {
        windows::apply_auto_start(true);
    }
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(Duration::from_millis(1200)).await;
        misc::backgrounds::sync_all().await;
    });
    misc::updater::start_timer();
    scrobble::start();
    auto_backup::start();
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(Duration::from_secs(4)).await;
        ml::maybe_prompt_model_preload().await;
    });
    let launch_args: Vec<String> = std::env::args().skip(1).collect();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_millis(2500)).await;
        core::handle_command_line_files(launch_args).await;
    });
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(Duration::from_secs(10)).await;
        let s = settings::get_all();
        if util::flag(&s, "libraryDoctorEnabled") && maintenance::should_run_weekly_scan(s.get("libraryDoctorLastScan").unwrap_or(&J::Null)) {
            let tracks = library::get_all();
            if let Ok(report) = tokio::task::spawn_blocking(move || maintenance::scan_library_health(&tracks)).await {
                settings::update(&json!({"libraryDoctorLastScan": util::now_ms()}));
                if report["issues"].as_array().map(|i| !i.is_empty()).unwrap_or(false) {
                    events::main("libraryDoctor:issuesFound", report);
                }
            }
        }
    });
    tauri::async_runtime::spawn(api_server::sync());
    tauri::async_runtime::spawn(async {
        loop {
            tokio::time::sleep(Duration::from_secs(30 * 60)).await;
            if records::OFFLINE_STORE.lock().get("autoRepair").map(util::truthy).unwrap_or(false) {
                core::repair_offline_archive().await;
            }
        }
    });
    tauri::async_runtime::spawn(async {
        // Açılışın ve ilk dakikaların yükünden sonra, tek seferlik.
        tokio::time::sleep(Duration::from_secs(180)).await;
        maintenance::recompress_legacy_track_videos_once().await;
    });
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(Duration::from_secs(20)).await;
        let _ = tokio::task::spawn_blocking(maintenance::clean_topic_artists_once).await;
        let _ = tokio::task::spawn_blocking(|| {
            let moved = stats::backfill_year_tracks_once();
            if moved > 0 {
                log::info!("[istatistik] {moved} şarkının eski dinleme süresi yıl özetine eklendi");
            }
        })
        .await;
    });
    tauri::async_runtime::spawn(async {
        loop {
            tokio::time::sleep(Duration::from_secs(60)).await;
            if maintenance::sync_optional_media().await {
                events::main_empty("library:changed");
            }
        }
    });
}

pub fn run() {
    // ML işçisi aynı dosyanın ayrı bir süreci olarak çalışır; model belleği kapanınca tamamen geri döner.
    if std::env::args().any(|a| a == ml::WORKER_FLAG) {
        // Uyarılar ana sürecin hata çıktısına düşer; GPU'dan CPU'ya dönüşler böylece görülebilir.
        init_logging();
        ml::worker_main();
        return;
    }
    init_logging();
    startup::init();
    startup::mark("süreç başladı");
    // Yakalanmayan hatalar Windows kutusu yerine Neptune hata ekranında gösterilir.
    std::panic::set_hook(Box::new(|info| {
        let message = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "Beklenmeyen bir hata oluştu.".to_string());
        let location = info.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default();
        log::error!("[panic] {message} {location}");
        dialogs::show_error_detail("Uygulama Hatası", &message, &location);
    }));
    let hidden = std::env::args().any(|a| a == "--hidden" || a == "--background");
    windows::set_start_hidden(hidden);
    let mut builder = tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .register_asynchronous_uri_scheme_protocol("tauri", protocol::handler)
        .invoke_handler(tauri::generate_handler![ipc::ipc_invoke, ipc::ipc_send]);
    if settings::get("preventMultipleInstances") != json!(false) {
        builder = builder.plugin(tauri_plugin_single_instance::init(|_app, argv, _cwd| {
            let hidden_launch = argv.iter().any(|a| a == "--hidden" || a == "--background");
            if !hidden_launch {
                windows::show_main();
            }
            tauri::async_runtime::spawn(core::handle_command_line_files(argv));
        }));
    }
    let app = builder
        .setup(move |app| {
            if let Ok(dir) = app.path().resource_dir() {
                paths::set_resource_dir(dir);
            }
            events::set_app(app.handle().clone());
            paths::ensure_app_dirs();
            startup::mark("dizinler hazır");
            misc::backup_stores(APP_VERSION);
            migration::prepare_local_storage_seed();
            if let Err(e) = plugins::ensure_default_plugins() {
                log::warn!("[plugins] Başlangıç eklentileri hazırlanamadı: {e}");
            }
            records::download_history::mark_interrupted();
            startup::mark("veri ve eklentiler hazır");
            if !hidden {
                windows::create_splash(app.handle());
                startup::mark("açılış ekranı istendi");
            }
            let handle = app.handle().clone();
            // Medya araçları denetimi (yt-dlp, node, ffmpeg çalıştırılır; yaklaşık 1,2 sn) pencere açılışını
            // beklemez; sonuç yalnızca tanılama ekranında kullanılır, hata ayrı bir iletişim kutusuyla bildirilir.
            tauri::async_runtime::spawn(async {
                let tools = ensure_runtime_dependencies().await;
                startup::mark("medya araçları denendi");
                match tools {
                    Ok(status) => *RUNTIME_STATUS.lock() = status,
                    Err(e) => {
                        *RUNTIME_STATUS.lock() = json!({"ok": false, "error": e.to_string()});
                        log::error!("[dependencies] hazırlama başarısız: {e}");
                        dialogs::show_error("Bağımlılık Hatası", &format!("Neptune Music için gereken medya araçları hazırlanamadı.\n{e}"));
                    }
                }
            });
            tauri::async_runtime::spawn(async move {
                let main_handle = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    if let Err(e) = windows::create_main_window(&main_handle) {
                        dialogs::show_error("Neptune Music", &format!("Pencere açılamadı: {e}"));
                        return;
                    }
                    startup::mark("ana pencere oluşturuldu");
                    after_window_created(main_handle);
                    startup::mark("arka plan görevleri başlatıldı");
                });
            });
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("Neptune Music başlatılamadı");
    app.run(|_, event| {
        if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
            // Son pencere kapansa da tepsi ile çalışmaya devam edilir; açık çıkış `code` ile gelir.
            if code.is_none() && !windows::is_quitting() {
                api.prevent_exit();
            }
        }
    });
}

pub(crate) fn init_logging() {
    struct StderrLogger;
    impl log::Log for StderrLogger {
        fn enabled(&self, m: &log::Metadata) -> bool {
            m.level() <= log::Level::Info
        }
        fn log(&self, r: &log::Record) {
            if self.enabled(r.metadata()) {
                eprintln!("[{}] {}", r.level(), r.args());
            }
        }
        fn flush(&self) {}
    }
    static LOGGER: StderrLogger = StderrLogger;
    let _ = log::set_logger(&LOGGER);
    log::set_max_level(log::LevelFilter::Info);
}

#[allow(dead_code)]
fn _emitter_in_scope<R: tauri::Runtime>(app: &tauri::AppHandle<R>) {
    let _ = app.emit("neptune-ready", ());
}
