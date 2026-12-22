//! Pencereler, sistem tepsisi, medya tuşları, otomatik başlatma ve pencere örtüşme denetimi.
use crate::events::{self, MAIN, MINI, OVERLAY, SPLASH};
use crate::misc::capture_guard;
use crate::settings;
use crate::util::{js_round, J};
use parking_lot::Mutex;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::LazyLock;
use tauri::menu::{MenuBuilder, MenuItemBuilder, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent};

const BRIDGE_SHIM: &str = include_str!("../bridge/ipc-shim.js");
const BRIDGE_API: &str = include_str!("../bridge/neptune-api.js");
const BROWSER_ARGS: &str = "--autoplay-policy=no-user-gesture-required --disable-renderer-backgrounding --disable-background-timer-throttling --disable-backgrounding-occluded-windows --enable-gpu-rasterization --enable-zero-copy --ignore-gpu-blocklist --force_high_performance_gpu --disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection,CalculateNativeWinOcclusion";

static IS_QUITTING: AtomicBool = AtomicBool::new(false);
static START_HIDDEN: AtomicBool = AtomicBool::new(false);
/// Arayüz ilk karesini çizdi (ya da bekleme süresi doldu); ana pencere bundan önce hiçbir yoldan gösterilmez.
static MAIN_READY: AtomicBool = AtomicBool::new(false);
/// Arayüz hazır olmadan gelen "göster" istekleri (tepsi, ikinci örnek, yerel API) hazır olunca uygulanır.
static SHOW_AFTER_READY: AtomicBool = AtomicBool::new(false);
/// Sayfa yüklendikten sonra `window:ready` gelmezse pencere yine de gösterilir.
const READY_AFTER_LOAD: std::time::Duration = std::time::Duration::from_secs(4);
/// Sayfa hiç yüklenemese bile tepsiden açılan pencere boş kalmasın diye en uzun bekleme.
const READY_AFTER_CREATE: std::time::Duration = std::time::Duration::from_secs(20);
static LOCAL_STORAGE_SEED: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

pub fn set_start_hidden(hidden: bool) {
    START_HIDDEN.store(hidden, Ordering::SeqCst);
}

pub fn set_local_storage_seed(script: Option<String>) {
    *LOCAL_STORAGE_SEED.lock() = script;
}

fn bridge_script() -> String {
    let seed = LOCAL_STORAGE_SEED.lock().clone().unwrap_or_default();
    format!("(function(){{\n'use strict';\n{seed}\nif (window.neptune) return;\n{BRIDGE_SHIM}\n{BRIDGE_API}\n}})();")
}

fn browser_args() -> String {
    // NEPTUNE_BROWSER_ARGS: bellek ve başarım denemeleri için ek Chromium bayrakları.
    let extra = std::env::var("NEPTUNE_BROWSER_ARGS").ok().filter(|a| !a.trim().is_empty()).map(|a| format!(" {}", a.trim())).unwrap_or_default();
    match std::env::var("NEPTUNE_CDP_PORT") {
        Ok(port) => format!("{BROWSER_ARGS}{extra} --remote-debugging-port={port}"),
        Err(_) => format!("{BROWSER_ARGS}{extra}"),
    }
}

fn builder<'a>(app: &'a AppHandle, label: &'a str, page: &str) -> WebviewWindowBuilder<'a, tauri::Wry, AppHandle> {
    let mut window = WebviewWindowBuilder::new(app, label, WebviewUrl::App(page.into()))
        .title("Neptune Music")
        .decorations(false)
        .initialization_script(bridge_script())
        .additional_browser_args(&browser_args())
        .disable_drag_drop_handler();
    // Test çalıştırmaları kullanıcının WebView2 profiline dokunmaz.
    if std::env::var_os("NEPTUNE_USER_DATA").is_some() {
        window = window.data_directory(crate::paths::user_data().join("webview2-test"));
    }
    window
        .on_navigation(|url| {
            let local = url.host_str() == Some("tauri.localhost") || url.scheme() == "tauri" || url.scheme() == "about";
            if !local && matches!(url.scheme(), "http" | "https") {
                open_external(url.as_str());
            }
            local
        })
}

const ERROR_WINDOW: &str = "error-dialog";

pub fn open_error_window() {
    let Some(app) = events::app() else { return };
    if let Some(existing) = app.get_webview_window(ERROR_WINDOW) {
        let _ = existing.eval("location.reload()");
        let _ = existing.set_focus();
        return;
    }
    let result = builder(&app, ERROR_WINDOW, crate::dialogs::ERROR_PAGE_PATH.trim_start_matches('/'))
        .inner_size(580.0, 460.0)
        .center()
        .always_on_top(true)
        .on_navigation(|url| {
            if url.scheme() == "neptune-action" {
                match url.host_str() {
                    Some("restart") => relaunch(),
                    _ => {
                        if let Some(win) = events::app().and_then(|a| a.get_webview_window(ERROR_WINDOW)) {
                            let _ = win.close();
                        }
                    }
                }
                return false;
            }
            url.host_str() == Some("tauri.localhost") || url.scheme() == "tauri" || url.scheme() == "about"
        })
        .build();
    if let Err(e) = result {
        log::error!("Hata penceresi açılamadı: {e}");
    }
}

