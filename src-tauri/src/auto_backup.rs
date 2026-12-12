//! Zamanlanmış otomatik yedek. Kütüphane, çalma listeleri, ayarlar ve istatistikler (müzik dosyaları
//! olmadan) belirli aralıklarla tek bir ZIP olarak seçilen klasöre yazılır. Klasör OneDrive, Dropbox,
//! Google Drive gibi bir bulut eşitleme klasörü olabilir; eşitlemeyi o uygulama yapar.
//!
//! Bulut klasöründe duracağı için yedekten oturum bilgileri (Discord girişi, bot anahtarı, yerel API
//! anahtarı) çıkarılır; geri yüklenince bu girişlerin yeniden yapılması gerekir. Zip içindeki
//! `backup.json`, elle alınan yedekle aynı biçimdedir ve "Yedekten geri yükle" ile açılır.
use crate::store::Store;
use crate::util::{now_ms, text, J};
use anyhow::{anyhow, bail, Result};
use chrono::Local;
use parking_lot::Mutex;
use serde_json::json;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;
use std::time::Duration;

const PREFIX: &str = "neptune-otomatik-yedek-";
const SECRET_SETTINGS: [&str; 3] = ["discordBotToken", "discordAuth", "localApiToken"];

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("auto-backup", json!({"enabled": false, "intervalHours": 24, "directory": "", "keep": 7, "lastRun": 0, "lastPath": "", "lastError": null}))));
static RUNNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Yedek dosyası adı bu desene uyar mı? Temizlik yalnızca bu adlara dokunur.
pub fn is_backup_name(name: &str) -> bool {
    let Some(rest) = name.strip_prefix(PREFIX).and_then(|r| r.strip_suffix(".zip")) else { return false };
    // YYYY-MM-DD-HHMM
    let bytes = rest.as_bytes();
    rest.len() == 15 && bytes.iter().enumerate().all(|(i, b)| if matches!(i, 4 | 7 | 10) { *b == b'-' } else { b.is_ascii_digit() })
}

pub fn file_name_now() -> String {
    format!("{PREFIX}{}.zip", Local::now().format("%Y-%m-%d-%H%M"))
}

/// En yeni `keep` yedek kalır; kalanlar silinecekler olarak döner (ad sırası = zaman sırası).
pub fn stale_backups(names: &[String], keep: usize) -> Vec<String> {
    let mut backups: Vec<&String> = names.iter().filter(|n| is_backup_name(n)).collect();
    backups.sort();
    let excess = backups.len().saturating_sub(keep.max(1));
    backups.into_iter().take(excess).cloned().collect()
}

/// Ayarlardaki oturum bilgilerini çıkarır.
pub fn strip_secrets(backup: &mut J) {
    if let Some(settings) = backup.pointer_mut("/data/settings").and_then(J::as_object_mut) {
        for key in SECRET_SETTINGS {
            settings.remove(key);
        }
    }
}

fn effective_dir(configured: &str) -> PathBuf {
    if configured.trim().is_empty() {
        crate::paths::user_data().join("backups")
    } else {
        PathBuf::from(configured.trim())
    }
}

fn write_archive(target: &Path, backup: &J) -> Result<()> {
    let part = target.with_extension("zip.part");
    let _ = std::fs::remove_file(&part);
    let file = std::fs::OpenOptions::new().write(true).create_new(true).open(&part)?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));
    zip.start_file("backup.json", zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true))?;
    zip.write_all(serde_json::to_string(backup)?.as_bytes())?;
    zip.finish()?;
    // Eşitleme istemcileri yarım dosyayı yüklemesin diye ad son anda verilir.
    std::fs::rename(&part, target)?;
    Ok(())
}

