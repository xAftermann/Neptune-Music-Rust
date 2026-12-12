//! Rust'tan arayüze olay gönderimi ve küresel uygulama tutamacı.
use crate::util::J;
use serde::Serialize;
use std::sync::OnceLock;
use tauri::{AppHandle, Emitter, EventTarget, Manager, WebviewWindow};

pub const MAIN: &str = "main";
pub const SPLASH: &str = "splash";
pub const MINI: &str = "mini";
pub const OVERLAY: &str = "lyrics-overlay";

static APP: OnceLock<AppHandle> = OnceLock::new();

#[derive(Serialize, Clone)]
struct Message<'a> {
    channel: &'a str,
    data: &'a J,
}

pub fn set_app(app: AppHandle) {
    let _ = APP.set(app);
}

pub fn app() -> Option<&'static AppHandle> {
    APP.get()
}

pub fn window(label: &str) -> Option<WebviewWindow> {
    app().and_then(|a| a.get_webview_window(label))
}

pub fn send_to(label: &str, channel: &str, data: &J) {
    if let Some(app) = app() {
        if app.get_webview_window(label).is_some() {
            let _ = app.emit_to(EventTarget::webview_window(label), "neptune-ipc", Message { channel, data });
        }
    }
}

/// Ana pencereye `webContents.send` karşılığı.
pub fn main(channel: &str, data: J) {
    send_to(MAIN, channel, &data);
}

pub fn main_empty(channel: &str) {
    send_to(MAIN, channel, &J::Null);
}