/// Arayüz süreci çökerse sayfayı yeniden yükler; aksi halde pencere boş kalırdı.
pub fn attach_crash_guard(win: &WebviewWindow) {
    #[cfg(windows)]
    {
        use webview2_com::Microsoft::Web::WebView2::Win32::{COREWEBVIEW2_COLOR, COREWEBVIEW2_PERMISSION_KIND, COREWEBVIEW2_PERMISSION_KIND_MICROPHONE, COREWEBVIEW2_PERMISSION_STATE_ALLOW, COREWEBVIEW2_PROCESS_FAILED_KIND, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED, COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE, ICoreWebView2Controller2};
        use webview2_com::{PermissionRequestedEventHandler, ProcessFailedEventHandler};
        use windows_core::Interface;
        let target = win.clone();
        let _ = win.with_webview(move |webview| unsafe {
            // WebView2 varsayılan arka planını saf siyah yaparak açılışta beyaz flaş ve beyaz ekran oluşmasını tamamen engeller
            if let Ok(controller2) = webview.controller().cast::<ICoreWebView2Controller2>() {
                let _ = controller2.SetDefaultBackgroundColor(COREWEBVIEW2_COLOR { A: 255, R: 0, G: 0, B: 0 });
            }
            let Ok(core) = webview.controller().CoreWebView2() else { return };
            disable_native_drag_regions(&core);
            let handler = ProcessFailedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
                args.ProcessFailedKind(&mut kind)?;
                if (kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE) && !is_quitting() {
                    log::warn!("[crash-guard] {} arayüz süreci çöktü, yeniden yükleniyor.", target.label());
                    let win = target.clone();
                    std::thread::spawn(move || {
                        std::thread::sleep(std::time::Duration::from_millis(400));
                        if let Ok(url) = win.url() {
                            let _ = win.navigate(url);
                        }
                    });
                }
                Ok(())
            }));
            let mut token = Default::default();
            let _ = core.add_ProcessFailed(&handler, &mut token);
            // Sesli komutlar için mikrofon izni; yalnızca uygulamanın kendi sayfaları yüklenebilir.
            let permissions = PermissionRequestedEventHandler::create(Box::new(|_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut kind = COREWEBVIEW2_PERMISSION_KIND::default();
                args.PermissionKind(&mut kind)?;
                if kind == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE {
                    args.SetState(COREWEBVIEW2_PERMISSION_STATE_ALLOW)?;
                }
                Ok(())
            }));
            let mut token = Default::default();
            let _ = core.add_PermissionRequested(&permissions, &mut token);
        });
    }
    #[cfg(not(windows))]
    let _ = win;
}

/// WebView2'nin `-webkit-app-region` desteğini kapatır. Wry bunu her pencerede açıyor; WebView2 de üst
/// çubuktaki sürükleme alanını düğmelerin çevresinden parçalayıp her parça için şeffaf bir alt pencere
/// açıyordu (yaklaşık 32 pencere). Bu pencereler tarayıcı penceresini saniyede yüzlerce kez yeniden
/// boyatıyor (WM_NCPAINT, WM_PAINT), tarayıcı ana iş parçacığının dörtte biri ile üçte biri arasını tüketiyor ve
/// küçültüp büyütürken takılmayı büyütüyordu. Sürükleme ve çift tıklayınca büyütme köprüdeki
/// (`ipc-shim.js`) fare işleyicisiyle yapılır.
#[cfg(windows)]
fn disable_native_drag_regions(core: &webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2) {
    use webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Settings9;
    use windows_core::Interface;
    unsafe {
        if let Ok(settings) = core.Settings().and_then(|s| s.cast::<ICoreWebView2Settings9>()) {
            if let Err(e) = settings.SetIsNonClientRegionSupportEnabled(false) {
                log::warn!("[pencere] yerel sürükleme alanları kapatılamadı: {e}");
            }
        }
    }
}

pub fn open_external(url: &str) {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return;
    }
    shell_execute(url);
}

/// Windows kabuğu üzerinden açar; komut satırı ayrıştırmasından geçmez.
pub fn shell_execute(target: &str) {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Shell::ShellExecuteW;
        use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
        let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
        let (verb, file) = (wide("open"), wide(target));
        unsafe {
            ShellExecuteW(std::ptr::null_mut(), verb.as_ptr(), file.as_ptr(), std::ptr::null(), std::ptr::null(), SW_SHOWNORMAL);
        }
    }
    #[cfg(not(windows))]
    let _ = target;
}