fn prune(dir: &Path, keep: usize) -> usize {
    let names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).collect();
    let mut removed = 0;
    for name in stale_backups(&names, keep) {
        if std::fs::remove_file(dir.join(&name)).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// Yedeği hemen alır ve eski yedekleri temizler. Bir çalışma sürerken ikincisi başlamaz.
pub fn run_now() -> Result<J> {
    if RUNNING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        bail!("Yedekleme zaten sürüyor.");
    }
    struct Release;
    impl Drop for Release {
        fn drop(&mut self) {
            RUNNING.store(false, std::sync::atomic::Ordering::SeqCst);
        }
    }
    let _release = Release;
    let (directory, keep) = {
        let s = STORE.lock();
        (text(&s.all(), "directory").to_string(), s.get("keep").and_then(J::as_u64).unwrap_or(7) as usize)
    };
    // Aynı dakikada ikinci çağrı sessizce reddedilir; son çalışma kaydı bozulmaz.
    if effective_dir(&directory).join(file_name_now()).exists() {
        bail!("Bu dakika için yedek zaten alınmış.");
    }
    let result = (|| -> Result<J> {
        let dir = effective_dir(&directory);
        std::fs::create_dir_all(&dir).map_err(|e| anyhow!("Yedek klasörü açılamadı ({}): {e}", dir.display()))?;
        crate::stats::flush();
        let mut backup = crate::toolkit::build_backup()?;
        strip_secrets(&mut backup);
        backup["mediaIncluded"] = json!(0);
        let target = dir.join(file_name_now());
        write_archive(&target, &backup)?;
        let removed = prune(&dir, keep);
        Ok(json!({"path": target.to_string_lossy(), "removed": removed}))
    })();
    let mut s = STORE.lock();
    match &result {
        Ok(info) => {
            s.put("lastRun", json!(now_ms()));
            s.put("lastPath", info["path"].clone());
            s.set("lastError", J::Null);
        }
        Err(e) => {
            // Başarısızlıkta da saat ilerler; böylece her kontrolde yeniden denenip klasör doldurulmaz.
            s.put("lastRun", json!(now_ms()));
            s.set("lastError", json!(e.to_string()));
        }
    }
    result
}

fn due(s: &J, now: i64) -> bool {
    let hours = s.get("intervalHours").and_then(J::as_i64).unwrap_or(24).clamp(1, 720);
    s.get("enabled").and_then(J::as_bool).unwrap_or(false) && now - s.get("lastRun").and_then(J::as_i64).unwrap_or(0) >= hours * 3_600_000
}

/// Açılışta bir kez çağrılır: her 10 dakikada vadesi gelen yedeği alır.
pub fn start() {
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(Duration::from_secs(90)).await;
        loop {
            if due(&STORE.lock().all(), now_ms()) {
                match tokio::task::spawn_blocking(run_now).await {
                    Ok(Ok(info)) => log::info!("[yedek] otomatik yedek alındı: {}", info["path"]),
                    Ok(Err(e)) => log::warn!("[yedek] otomatik yedek alınamadı: {e}"),
                    Err(e) => log::warn!("[yedek] yedek görevi çöktü: {e}"),
                }
            }
            tokio::time::sleep(Duration::from_secs(600)).await;
        }
    });
}

pub fn status() -> J {
    let s = STORE.lock().all();
    let dir = effective_dir(text(&s, "directory"));
    json!({
        "enabled": s["enabled"], "intervalHours": s["intervalHours"], "keep": s["keep"], "directory": text(&s, "directory"),
        "effectiveDirectory": dir.to_string_lossy(), "lastRun": s["lastRun"], "lastPath": s["lastPath"], "lastError": s["lastError"],
        "running": RUNNING.load(std::sync::atomic::Ordering::SeqCst),
    })
}

