//! Yerel dosya seçme pencereleri ve Neptune hata penceresi.
use crate::events;
use parking_lot::Mutex;
use rfd::AsyncFileDialog;
use serde_json::json;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

type Filters<'a> = &'a [(&'a str, &'a [&'a str])];

fn base(title: Option<&str>, filters: Filters<'_>) -> AsyncFileDialog {
    let mut dialog = AsyncFileDialog::new();
    if let Some(win) = events::window(events::MAIN) {
        dialog = dialog.set_parent(&win);
    }
    if let Some(title) = title {
        dialog = dialog.set_title(title);
    }
    for (name, ext) in filters {
        dialog = dialog.add_filter(*name, ext);
    }
    dialog
}

pub async fn open_file(title: Option<&str>, filters: Filters<'_>) -> Option<String> {
    base(title, filters).pick_file().await.map(|f| f.path().to_string_lossy().to_string())
}

pub async fn open_files(title: Option<&str>, filters: Filters<'_>) -> Vec<String> {
    base(title, filters).pick_files().await.unwrap_or_default().iter().map(|f| f.path().to_string_lossy().to_string()).collect()
}

pub async fn open_dir(title: Option<&str>) -> Option<String> {
    base(title, &[]).pick_folder().await.map(|f| f.path().to_string_lossy().to_string())
}

pub async fn save_file(title: Option<&str>, default_path: &str, filters: Filters<'_>) -> Option<String> {
    let mut dialog = base(title, filters);
    let path = Path::new(default_path);
    if let Some(dir) = path.parent().filter(|d| d.is_absolute()) {
        dialog = dialog.set_directory(dir);
    }
    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
        dialog = dialog.set_file_name(name);
    }
    dialog.save_file().await.map(|f| f.path().to_string_lossy().to_string())
}

/// Üç düğmeli soru penceresi; seçilen düğmenin metnini döndürür.
pub async fn ask(title: &str, message: &str, buttons: [&str; 3]) -> String {
    let result = rfd::AsyncMessageDialog::new()
        .set_title(title)
        .set_description(message)
        .set_buttons(rfd::MessageButtons::YesNoCancelCustom(buttons[0].to_string(), buttons[1].to_string(), buttons[2].to_string()))
        .show()
        .await;
    match result {
        rfd::MessageDialogResult::Custom(choice) => choice,
        _ => buttons[0].to_string(),
    }
}

// ---- Neptune hata penceresi ---------------------------------------------------------------------
const ERROR_TEMPLATE: &str = include_str!("../templates/error-dialog.html");
pub const ERROR_PAGE_PATH: &str = "/__error-dialog";
static ERROR_PAGE: Mutex<String> = Mutex::new(String::new());
static SHOWING_ERROR: AtomicBool = AtomicBool::new(false);

fn escape_html(value: &str) -> String {
    value.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&#039;")
}

pub fn render_error_page(title: &str, message: &str, detail: &str) -> String {
    let block = if detail.is_empty() {
        String::new()
    } else {
        format!("<details open>\n      <summary>Teknik Ayrıntıları Göster</summary>\n      <div class=\"detail-container\">\n        <pre id=\"detail-text\">{}</pre>\n      </div>\n    </details>", escape_html(detail))
    };
    ERROR_TEMPLATE.replace("{{TITLE}}", &escape_html(title)).replace("{{MESSAGE}}", &escape_html(message)).replace("{{DETAIL_BLOCK}}", &block)
}

pub fn error_page() -> String {
    ERROR_PAGE.lock().clone()
}

pub fn show_error(title: &str, message: &str) {
    show_error_detail(title, message, "");
}

/// Ana pencere görünürse arayüz içi modal, değilse çerçevesiz Neptune hata penceresi açar.
pub fn show_error_detail(title: &str, message: &str, detail: &str) {
    if SHOWING_ERROR.swap(true, Ordering::SeqCst) {
        return;
    }
    crate::core::report_app_error(title, message);
    let visible = events::window(events::MAIN).and_then(|w| w.is_visible().ok()).unwrap_or(false);
    if visible {
        events::main("app:custom-error-modal", json!({"title": title, "message": message, "detail": detail}));
    } else {
        *ERROR_PAGE.lock() = render_error_page(title, message, detail);
        crate::windows::open_error_window();
    }
    SHOWING_ERROR.store(false, Ordering::SeqCst);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hata_sayfasi_metni_kacirir() {
        let page = render_error_page("<b>Başlık</b>", "a & b", "");
        assert!(page.contains("&lt;b&gt;Başlık&lt;/b&gt;"));
        assert!(page.contains("a &amp; b"));
        assert!(!page.contains("detail-text\">"));
        assert!(!page.contains("{{"));
        let page = render_error_page("x", "y", "<script>z</script>");
        assert!(page.contains("id=\"detail-text\">&lt;script&gt;z&lt;/script&gt;"));
    }
}