pub fn show_in_folder(path: &str) {
    let mut cmd = std::process::Command::new("explorer");
    cmd.arg("/select,").arg(path);
    let _ = cmd.spawn();
}

// ---- Ana pencere ------------------------------------------------------------------------
pub fn is_quitting() -> bool {
    IS_QUITTING.load(Ordering::SeqCst)
}

pub fn quit_app() {
    IS_QUITTING.store(true, Ordering::SeqCst);
    save_window_bounds();
    if let Some(app) = events::app() {
        before_quit();
        app.exit(0);
    }
}

fn before_quit() {
    crate::misc::watched_folder::stop();
    crate::presence::shutdown();
    crate::stats::flush();
    crate::ml::shutdown_worker();
    crate::stream_proxy::stop();
}

pub fn relaunch() {
    IS_QUITTING.store(true, Ordering::SeqCst);
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
    if let Some(app) = events::app() {
        before_quit();
        app.exit(0);
    }
}

pub fn save_window_bounds() {
    let Some(win) = events::window(MAIN) else { return };
    let Ok(scale) = win.scale_factor() else { return };
    if win.is_maximized().unwrap_or(false) {
        let mut prev = settings::get("windowBounds");
        if !prev.is_object() {
            prev = json!({});
        }
        prev["isMaximized"] = json!(true);
        settings::update(&json!({"windowBounds": prev}));
    } else if !win.is_minimized().unwrap_or(false) {
        if let (Ok(size), Ok(pos)) = (win.outer_size(), win.outer_position()) {
            let (size, pos) = (size.to_logical::<f64>(scale), pos.to_logical::<f64>(scale));
            settings::update(&json!({"windowBounds": {"width": size.width, "height": size.height, "x": pos.x, "y": pos.y, "isMaximized": false}}));
        }
    }
}

/// Açılış ekranı yalnızca arayüz bu süre içinde hazır olmazsa gösterilir; hızlı açılışta fazladan bir
/// pencere oluşturmak hem ana pencereyi geciktiriyor hem de ekranda yanıp sönüyordu.
const SPLASH_AFTER: std::time::Duration = std::time::Duration::from_millis(1200);

pub fn queue_splash(app: &AppHandle) {
    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(SPLASH_AFTER).await;
        let main = handle.clone();
        let _ = handle.run_on_main_thread(move || {
            // Hazır olma sinyali de pencere işlemlerini ana iş parçacığına bıraktığı için denetim burada yapılır.
            if !MAIN_READY.load(Ordering::SeqCst) {
                create_splash(&main);
                crate::startup::mark("açılış ekranı istendi");
                if MAIN_READY.load(Ordering::SeqCst) {
                    close_splash();
                }
            }
        });
    });
}

fn close_splash() {
    if let Some(splash) = events::window(SPLASH) {
        let _ = splash.destroy();
    }
}

fn create_splash(app: &AppHandle) {
    let result = builder(app, SPLASH, "splash.html").inner_size(360.0, 220.0).resizable(false).center().background_color(tauri::webview::Color(0, 0, 0, 255)).build();
    if let Err(e) = result {
        log::warn!("[splash] pencere açılamadı: {e}");
    }
}

fn bounds_visible(app: &AppHandle, x: f64, y: f64) -> bool {
    let Ok(monitors) = app.available_monitors() else { return false };
    monitors.iter().any(|m| {
        let scale = m.scale_factor();
        let pos = m.position().to_logical::<f64>(scale);
        let size = m.size().to_logical::<f64>(scale);
        x >= pos.x - 20.0 && y >= pos.y - 20.0 && x + 100.0 <= pos.x + size.width && y + 100.0 <= pos.y + size.height
    })
}

