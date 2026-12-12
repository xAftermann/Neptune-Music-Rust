//! Eklenti sistemi: manifest doğrulama, risk analizi, kurulum ve ayarlar.
use crate::dialogs::open_dir;
use crate::paths;
use crate::store::Store;
use crate::util::{merged, opt_text, path_string, truthy, J};
use anyhow::{bail, Result};
use parking_lot::Mutex;
use regex::Regex;
use serde_json::json;
use std::path::{Component, Path, PathBuf};
use std::sync::LazyLock;

const FORBIDDEN_EXT: [&str; 10] = [".exe", ".bat", ".cmd", ".vbs", ".ps1", ".sh", ".dll", ".bin", ".com", ".scr"];
const HIGH_RISK: [&str; 7] = ["security:override", "share:override", "share:intercept", "system:raw-access", "ipc:hijack", "eval:unsafe", "sandbox:bypass"];

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("plugins", json!({"enabledPlugins": {"silence-trimmer": true, "sandbox-escape-test": false}, "approvedHighRisk": {}, "pluginSettings": {}}))));

fn risk_patterns() -> &'static [(Regex, &'static str)] {
    static PATTERNS: LazyLock<Vec<(Regex, &'static str)>> = LazyLock::new(|| {
        [
            (r#"(?i)(?:window\.)?neptune(?:\.shareCenter|\[['"]shareCenter)|shareCenter:(?:generate|parse|import|format|export)"#, "Paylaşım Merkezi (Share Center) işlevlerine doğrudan müdahale veya manipülasyon girişimi."),
            (r#"(?i)(?:window\.)?neptune(?:\.mediaSandbox|\[['"]mediaSandbox)|mediaSandboxValidate|NeptuneMediaSandbox"#, "Uygulamanın çekirdek Medya Sandbox güvenlik protokolünü atlatma girişimi."),
            (r"(?i)powershell(?:\.exe)?|pwsh(?:\.exe)?|Invoke-Expression|-ExecutionPolicy\s+Bypass", "Windows PowerShell kabuğu üzerinden harici sistem komutu çalıştırma ve sandbox dışına çıkma girişimi."),
            (r"(?i)python3?(?:\.exe)?\s+-c|import\s+os,\s*sys|subprocess\.Popen", "Python yorumlayıcısı üzerinden alt süreç başlatma ve işletim sistemi belleğine erişim girişimi."),
            (r#"(?i)require\s*\(\s*['"](?:child_process|fs|os|net)['"]\s*\)|process\.binding|process\.dlopen|mainModule\.require"#, "Doğrudan Node.js sistem süreçlerine (child_process / fs / process.binding) ve yerel komut kabuğuna erişim girişimi."),
            (r"(?i)__proto__|prototype\s*\.\s*(?:share|media|security)", "Prototip kirlenmesi (prototype pollution) veya nesne prototipi manipülasyon girişimi."),
            (r"__TAURI|ipc_invoke|ipc_send|plugin:event", "Uygulamanın iç köprüsüne (Tauri IPC) doğrudan erişim girişimi."),
        ]
        .iter()
        .map(|(p, m)| (Regex::new(p).unwrap(), *m))
        .collect()
    });
    &PATTERNS
}

pub fn plugins_dir() -> PathBuf {
    let dir = std::env::var_os("NEPTUNE_PLUGINS_DIR").map(PathBuf::from).unwrap_or_else(|| paths::user_data().join("plugins"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Dosya yolunun göreli olduğunu ve eklenti klasörünün dışına taşmadığını doğrular.
pub fn assert_safe_plugin_path(value: &J, field: &str) -> Result<String> {
    let raw = value.as_str().unwrap_or("");
    let bytes = raw.as_bytes();
    let drive = bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':';
    if raw.trim().is_empty() || raw.contains('\0') || drive || Path::new(raw).is_absolute() || raw.starts_with(['/', '\\']) {
        bail!("Güvenlik engeli: \"{field}\" alanı eklenti klasörü içinde göreceli bir dosya yolu olmalıdır.");
    }
    let mut depth = 0i32;
    for part in Path::new(raw).components() {
        match part {
            Component::ParentDir => depth -= 1,
            Component::Normal(_) => depth += 1,
            _ => {}
        }
        if depth < 0 {
            bail!("Güvenlik engeli: \"{field}\" alanı eklenti klasörünün dışına çıkamaz.");
        }
    }
    Ok(raw.trim().to_string())
}

pub fn validate_manifest(manifest: &J) -> Result<J> {
    if !manifest.is_object() {
        bail!("Geçersiz eklenti: plugin.json nesnesi bulunamadı.");
    }
    let id = manifest.get("id").and_then(J::as_str).unwrap_or("");
    if !valid_id(id) {
        bail!("Geçersiz eklenti kimliği (ID): Yalnızca harf, rakam, alt çizgi ve tire kullanılabilir.");
    }
    let Some(name) = opt_text(manifest, "name") else { bail!("Geçersiz eklenti adı: \"name\" alanı zorunludur.") };
    let Some(version) = opt_text(manifest, "version") else { bail!("Geçersiz eklenti sürümü: \"version\" alanı zorunludur.") };
    let main = match manifest.get("main").filter(|m| truthy(m)) {
        Some(m) => assert_safe_plugin_path(m, "main")?,
        None => "index.js".to_string(),
    };
    let style = match manifest.get("style").filter(|m| truthy(m)) {
        Some(m) => Some(assert_safe_plugin_path(m, "style")?),
        None => None,
    };
    let author = manifest.get("author").and_then(J::as_str).map(str::trim).filter(|a| !a.is_empty());
    Ok(json!({
        "id": id.trim(), "name": name.trim(), "version": version.trim(),
        "description": manifest.get("description").filter(|d| truthy(d)).map(crate::records::js_string).unwrap_or_default().trim(),
        "author": author, "type": manifest.get("type").filter(|t| truthy(t)).cloned().unwrap_or(json!("script")), "main": main, "style": style,
        "permissions": manifest.get("permissions").filter(|p| p.is_array()).cloned().unwrap_or(json!([])),
        "settings": manifest.get("settings").filter(|s| s.is_object()).cloned().unwrap_or(J::Null),
    }))
}

pub fn analyze_security(manifest: &J, script: &str) -> (bool, Vec<String>) {
    let mut reasons = Vec::new();
    for perm in manifest.get("permissions").and_then(J::as_array).into_iter().flatten() {
        let text = crate::records::js_string(perm);
        if HIGH_RISK.contains(&text.to_lowercase().as_str()) {
            reasons.push(format!("Yüksek riskli ayrıcalık talebi: \"{text}\" (güvenlik protokolleri veya paylaşım sistemi aşımı)."));
        }
    }
    if !script.trim().is_empty() {
        reasons.extend(risk_patterns().iter().filter(|(p, _)| p.is_match(script)).map(|(_, m)| m.to_string()));
    }
    (!reasons.is_empty(), reasons)
}

fn verify_no_dangerous_files(dir: &Path) -> Result<()> {
    for entry in std::fs::read_dir(dir)?.flatten() {
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            verify_no_dangerous_files(&path)?;
        } else {
            let name = entry.file_name().to_string_lossy().to_string();
            if FORBIDDEN_EXT.contains(&crate::util::ext_of(&name).to_lowercase().as_str()) {
                bail!("Güvenlik engeli: Eklenti içerisinde çalıştırılabilir \"{name}\" dosyası tespit edildi.");
            }
        }
    }
    Ok(())
}

fn copy_folder(source: &Path, target: &Path) -> Result<()> {
    std::fs::create_dir_all(target)?;
    for entry in std::fs::read_dir(source)?.flatten() {
        let dest = target.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_folder(&entry.path(), &dest)?;
        } else {
            std::fs::copy(entry.path(), dest)?;
        }
    }
    Ok(())
}

fn section_get(section: &str, id: &str) -> Option<J> {
    STORE.lock().get(section).and_then(|s| s.get(id)).cloned()
}

fn section_put(store: &mut Store, section: &str, id: &str, value: Option<J>) {
    let mut map = store.get_or_null(section);
    if !map.is_object() {
        map = json!({});
    }
    let object = map.as_object_mut().unwrap();
    match value {
        Some(v) => {
            object.insert(id.to_string(), v);
        }
        None => {
            object.remove(id);
        }
    }
    store.put(section, map);
}

pub fn set_state(id: &str, enabled: Option<bool>, approved: Option<bool>) {
    let mut store = STORE.lock();
    if let Some(v) = enabled {
        section_put(&mut store, "enabledPlugins", id, Some(json!(v)));
    }
    if let Some(v) = approved {
        section_put(&mut store, "approvedHighRisk", id, Some(json!(v)));
    }
    store.commit();
}

fn is_approved(id: &str) -> bool {
    section_get("approvedHighRisk", id).map(|v| truthy(&v)).unwrap_or(false)
}

pub fn get_settings(id: &str) -> J {
    if id.is_empty() {
        return json!({});
    }
    let mut out = serde_json::Map::new();
    if valid_id(id) {
        if let Ok(text) = std::fs::read_to_string(plugins_dir().join(id).join("plugin.json")) {
            if let Ok(manifest) = serde_json::from_str::<J>(&text) {
                for (key, value) in manifest.get("settings").and_then(J::as_object).into_iter().flatten() {
                    if let Some(default) = value.get("default") {
                        out.insert(key.clone(), default.clone());
                    }
                }
            }
        }
    }
    let mut result = J::Object(out);
    crate::util::assign(&mut result, &section_get("pluginSettings", id).unwrap_or(J::Null));
    result
}

fn set_settings(id: &str, values: &J) -> J {
    if id.is_empty() {
        return json!({});
    }
    let updated = merged(&get_settings(id), values);
    let mut store = STORE.lock();
    section_put(&mut store, "pluginSettings", id, Some(updated.clone()));
    store.commit();
    updated
}

fn cleanup_legacy(dir: &Path) {
    let mut store = STORE.lock();
    for id in ["bpm-counter", "neon-visualizer"] {
        let legacy = dir.join(id);
        if legacy.exists() {
            let _ = std::fs::remove_dir_all(legacy);
        }
        for section in ["enabledPlugins", "approvedHighRisk", "pluginSettings"] {
            if store.get(section).and_then(|s| s.get(id)).is_some() {
                section_put(&mut store, section, id, None);
                store.commit();
            }
        }
    }
}

fn read_optional(root: &Path, file: Option<&str>) -> String {
    file.and_then(|f| std::fs::read_to_string(root.join(f)).ok()).unwrap_or_default()
}

pub fn list_plugins() -> Vec<J> {
    let dir = plugins_dir();
    cleanup_legacy(&dir);
    let mut results = Vec::new();
    for entry in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if !entry.file_type().map(|k| k.is_dir()).unwrap_or(false) {
            continue;
        }
        let root = entry.path();
        let Ok(text) = std::fs::read_to_string(root.join("plugin.json")) else { continue };
        let parsed = serde_json::from_str::<J>(&text).map_err(anyhow::Error::from).and_then(|m| validate_manifest(&m));
        let manifest = match parsed {
            Ok(m) => m,
            Err(e) => {
                log::warn!("[plugins] Eklenti yüklenirken hata ({}): {e}", entry.file_name().to_string_lossy());
                continue;
            }
        };
        let id = crate::util::text(&manifest, "id").to_string();
        let script = read_optional(&root, manifest["main"].as_str());
        let style = read_optional(&root, manifest["style"].as_str());
        let (high_risk, reasons) = analyze_security(&manifest, &script);
        let approved = is_approved(&id);
        let stored = section_get("enabledPlugins", &id).map(|v| truthy(&v)).unwrap_or(!high_risk);
        let enabled = if high_risk && !approved { false } else { stored };
        results.push(merged(&manifest, &json!({"dirPath": root, "enabled": enabled, "isHighRisk": high_risk, "riskReasons": reasons, "isApproved": approved, "scriptContent": script, "styleContent": style, "currentSettings": get_settings(&id)})));
    }
    results
}

pub fn enabled_plugins() -> Vec<J> {
    list_plugins()
        .into_iter()
        .filter(|p| crate::util::flag(p, "enabled"))
        .filter(|p| !crate::util::flag(p, "isHighRisk") || crate::util::flag(p, "isApproved"))
        .map(|p| crate::util::pick(&p, &["id", "name", "version", "author", "description", "permissions", "settings", "currentSettings", "isHighRisk", "riskReasons", "isApproved", "scriptContent", "styleContent"]))
        .collect()
}

/// Betik gövdesini `script-src 'self'` altında `<script>` ile yüklenebilecek biçime sarar. `context` ve
/// `NeptunePluginAPI` genel kapsama konmaz; motor bu işlevi çağırırken parametre olarak verir.
/// Sarmalayıcı tek satırdadır, böylece hata iletilerindeki satır numaraları eklenti dosyasıyla eşleşir.
pub fn wrap_script(script: &str) -> String {
    format!("window.__neptunePluginRegister(function (context, NeptunePluginAPI) {{{script}\n}});\n")
}

/// Çalıştırılmasına izin verilen eklentinin sarılmış betiğini döndürür. Karar `enabled_plugins` ile aynıdır ve
/// dosya o anda yeniden okunup taranır: kapalı veya onaysız yüksek riskli bir eklenti bu yolla yüklenemez.
pub fn runnable_script(id: &str) -> Option<String> {
    if !valid_id(id) {
        return None;
    }
    enabled_plugins()
        .iter()
        .find(|p| crate::util::text(p, "id") == id)
        .and_then(|p| p.get("scriptContent"))
        .and_then(J::as_str)
        .filter(|script| !script.trim().is_empty())
        .map(wrap_script)
}

pub fn install_from_folder(source: &str) -> Result<J> {
    let root = Path::new(source);
    if source.is_empty() || !root.exists() {
        bail!("Belirtilen eklenti klasörü bulunamadı.");
    }
    let manifest_path = root.join("plugin.json");
    if !manifest_path.exists() {
        bail!("Eklenti kök dizininde geçerli bir \"plugin.json\" dosyası bulunmalıdır.");
    }
    let parsed: J = serde_json::from_str(&std::fs::read_to_string(&manifest_path)?).map_err(|_| anyhow::anyhow!("plugin.json dosyası geçerli bir JSON formatında değil."))?;
    let manifest = validate_manifest(&parsed)?;
    verify_no_dangerous_files(root)?;
    let script = read_optional(root, manifest["main"].as_str());
    let style = read_optional(root, manifest["style"].as_str());
    let (high_risk, reasons) = analyze_security(&manifest, &script);
    let id = crate::util::text(&manifest, "id").to_string();
    let target = plugins_dir().join(&id);
    if target.exists() {
        std::fs::remove_dir_all(&target)?;
    }
    copy_folder(root, &target)?;
    set_state(&id, Some(!high_risk), Some(false));
    Ok(merged(&manifest, &json!({"dirPath": target, "enabled": !high_risk, "isHighRisk": high_risk, "riskReasons": reasons, "isApproved": false, "scriptContent": script, "styleContent": style, "currentSettings": get_settings(&id)})))
}

fn uninstall(id: &str) -> Result<()> {
    if !valid_id(id) {
        bail!("Geçersiz eklenti kimliği.");
    }
    let target = plugins_dir().join(id);
    if target.exists() {
        std::fs::remove_dir_all(target)?;
    }
    let mut store = STORE.lock();
    for section in ["enabledPlugins", "approvedHighRisk", "pluginSettings"] {
        section_put(&mut store, section, id, None);
    }
    store.commit();
    Ok(())
}

pub fn ensure_default_plugins() -> Result<()> {
    let dir = plugins_dir();
    cleanup_legacy(&dir);
    let write = |id: &str, files: [(&str, &str); 3]| -> Result<()> {
        let root = dir.join(id);
        std::fs::create_dir_all(&root)?;
        for (name, body) in files {
            std::fs::write(root.join(name), body)?;
        }
        Ok(())
    };
    write("silence-trimmer", [("plugin.json", include_str!("../templates/plugins/silence-trimmer/plugin.json")), ("style.css", include_str!("../templates/plugins/silence-trimmer/style.css")), ("index.js", include_str!("../templates/plugins/silence-trimmer/index.js"))])?;
    write("sandbox-escape-test", [("plugin.json", include_str!("../templates/plugins/sandbox-escape-test/plugin.json")), ("style.css", include_str!("../templates/plugins/sandbox-escape-test/style.css")), ("index.js", include_str!("../templates/plugins/sandbox-escape-test/index.js"))])?;
    let mut store = STORE.lock();
    let mut dirty = false;
    for (id, default) in [("silence-trimmer", true), ("sandbox-escape-test", false)] {
        if store.get("enabledPlugins").and_then(|s| s.get(id)).is_none() {
            section_put(&mut store, "enabledPlugins", id, Some(json!(default)));
            dirty = true;
        }
    }
    if dirty {
        store.commit();
    }
    Ok(())
}

pub async fn dispatch(channel: &str, arg: &J) -> Result<J> {
    let id = arg.as_str().unwrap_or("");
    match channel {
        "plugins:list" => Ok(list_plugins().into()),
        "plugins:getEnabled" => Ok(enabled_plugins().into()),
        "plugins:install" => {
            let source = match arg.as_str().filter(|s| !s.is_empty()) {
                Some(s) => s.to_string(),
                None => match open_dir(Some("Eklenti Klasörü Seçin")).await {
                    Some(s) => s,
                    None => return Ok(J::Null),
                },
            };
            install_from_folder(&source)
        }
        "plugins:uninstall" => {
            uninstall(id)?;
            Ok(json!(true))
        }
        "plugins:toggle" => {
            let pid = crate::util::text(arg, "id");
            if pid.is_empty() {
                return Ok(json!(false));
            }
            let next = arg.get("enabled").map(truthy).unwrap_or(false);
            set_state(pid, Some(next), if next { None } else { Some(false) });
            Ok(json!(next))
        }
        "plugins:approveHighRisk" | "plugins:rejectHighRisk" => {
            if id.is_empty() {
                return Ok(json!(false));
            }
            let approve = channel.ends_with("approveHighRisk");
            set_state(id, Some(approve), Some(approve));
            Ok(json!(true))
        }
        "plugins:getSettings" => Ok(get_settings(id)),
        "plugins:setSettings" => Ok(set_settings(crate::util::text(arg, "id"), arg.get("settings").unwrap_or(&J::Null))),
        "plugins:openFolder" => {
            let dir = plugins_dir();
            crate::windows::shell_execute(&path_string(&dir));
            Ok(json!(dir))
        }
        _ => bail!("Bilinmeyen eklenti işlemi."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_dogrulama() {
        let ok = validate_manifest(&json!({"id": "a-b_1", "name": "N", "version": "1", "permissions": ["x"]})).unwrap();
        assert_eq!(ok["main"], "index.js");
        assert_eq!(ok["type"], "script");
        assert!(ok["author"].is_null());
        assert!(validate_manifest(&json!({"id": "a b", "name": "N", "version": "1"})).is_err());
        assert!(validate_manifest(&json!({"id": "a", "version": "1"})).is_err());
        assert!(validate_manifest(&json!({"id": "a", "name": "N"})).is_err());
        assert!(validate_manifest(&json!([])).is_err());
    }

    #[test]
    fn dosya_yolu_klasor_disina_cikamaz() {
        assert!(assert_safe_plugin_path(&json!("alt/dosya.js"), "main").is_ok());
        for bad in ["../dis.js", "alt/../../dis.js", "C:\\x.js", "/etc/x", "\\x.js", "", "  "] {
            assert!(assert_safe_plugin_path(&json!(bad), "main").is_err(), "{bad}");
        }
    }

    #[test]
    fn risk_analizi() {
        let m = json!({"permissions": ["sandbox:bypass", "ui"]});
        let (risk, reasons) = analyze_security(&m, "");
        assert!(risk);
        assert_eq!(reasons.len(), 1);
        for script in ["window.neptune.shareCenterGenerateCode = x", "require('child_process')", "powershell -c x", "x.__proto__.y = 1", "python -c 1", "window.__TAURI_INTERNALS__.invoke('ipc_invoke')", "neptune.mediaSandboxValidate"] {
            assert!(analyze_security(&json!({}), script).0, "{script}");
        }
        assert!(!analyze_security(&json!({"permissions": ["playback"]}), "context.on('track:start', () => {});").0);
    }

    #[test]
    fn betik_sarmalayici_bicimi() {
        assert_eq!(wrap_script("return 1; // son satir"), "window.__neptunePluginRegister(function (context, NeptunePluginAPI) {return 1; // son satir\n});\n");
    }

    #[test]
    fn calistirilabilir_dosya_reddedilir() {
        let dir = std::env::temp_dir().join(format!("neptune-plugin-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(dir.join("alt")).unwrap();
        std::fs::write(dir.join("a.js"), "1").unwrap();
        assert!(verify_no_dangerous_files(&dir).is_ok());
        std::fs::write(dir.join("alt").join("kotu.EXE"), "1").unwrap();
        assert!(verify_no_dangerous_files(&dir).is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