pub async fn dispatch(channel: &str, args: &J) -> Result<J> {
    match channel {
        "autoBackup:getStatus" => Ok(status()),
        "autoBackup:set" => {
            let mut s = STORE.lock();
            if let Some(v) = args.get("enabled").and_then(J::as_bool) {
                s.put("enabled", json!(v));
            }
            if let Some(v) = args.get("intervalHours").and_then(J::as_i64) {
                if !(1..=720).contains(&v) {
                    bail!("Aralık 1-720 saat olmalı.");
                }
                s.put("intervalHours", json!(v));
            }
            if let Some(v) = args.get("keep").and_then(J::as_i64) {
                if !(1..=60).contains(&v) {
                    bail!("Saklanacak yedek sayısı 1-60 olmalı.");
                }
                s.put("keep", json!(v));
            }
            if let Some(v) = args.get("directory").and_then(J::as_str) {
                let v = v.trim();
                if !v.is_empty() && !Path::new(v).is_absolute() {
                    bail!("Klasör yolu tam yol olmalı.");
                }
                s.put("directory", json!(v));
            }
            s.commit();
            drop(s);
            Ok(status())
        }
        "autoBackup:pickDirectory" => {
            let Some(dir) = crate::dialogs::open_dir(Some("Yedek Klasörünü Seç")).await else { return Ok(J::Null) };
            STORE.lock().set("directory", json!(dir));
            Ok(status())
        }
        "autoBackup:runNow" => {
            let info = tokio::task::spawn_blocking(run_now).await??;
            let mut out = status();
            out["result"] = info;
            Ok(out)
        }
        other => bail!("Bilinmeyen işlem: {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yedek_adi_deseni_katidir() {
        assert!(is_backup_name("neptune-otomatik-yedek-2026-11-22-1530.zip"));
        assert!(!is_backup_name("neptune-otomatik-yedek-2026-11-22-1530.zip.part"));
        assert!(!is_backup_name("neptune-otomatik-yedek-ozel.zip"));
        assert!(!is_backup_name("belgelerim.zip"));
        assert!(!is_backup_name("neptune-music-yedek-2026-11-22.zip"));
        assert!(is_backup_name(&file_name_now()));
    }

    #[test]
    fn eski_yedekler_silinir_baskasinin_dosyalari_kalir() {
        let names: Vec<String> = ["neptune-otomatik-yedek-2026-01-01-0900.zip", "neptune-otomatik-yedek-2026-03-01-0900.zip", "neptune-otomatik-yedek-2026-02-01-0900.zip", "tatil-fotograflari.zip", "neptune-otomatik-yedek-2026-04-01-0900.zip"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(stale_backups(&names, 2), vec!["neptune-otomatik-yedek-2026-01-01-0900.zip", "neptune-otomatik-yedek-2026-02-01-0900.zip"]);
        assert!(stale_backups(&names, 10).is_empty());
        // En az bir yedek her zaman kalır.
        assert_eq!(stale_backups(&names, 0).len(), 3);
    }

    #[test]
    fn oturum_bilgileri_yedekten_cikarilir() {
        let mut backup = json!({"data": {"settings": {"discordBotToken": "x", "discordAuth": {"a": 1}, "localApiToken": "y", "language": "tr"}, "library": {"tracks": []}}});
        strip_secrets(&mut backup);
        assert_eq!(backup["data"]["settings"], json!({"language": "tr"}));
        assert!(backup["data"]["library"].is_object());
    }

    #[test]
    fn vade_hesabi() {
        let day = 24 * 3_600_000;
        assert!(!due(&json!({"enabled": false, "intervalHours": 24, "lastRun": 0}), 10 * day));
        assert!(due(&json!({"enabled": true, "intervalHours": 24, "lastRun": 0}), 10 * day));
        assert!(!due(&json!({"enabled": true, "intervalHours": 24, "lastRun": 9 * day + 1}), 10 * day));
        assert!(due(&json!({"enabled": true, "intervalHours": 24, "lastRun": 9 * day}), 10 * day));
    }

    #[test]
    fn arsiv_geri_yuklenebilir_biçimde_yazilir() {
        let dir = std::env::temp_dir().join(format!("neptune-auto-backup-{}", now_ms()));
        std::fs::create_dir_all(&dir).unwrap();
        let backup = json!({"app": "neptune-music", "version": 3, "createdAt": 1, "data": {"library": {"tracks": []}}});
        let target = dir.join(file_name_now());
        write_archive(&target, &backup).unwrap();
        assert!(target.exists());
        assert!(!dir.join(format!("{}.part", target.file_name().unwrap().to_string_lossy())).exists());
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&target).unwrap()).unwrap();
        let mut entry = zip.by_name("backup.json").unwrap();
        let mut body = String::new();
        std::io::Read::read_to_string(&mut entry, &mut body).unwrap();
        assert_eq!(serde_json::from_str::<J>(&body).unwrap(), backup);
        drop(entry);
        assert!(crate::toolkit::validate_backup(&backup).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