pub fn create_main_window(app: &AppHandle) -> tauri::Result<WebviewWindow> {
    let bounds = settings::get("windowBounds");
    let width = bounds.get("width").and_then(J::as_f64).filter(|w| *w >= 900.0).unwrap_or(1200.0);
    let height = bounds.get("height").and_then(J::as_f64).filter(|h| *h >= 600.0).unwrap_or(800.0);
    let mut b = builder(app, MAIN, "index.html").inner_size(width, height).min_inner_size(900.0, 600.0).visible(false).background_color(tauri::webview::Color(0, 0, 0, 255)).on_page_load(|_win, payload| {
        if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
            crate::startup::mark("arayüz yüklendi");
            // Pencereyi sayfa yüklenir yüklenmez değil, arayüz ilk karesini çizince (`window:ready`) göstermek
            // için beklenir; sinyal gelmezse bu zamanlayıcı pencereyi yine de açar.
            tauri::async_runtime::spawn(async {
                tokio::time::sleep(READY_AFTER_LOAD).await;
                main_ready();
            });
        }
    });
    if let (Some(x), Some(y)) = (bounds.get("x").and_then(J::as_f64), bounds.get("y").and_then(J::as_f64)) {
        if bounds_visible(app, x, y) {
            b = b.position(x, y);
        }
    }
    let win = b.build()?;
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(READY_AFTER_CREATE).await;
        main_ready();
    });
    attach_crash_guard(&win);
    crate::file_drop::attach(&win);
    crate::thumbbar::attach(&win);
    if crate::util::flag(&bounds, "isMaximized") {
        let _ = win.maximize();
    }
    if std::env::args().any(|a| a == "--dev" || a == "--devtools") || std::env::var("NEPTUNE_DEV").as_deref() == Ok("1") {
        win.open_devtools();
    }
    let _ = win.set_content_protected(capture_guard::is_hidden());
    let label_win = win.clone();
    let was_maximized = Mutex::new(win.is_maximized().unwrap_or(false));
    win.on_window_event(move |event| match event {
        WindowEvent::CloseRequested { api, .. } => {
            save_window_bounds();
            if !is_quitting() && settings::get("closeToTray") != json!(false) {
                if !settings::get_flag("legalDisclaimerAccepted") {
                    quit_app();
                    return;
                }
                api.prevent_close();
                hide_main();
            } else {
                quit_app();
            }
        }
        WindowEvent::Resized(_) | WindowEvent::Moved(_) => {
            let now = label_win.is_maximized().unwrap_or(false);
            let mut last = was_maximized.lock();
            if *last != now {
                *last = now;
                events::main("window:maximized", json!(now));
            }
            drop(last);
            // Görev çubuğundan simge durumuna küçültme ve geri açma da burada yakalanır.
            evaluate_occlusion();
            queue_save_bounds();
        }
        WindowEvent::Focused(true) => apply_occlusion(false, json!({"reason": "focus", "dormant": false})),
        WindowEvent::Focused(false) => evaluate_occlusion(),
        _ => {}
    });
    start_occlusion_timer();
    Ok(win)
}

static BOUNDS_TOKEN: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

fn queue_save_bounds() {
    let token = BOUNDS_TOKEN.fetch_add(1, Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        if BOUNDS_TOKEN.load(Ordering::SeqCst) == token {
            save_window_bounds();
        }
    });
}

/// Ana pencerenin ilk gösterimi. Arayüz ilk karesini çizince (`window:ready`) ya da bekleme süresi dolunca
/// bir kez çalışır. `--hidden` ile açıldıysa ve bu sırada kimse pencere istemediyse pencere hiç gösterilmez.
pub fn main_ready() {
    if MAIN_READY.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::startup::mark("arayüz hazır");
    close_splash();
    let requested = SHOW_AFTER_READY.swap(false, Ordering::SeqCst);
    if START_HIDDEN.load(Ordering::SeqCst) && !requested {
        return;
    }
    if let Some(win) = events::window(MAIN) {
        let _ = win.show();
    }
}

pub fn show_main() {
    if !MAIN_READY.load(Ordering::SeqCst) {
        // Arayüz henüz çizilmedi: şimdi gösterilen pencere boş görünürdü. İstek hazır olunca uygulanır.
        SHOW_AFTER_READY.store(true, Ordering::SeqCst);
        return;
    }
    if let Some(win) = events::window(MAIN) {
        if win.is_minimized().unwrap_or(false) {
            let _ = win.unminimize();
        }
        let _ = win.show();
        let _ = win.set_focus();
        evaluate_occlusion();
    }
}

pub fn hide_main() {
    if let Some(win) = events::window(MAIN) {
        let _ = win.hide();
        apply_occlusion(true, json!({"reason": "hide", "dormant": true}));
    }
}

pub fn window_action(action: &str) {
    let Some(win) = events::window(MAIN) else { return };
    match action {
        "show" | "focus" | "open" | "start" => show_main(),
        "hide" => hide_main(),
        "minimize" => {
            let _ = win.minimize();
        }
        _ => {}
    }
}

pub fn is_main_visible() -> bool {
    events::window(MAIN).and_then(|w| w.is_visible().ok()).unwrap_or(false)
}

pub fn main_minimize() {
    if let Some(win) = events::window(MAIN) {
        let _ = win.minimize();
        apply_occlusion(true, json!({"reason": "minimize", "dormant": true}));
    }
}

pub fn main_toggle_maximize() {
    if let Some(win) = events::window(MAIN) {
        if win.is_maximized().unwrap_or(false) {
            let _ = win.unmaximize();
        } else {
            let _ = win.maximize();
        }
    }
}

