//! Eklenti betiği ucu yalnızca çalışmasına izin verilen eklentileri sunmalıdır. Yol değişkenleri ve eklenti
//! kaydı süreç geneli olduğu için senaryolar tek testte sırayla çalışır.
use neptune_lib::plugins::{ensure_default_plugins, install_from_folder, set_state};
use neptune_lib::protocol::serve_plugin_script;
use serde_json::json;
use std::fs;
use std::path::Path;
use tauri::http::{header, StatusCode};

fn status(file: &str) -> StatusCode {
    serve_plugin_script(file).status()
}

fn write_plugin(root: &Path, id: &str, permissions: serde_json::Value, script: &str) -> String {
    let dir = root.join("kaynak").join(id);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("plugin.json"), json!({"id": id, "name": id, "version": "1", "permissions": permissions}).to_string()).unwrap();
    fs::write(dir.join("index.js"), script).unwrap();
    dir.to_string_lossy().to_string()
}

// `plugins::dispatch` burada kullanılmaz: dosya diyaloğu kodunu da bağladığı için manifestsiz test
// exe'si Windows'ta açılışta STATUS_ENTRYPOINT_NOT_FOUND ile düşer. Aşağıdakiler aynı durum geçişleridir.
fn toggle(id: &str, enabled: bool) {
    set_state(id, Some(enabled), if enabled { None } else { Some(false) });
}

fn approve(id: &str) {
    set_state(id, Some(true), Some(true));
}

#[test]
fn eklenti_betigi_senaryolari() {
    let root = std::env::temp_dir().join(format!("neptune-plugin-script-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&root).unwrap();
    std::env::set_var("NEPTUNE_USER_DATA", &root);
    std::env::set_var("NEPTUNE_PLUGINS_DIR", root.join("plugins"));

    // Varsayılan kurulumda Sessizlik Kesici sunulur, sızma testi eklentisi sunulmaz.
    ensure_default_plugins().unwrap();
    let trimmer = serve_plugin_script("silence-trimmer.js");
    assert_eq!(trimmer.status(), StatusCode::OK);
    assert_eq!(trimmer.headers().get(header::CONTENT_TYPE).unwrap(), "text/javascript; charset=utf-8");
    assert_eq!(trimmer.headers().get(header::CACHE_CONTROL).unwrap(), "no-store");
    assert_eq!(trimmer.headers().get(header::X_CONTENT_TYPE_OPTIONS).unwrap(), "nosniff");
    let body = String::from_utf8(trimmer.body().to_vec()).unwrap();
    assert!(body.starts_with("window.__neptunePluginRegister(function (context, NeptunePluginAPI) {"));
    assert!(body.contains("__neptuneSilenceTrimmerActive"));
    assert_eq!(status("sandbox-escape-test.js"), StatusCode::FORBIDDEN);

    // Depoda etkin görünse bile onaysız yüksek riskli eklenti sunulmaz; onay kalkınca erişim yine kapanır.
    toggle("sandbox-escape-test", true);
    assert_eq!(status("sandbox-escape-test.js"), StatusCode::FORBIDDEN);
    approve("sandbox-escape-test");
    assert_eq!(status("sandbox-escape-test.js"), StatusCode::OK);
    toggle("sandbox-escape-test", false);
    assert_eq!(status("sandbox-escape-test.js"), StatusCode::FORBIDDEN);
    toggle("sandbox-escape-test", true);
    assert_eq!(status("sandbox-escape-test.js"), StatusCode::FORBIDDEN);

    // Kapatılan eklenti sunulmaz, yeniden açılınca hemen sunulur.
    toggle("silence-trimmer", false);
    assert_eq!(status("silence-trimmer.js"), StatusCode::FORBIDDEN);
    toggle("silence-trimmer", true);
    assert_eq!(status("silence-trimmer.js"), StatusCode::OK);

    // Kurulumdan sonra diske yazılan riskli içerik, sunulmadan önceki taramada yakalanır.
    let source = write_plugin(&root, "degisen", json!([]), "context.showToast('merhaba');");
    install_from_folder(&source).unwrap();
    assert_eq!(status("degisen.js"), StatusCode::OK);
    fs::write(root.join("plugins").join("degisen").join("index.js"), "window.__TAURI_INTERNALS__.invoke('x');").unwrap();
    assert_eq!(status("degisen.js"), StatusCode::FORBIDDEN);

    // Betiği boş olan eklenti için çalıştırılacak bir şey yoktur.
    let source = write_plugin(&root, "bos", json!([]), "  \n");
    install_from_folder(&source).unwrap();
    assert_eq!(status("bos.js"), StatusCode::FORBIDDEN);

    // Geçersiz adlar klasör dışına çıkamaz, bilinmeyen eklentiler ve yanlış uzantılar reddedilir.
    for bad in ["../library.js", "..%2Flibrary.js", "a/b.js", "yok.js", "silence-trimmer", "silence-trimmer.json", ".js", ""] {
        assert_eq!(status(bad), StatusCode::FORBIDDEN, "{bad}");
    }

    fs::remove_dir_all(&root).unwrap();
}
