//! Yedek geri yükleme kullanıcı verisini bozmamalıdır. Yol değişkenleri süreç geneli olduğu için
//! senaryolar tek testte sırayla çalışır.
use neptune_lib::toolkit::{build_backup, restore_backup, restore_backup_archive, write_backup_archive};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

const ORIGINAL: &str = r#"{"tracks":[{"id":"original"}]}"#;

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("neptune-backup-{name}-{}", uuid::Uuid::new_v4()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn use_dir(dir: &Path) {
    std::env::set_var("NEPTUNE_USER_DATA", dir);
    std::env::set_var("NEPTUNE_MUSIC_DIR", dir.join("music"));
}

fn replacement() -> Value {
    json!({"app": "neptune-music", "version": 3, "data": {"library": {"tracks": [{"id": "replacement"}]}, "playlists": {"playlists": []}}})
}

#[test]
fn yedek_senaryolari() {
    // Bozuk yedek hiçbir kayıt dosyasını değiştirmez.
    let dir = temp_dir("bozuk");
    use_dir(&dir);
    fs::write(dir.join("library.json"), ORIGINAL).unwrap();
    let broken = json!({"app": "neptune-music", "version": 3, "data": {"library": {"tracks": [{"id": "replacement"}]}, "playlists": {"playlists": "broken"}}});
    assert!(restore_backup(&broken).unwrap_err().to_string().contains("Geçersiz yedek"));
    assert_eq!(fs::read_to_string(dir.join("library.json")).unwrap(), ORIGINAL);
    assert!(!dir.join("playlists.json").exists());

    // Bozuk kütüphane sessizce eksik yedek oluşturmaz.
    fs::write(dir.join("library.json"), "{broken").unwrap();
    assert!(build_backup().unwrap_err().to_string().contains("okunamadı"));
    fs::remove_dir_all(&dir).unwrap();

    // İkinci kayıt dosyası yazılamazsa önceden yazılan kayıt geri alınır.
    let dir = temp_dir("geri-alma");
    use_dir(&dir);
    fs::write(dir.join("library.json"), ORIGINAL).unwrap();
    fs::create_dir(dir.join("playlists.json")).unwrap();
    assert!(restore_backup(&replacement()).is_err());
    assert_eq!(fs::read_to_string(dir.join("library.json")).unwrap(), ORIGINAL);
    fs::remove_dir_all(&dir).unwrap();

    // Başarılı geri yükleme kayıtları değiştirir.
    let dir = temp_dir("basarili");
    use_dir(&dir);
    fs::write(dir.join("library.json"), ORIGINAL).unwrap();
    restore_backup(&replacement()).unwrap();
    let restored: Value = serde_json::from_slice(&fs::read(dir.join("library.json")).unwrap()).unwrap();
    assert_eq!(restored["tracks"][0]["id"], "replacement");
    fs::remove_dir_all(&dir).unwrap();

    // Tam yedek medyayı arşivler ve farklı konuma güvenle geri yükler.
    let source = temp_dir("kaynak");
    let target = temp_dir("hedef");
    use_dir(&source);
    let media = source.join("song.opus");
    let archive = source.join("full-backup.zip");
    fs::write(&media, b"audio fixture").unwrap();
    fs::write(source.join("library.json"), json!({"tracks": [{"id": "track-1", "filePath": media.to_string_lossy()}]}).to_string()).unwrap();
    let result = write_backup_archive(&archive.to_string_lossy()).unwrap();
    assert_eq!(result["mediaCount"], 1);
    use_dir(&target);
    restore_backup_archive(&archive.to_string_lossy()).unwrap();
    let restored: Value = serde_json::from_slice(&fs::read(target.join("library.json")).unwrap()).unwrap();
    let restored_path = restored["tracks"][0]["filePath"].as_str().unwrap();
    assert_ne!(restored_path, media.to_string_lossy());
    assert_eq!(fs::read(restored_path).unwrap(), b"audio fixture");
    // Var olan arşivin üzerine yazılmaz.
    use_dir(&source);
    assert!(write_backup_archive(&archive.to_string_lossy()).is_err());
    fs::remove_dir_all(&source).unwrap();
    fs::remove_dir_all(&target).unwrap();
}