pub fn start_dragging(label: &str) {
    if let Some(win) = events::window(label) {
        let _ = win.start_dragging();
    }
}

// ---- Örtüşme denetimi --------------------------------------------------------------------
static OCCLUDED: AtomicBool = AtomicBool::new(false);
static OCCLUSION_TIMER: AtomicBool = AtomicBool::new(false);

/// Simge durumu ve tepsi her zaman uyku sayılır; "Akıllı Arka Plan GPU Tasarrufu" ayarı yalnızca
/// pencerenin başka uygulamaların arkasında kalmasını etkiler.
fn occlusion_state() -> J {
    let Some(win) = events::window(MAIN) else { return json!({"occluded": true, "dormant": true, "reason": "destroyed"}) };
    if native_minimized(&win).unwrap_or_else(|| win.is_minimized().unwrap_or(false)) {
        return json!({"occluded": true, "dormant": true, "reason": "minimized"});
    }
    if !win.is_visible().unwrap_or(true) {
        return json!({"occluded": true, "dormant": true, "reason": "hidden"});
    }
    // Öndeki başka bir uygulama ekranı kaplıyorsa (büyütülmüş ya da tam ekran; ör. oyun) pencere görünmez.
    // Ayardan bağımsız olarak arayüz hareketi durur; geri dönüş takılmasın diye bellek boşaltılmaz.
    if !win.is_focused().unwrap_or(false) && covered_by_foreground(&win) {
        return json!({"occluded": true, "dormant": true, "reason": COVERED});
    }
    if settings::get("backgroundGpuSaver") == json!(false) {
        return json!({"occluded": false, "dormant": false, "reason": "disabled_by_user"});
    }
    if win.is_focused().unwrap_or(false) {
        return json!({"occluded": false, "reason": "focused"});
    }
    // Yan ekran koruması: kullanıcı başka ekranda çalışırken Neptune görünür kalır.
    let monitors = win.available_monitors().map(|m| m.len()).unwrap_or(1);
    if monitors > 1 {
        if let (Ok(cursor), Ok(Some(current))) = (win.cursor_position(), win.current_monitor()) {
            if let Ok(Some(at_cursor)) = win.monitor_from_point(cursor.x, cursor.y) {
                if at_cursor.position() != current.position() {
                    return json!({"occluded": false, "reason": "secondary_screen_visible"});
                }
            }
        }
    }
    if win.is_maximized().unwrap_or(false) {
        return json!({"occluded": true, "reason": "maximized_behind_active_window"});
    }
    json!({"occluded": true, "reason": "windowed_behind_active_window"})
}

pub fn get_occlusion_state() -> J {
    occlusion_state()
}

const COVERED: &str = "covered";

fn rect_covers(outer: (i32, i32, i32, i32), inner: (i32, i32, i32, i32)) -> bool {
    outer.0 <= inner.0 && outer.1 <= inner.1 && outer.2 >= inner.2 && outer.3 >= inner.3
}

