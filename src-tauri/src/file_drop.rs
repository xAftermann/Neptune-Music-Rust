//! Dosya bırakma. WebView2'de HTML5 bırakma olayındaki `File` nesnesinin `path` alanı yoktur. Sayfa
//! (köprü betiği) bırakılan dosyaları `postMessageWithAdditionalObjects` ile ana sürece gönderir,
//! burada gerçek yollar çıkarılır ve `files:dropped` olayıyla arayüze iletilir. Sayfa içi sürükleme
//! (kuyruk sıralama gibi) dosya taşımadığı için etkilenmez.
use tauri::WebviewWindow;

/// Sayfanın gönderdiği ileti metni; köprü betiğindeki değerle aynı olmalıdır.
pub const MESSAGE: &str = "neptune:file-drop";
/// Tek bırakmada işlenecek en fazla dosya sayısı.
pub const MAX_FILES: usize = 500;

/// Yolları temizler: boş ve yinelenenleri atar, sayıyı sınırlar.
pub fn clean_paths(paths: Vec<String>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    paths.into_iter().map(|p| p.trim().to_string()).filter(|p| !p.is_empty() && seen.insert(p.to_lowercase())).take(MAX_FILES).collect()
}

pub fn attach(win: &WebviewWindow) {
    #[cfg(windows)]
    {
        use webview2_com::take_pwstr;
        use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2File, ICoreWebView2WebMessageReceivedEventArgs2};
        use webview2_com::WebMessageReceivedEventHandler;
        use windows_core::{Interface, PWSTR};
        let label = win.label().to_string();
        let _ = win.with_webview(move |webview| unsafe {
            let Ok(core) = webview.controller().CoreWebView2() else { return };
            let handler = WebMessageReceivedEventHandler::create(Box::new(move |_sender, args| {
                let Some(args) = args else { return Ok(()) };
                let mut message = PWSTR::null();
                if args.TryGetWebMessageAsString(&mut message).is_err() {
                    return Ok(());
                }
                if take_pwstr(message) != MESSAGE {
                    return Ok(());
                }
                let Ok(args2) = args.cast::<ICoreWebView2WebMessageReceivedEventArgs2>() else { return Ok(()) };
                let objects = args2.AdditionalObjects()?;
                let mut count = 0u32;
                objects.Count(&mut count)?;
                let mut paths = Vec::new();
                for index in 0..count.min(MAX_FILES as u32) {
                    let Ok(object) = objects.GetValueAtIndex(index) else { continue };
                    let Ok(file) = object.cast::<ICoreWebView2File>() else { continue };
                    let mut path = PWSTR::null();
                    if file.Path(&mut path).is_ok() {
                        paths.push(take_pwstr(path));
                    }
                }
                let paths = clean_paths(paths);
                if !paths.is_empty() {
                    crate::events::send_to(&label, "files:dropped", &serde_json::json!({"paths": paths}));
                }
                Ok(())
            }));
            let mut token = Default::default();
            let _ = core.add_WebMessageReceived(&handler, &mut token);
        });
    }
    #[cfg(not(windows))]
    let _ = win;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yollar_temizlenir_ve_sinirlanir() {
        let cleaned = clean_paths(vec![" C:\\Muzik\\a.mp3 ".into(), "".into(), "c:\\muzik\\A.MP3".into(), "D:\\b.flac".into()]);
        assert_eq!(cleaned, vec!["C:\\Muzik\\a.mp3".to_string(), "D:\\b.flac".to_string()]);
        let many: Vec<String> = (0..MAX_FILES + 50).map(|i| format!("C:\\m\\{i}.mp3")).collect();
        assert_eq!(clean_paths(many).len(), MAX_FILES);
        assert!(clean_paths(Vec::new()).is_empty());
    }
}