/// Öndeki pencere başka bir uygulamaya aitse ve Neptune'un bulunduğu ekranın çalışma alanını tümüyle
/// kaplıyorsa `true` döner.
fn covered_by_foreground(win: &WebviewWindow) -> bool {
    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::{HWND, RECT};
        use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
        use windows_sys::Win32::System::Threading::GetCurrentProcessId;
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowThreadProcessId, IsIconic, GWL_EXSTYLE, WS_EX_TRANSPARENT};
        let Ok(own) = win.hwnd() else { return false };
        let own = own.0 as HWND;
        unsafe {
            let front = GetForegroundWindow();
            if front.is_null() || front == own || IsIconic(front) != 0 {
                return false;
            }
            let mut pid = 0;
            GetWindowThreadProcessId(front, &mut pid);
            if pid == GetCurrentProcessId() {
                return false;
            }
            // Tıklama geçiren katmanlar (oyun içi göstergeler) ve masaüstü ekranı kaplasa da pencereyi gizlemez.
            if GetWindowLongW(front, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT != 0 {
                return false;
            }
            let mut class = [0u16; 64];
            let length = GetClassNameW(front, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
            if matches!(String::from_utf16_lossy(&class[..length]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd") {
                return false;
            }
            let mut rect: RECT = std::mem::zeroed();
            let mut monitor: MONITORINFO = std::mem::zeroed();
            monitor.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
            if GetWindowRect(front, &mut rect) == 0 || GetMonitorInfoW(MonitorFromWindow(own, MONITOR_DEFAULTTONEAREST), &mut monitor) == 0 {
                return false;
            }
            let work = monitor.rcWork;
            rect_covers((rect.left, rect.top, rect.right, rect.bottom), (work.left, work.top, work.right, work.bottom))
        }
    }
    #[cfg(not(windows))]
    {
        let _ = win;
        false
    }
}

fn apply_occlusion(occluded: bool, info: J) {
    let dormant = info.get("dormant").and_then(J::as_bool).unwrap_or(false);
    TRIM_ALLOWED.store(info.get("reason").and_then(J::as_str) != Some(COVERED), Ordering::SeqCst);
    let occlusion_changed = OCCLUDED.swap(occluded, Ordering::SeqCst) != occluded;
    let dormancy_changed = set_dormant(dormant);
    if !occlusion_changed && !dormancy_changed {
        return;
    }
    let mut changed = json!({"occluded": occluded, "dormant": dormant});
    crate::util::assign(&mut changed, &info);
    let mut visibility = json!({"hidden": occluded});
    crate::util::assign(&mut visibility, &changed);
    events::main("app:visibility-changed", visibility);
    events::main("app:occlusion-changed", changed);
}

// ---- Uyku: simge durumu ve tepsi ----------------------------------------------------------
static DORMANT: AtomicBool = AtomicBool::new(false);
static DORMANT_GENERATION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
static TRIM_ALLOWED: AtomicBool = AtomicBool::new(true);
const TRIM_DELAY: std::time::Duration = std::time::Duration::from_secs(4);
const TRIM_INTERVAL: std::time::Duration = std::time::Duration::from_secs(60);

pub fn is_dormant() -> bool {
    DORMANT.load(Ordering::SeqCst)
}

/// Durum değiştiyse `true` döner. Arayüz uyku olayıyla animasyon ve videolarını durdurur; kısa süre
/// sonra süreçlerin bellekleri boşaltılır. WebView2'nin görünürlük ve bellek seviyesi ayarlarına
/// bilerek dokunulmaz: tepside başlarken pencere işlemlerini kilitleyip arayüzü donduruyorlardı.
fn set_dormant(dormant: bool) -> bool {
    if DORMANT.swap(dormant, Ordering::SeqCst) == dormant {
        return false;
    }
    let generation = DORMANT_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    if dormant {
        tauri::async_runtime::spawn(async move {
            tokio::time::sleep(TRIM_DELAY).await;
            while DORMANT_GENERATION.load(Ordering::SeqCst) == generation && is_dormant() {
                if TRIM_ALLOWED.load(Ordering::SeqCst) {
                    let freed = tauri::async_runtime::spawn_blocking(trim_process_tree).await.unwrap_or(0);
                    log::info!("[bellek] uyku: {} MB çalışma kümesi boşaltıldı", freed / (1024 * 1024));
                }
                tokio::time::sleep(TRIM_INTERVAL).await;
            }
        });
    }
    true
}

/// Windows'un gerçek durumu; pencere kütüphanesinin önbellekteki bayrağı geri açmayı geç görebiliyor.
fn native_minimized(win: &WebviewWindow) -> Option<bool> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::IsIconic;
        let hwnd = win.hwnd().ok()?;
        Some(unsafe { IsIconic(hwnd.0 as _) } != 0)
    }
    #[cfg(not(windows))]
    {
        let _ = win;
        None
    }
}

/// Uygulamanın ve WebView2 süreçlerinin çalışma kümesini boşaltır. Sayfalar Windows'un sıkıştırılmış
/// belleğine ve bekleme listesine geçer, gerektiğinde diskten değil bellekten geri gelir.
/// Ses akışı kesilmesin diye ses hizmeti süreci atlanır. Boşaltılan toplam baytı döndürür.
pub fn trim_process_tree() -> u64 {
    #[cfg(windows)]
    {
        use std::collections::HashSet;
        use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
        use windows_sys::Win32::Foundation::CloseHandle;
        use windows_sys::Win32::System::Threading::{OpenProcess, SetProcessWorkingSetSize, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA};
        let Ok(me) = sysinfo::get_current_pid() else { return 0 };
        let mut sys = System::new();
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always).with_memory());
        let mut tree: HashSet<sysinfo::Pid> = HashSet::from([me]);
        loop {
            let before = tree.len();
            for (pid, process) in sys.processes() {
                if process.parent().is_some_and(|parent| tree.contains(&parent)) {
                    tree.insert(*pid);
                }
            }
            if tree.len() == before {
                break;
            }
        }
        let mut trimmed = Vec::new();
        for pid in tree {
            let Some(process) = sys.process(pid) else { continue };
            let cmd = process.cmd().iter().map(|a| a.to_string_lossy()).collect::<Vec<_>>().join(" ");
            if cmd.contains("AudioService") || cmd.contains(crate::ml::WORKER_FLAG) {
                continue;
            }
            unsafe {
                let handle = OpenProcess(PROCESS_SET_QUOTA | PROCESS_QUERY_LIMITED_INFORMATION, 0, pid.as_u32());
                if handle.is_null() {
                    continue;
                }
                SetProcessWorkingSetSize(handle, usize::MAX, usize::MAX);
                CloseHandle(handle);
            }
            trimmed.push((pid, process.memory()));
        }
        let pids: Vec<sysinfo::Pid> = trimmed.iter().map(|(pid, _)| *pid).collect();
        sys.refresh_processes_specifics(ProcessesToUpdate::Some(&pids), false, ProcessRefreshKind::nothing().with_memory());
        trimmed.iter().map(|(pid, before)| before.saturating_sub(sys.process(*pid).map(|p| p.memory()).unwrap_or(*before))).sum()
    }
    #[cfg(not(windows))]
    0
}

pub fn evaluate_occlusion() {
    let state = occlusion_state();
    let occluded = state["occluded"].as_bool().unwrap_or(false);
    apply_occlusion(occluded, state);
}

fn start_occlusion_timer() {
    if OCCLUSION_TIMER.swap(true, Ordering::SeqCst) {
        return;
    }
    tauri::async_runtime::spawn(async {
        loop {
            tokio::time::sleep(std::time::Duration::from_millis(1200)).await;
            crate::game_detect::evaluate();
            if let Some(win) = events::window(MAIN) {
                // Uykudayken her turda denetlenir: geri açılan pencere boş kalmamalı.
                if !win.is_focused().unwrap_or(true) || DORMANT.load(Ordering::SeqCst) {
                    evaluate_occlusion();
                }
            }
        }
    });
}

// ---- Mini oynatıcı ve söz katmanı ---------------------------------------------------------
fn send_now_playing(label: &str) {
    let info = crate::core::last_now_playing();
    if crate::util::truthy(&info) {
        events::send_to(label, "miniPlayer:update", &info);
    }
}

pub fn create_mini_player() {
    let Some(app) = events::app() else { return };
    if let Some(win) = events::window(MINI) {
        let _ = win.show();
        let _ = win.set_focus();
        send_now_playing(MINI);
        return;
    }
    let result = builder(app, MINI, "mini.html")
        .inner_size(320.0, 156.0)
        .resizable(false)
        .minimizable(false)
        .maximizable(false)
        .always_on_top(true)
        .transparent(true)
        .on_page_load(|_, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                send_now_playing(MINI);
            }
        })
        .build();
    match result {
        Ok(win) => {
            attach_crash_guard(&win);
            let _ = win.set_content_protected(capture_guard::is_hidden());
        }
        Err(e) => log::warn!("[mini] pencere açılamadı: {e}"),
    }
}

pub fn toggle_mini_player() -> bool {
    if let Some(win) = events::window(MINI) {
        if win.is_visible().unwrap_or(false) {
            let _ = win.destroy();
            return false;
        }
    }
    create_mini_player();
    true
}

pub fn close_mini_player() {
    if let Some(win) = events::window(MINI) {
        let _ = win.destroy();
    }
}

pub fn sync_lyrics_overlay() {
    let Some(app) = events::app() else { return };
    if !settings::get_flag("lyricsOverlayEnabled") {
        if let Some(win) = events::window(OVERLAY) {
            let _ = win.destroy();
        }
        return;
    }
    if events::window(OVERLAY).is_some() {
        return;
    }
    let result = builder(app, OVERLAY, "lyrics-overlay.html")
        .inner_size(500.0, 132.0)
        .position(14.0, 14.0)
        .transparent(true)
        .always_on_top(true)
        .skip_taskbar(true)
        .resizable(false)
        .focused(false)
        .shadow(false)
        .on_page_load(|_, payload| {
            if matches!(payload.event(), tauri::webview::PageLoadEvent::Finished) {
                send_now_playing(OVERLAY);
                events::send_to(OVERLAY, "lyricsOverlay:settings", &settings::get_all());
            }
        })
        .build();
    match result {
        Ok(win) => {
            attach_crash_guard(&win);
            let _ = win.set_ignore_cursor_events(true);
            let _ = win.set_content_protected(capture_guard::is_hidden());
        }
        Err(e) => log::warn!("[overlay] pencere açılamadı: {e}"),
    }
}

pub fn apply_capture_protection(hidden: bool) {
    for label in [MAIN, MINI, OVERLAY] {
        if let Some(win) = events::window(label) {
            if let Err(e) = win.set_content_protected(hidden) {
                log::warn!("[capture-guard] içerik koruması uygulanamadı: {e}");
            }
        }
    }
}

// ---- Tepsi ve medya tuşları ----------------------------------------------------------------
pub fn create_tray(app: &AppHandle) -> tauri::Result<()> {
    let show = MenuItemBuilder::with_id("show", "Göster").build(app)?;
    let play = MenuItemBuilder::with_id("playPause", "Oynat/Duraklat").build(app)?;
    let next = MenuItemBuilder::with_id("next", "Sonraki").build(app)?;
    let prev = MenuItemBuilder::with_id("prev", "Önceki").build(app)?;
    let quit = MenuItemBuilder::with_id("quit", "Çıkış").build(app)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let menu = MenuBuilder::new(app).items(&[&show, &play, &next, &prev, &separator, &quit]).build()?;
    let mut tray = TrayIconBuilder::with_id("main").tooltip("Neptune Music").menu(&menu).show_menu_on_left_click(false);
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.on_menu_event(|_, event| match event.id().as_ref() {
        "show" => show_main(),
        "playPause" => events::main_empty("tray:playPause"),
        "next" => events::main_empty("tray:next"),
        "prev" => events::main_empty("tray:prev"),
        "quit" => quit_app(),
        _ => {}
    })
    .on_tray_icon_event(|_, event| {
        if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
            if is_main_visible() {
                hide_main();
            } else {
                show_main();
            }
        }
    })
    .build(app)?;
    Ok(())
}

const MEDIA_KEYS: [(&str, &str); 3] = [("MediaPlayPause", "tray:playPause"), ("MediaTrackNext", "tray:next"), ("MediaTrackPrevious", "tray:prev")];

pub fn register_media_keys() {
    use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};
    let Some(app) = events::app() else { return };
    for (key, channel) in MEDIA_KEYS {
        let result = app.global_shortcut().on_shortcut(key, move |_, _, event| {
            if event.state() == ShortcutState::Pressed {
                events::main_empty(channel);
            }
        });
        if let Err(e) = result {
            log::warn!("[media-keys] {key} kaydedilemedi: {e}");
        }
    }
}

pub fn unregister_media_keys() {
    use tauri_plugin_global_shortcut::GlobalShortcutExt;
    let Some(app) = events::app() else { return };
    for (key, _) in MEDIA_KEYS {
        let _ = app.global_shortcut().unregister(key);
    }
}

// ---- Otomatik başlatma ---------------------------------------------------------------------
/// Geliştirme ve test çalıştırmaları gerçek başlangıç kaydını değiştirmez.
fn may_touch_system() -> bool {
    !cfg!(debug_assertions) && std::env::var_os("NEPTUNE_USER_DATA").is_none()
}

pub fn apply_auto_start(enable: bool) {
    if !may_touch_system() {
        return;
    }
    #[cfg(windows)]
    {
        use winreg::enums::{HKEY_CURRENT_USER, KEY_SET_VALUE};
        let hkcu = winreg::RegKey::predef(HKEY_CURRENT_USER);
        let Ok(run) = hkcu.open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\Run", KEY_SET_VALUE) else { return };
        if enable {
            if let Ok(exe) = std::env::current_exe() {
                let _ = run.set_value("com.neptune.music", &format!("\"{}\" --hidden", exe.display()));
            }
        } else {
            let _ = run.delete_value("com.neptune.music");
        }
    }
}

// ---- Görsel küçültme (nativeImage karşılığı) -------------------------------------------------
pub fn save_scaled_jpeg(source: &str, dest: &std::path::Path, max_w: u32, max_h: u32) -> anyhow::Result<bool> {
    let Ok(img) = image::open(source) else { return Ok(false) };
    let (w, h) = (img.width() as f64, img.height() as f64);
    let scale = (max_w as f64 / w).min(max_h as f64 / h).min(1.0);
    let out = if scale < 1.0 { img.resize_exact(js_round(w * scale) as u32, js_round(h * scale) as u32, image::imageops::FilterType::Triangle) } else { img };
    let mut bytes = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut bytes, 85).encode_image(&out.to_rgb8())?;
    std::fs::write(dest, bytes)?;
    Ok(true)
}

pub fn logical_size(width: f64, height: f64) -> LogicalSize<f64> {
    LogicalSize::new(width, height)
}

pub fn logical_position(x: f64, y: f64) -> LogicalPosition<f64> {
    LogicalPosition::new(x, y)
}

pub fn app_handle(win: &WebviewWindow) -> AppHandle {
    win.app_handle().clone()
}

#[cfg(test)]
mod tests {
    use super::rect_covers;

    const WORK: (i32, i32, i32, i32) = (0, 0, 1920, 1032);

    #[test]
    fn maximized_and_fullscreen_windows_cover_the_work_area() {
        assert!(rect_covers((-8, -8, 1928, 1040), WORK));
        assert!(rect_covers((0, 0, 1920, 1080), WORK));
    }

    #[test]
    fn smaller_or_other_monitor_windows_do_not_cover() {
        assert!(!rect_covers((100, 100, 1300, 900), WORK));
        assert!(!rect_covers((0, 0, 960, 1032), WORK));
        assert!(!rect_covers((1912, -8, 3848, 1040), WORK));
    }
}
