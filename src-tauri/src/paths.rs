//! Uygulama klasörleri. Veri klasörü eski sürümle aynıdır; böylece kütüphane,
//! ayarlar ve modeller kurulumdan sonra olduğu gibi kullanılmaya devam eder.
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static RESOURCE_DIR: OnceLock<PathBuf> = OnceLock::new();

pub fn set_resource_dir(path: PathBuf) {
    let _ = RESOURCE_DIR.set(path);
}

pub fn user_data() -> PathBuf {
    if let Some(dir) = std::env::var_os("NEPTUNE_USER_DATA") {
        return PathBuf::from(dir);
    }
    dirs::config_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("neptune-music")
}

pub fn music_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("NEPTUNE_MUSIC_DIR") {
        return PathBuf::from(dir);
    }
    dirs::audio_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join("Music")))
        .unwrap_or_else(std::env::temp_dir)
        .join("NeptuneMusic")
}

pub fn playlists_music_dir() -> PathBuf {
    music_dir().join("Playlists")
}

pub fn downloads_dir() -> PathBuf {
    dirs::download_dir().unwrap_or_else(std::env::temp_dir)
}

#[cfg(debug_assertions)]
fn project_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..")
}

fn join_all(base: &Path, parts: &[&str]) -> PathBuf {
    let mut path = base.to_path_buf();
    for part in parts {
        path.push(part);
    }
    path
}

/// Paket dosyasını bulur. AI yardımcı sürecinde Tauri başlamadığı için `RESOURCE_DIR` boştur;
/// Windows kurulumunda kaynaklar programın yanında olduğundan program klasörüne de bakılır.
fn locate(relative: &[&str], dev: &[&str]) -> PathBuf {
    let exe_dir = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf));
    for base in RESOURCE_DIR.get().cloned().into_iter().chain(exe_dir.clone()) {
        let candidate = join_all(&base, relative);
        if candidate.exists() {
            return candidate;
        }
    }
    #[cfg(debug_assertions)]
    {
        let _ = &exe_dir;
        join_all(&project_root(), dev)
    }
    // Sürüm paketi derleme makinesindeki yollara bağlı kalmaz.
    #[cfg(not(debug_assertions))]
    {
        let _ = dev;
        join_all(&exe_dir.unwrap_or_default(), relative)
    }
}

pub fn ffmpeg() -> PathBuf {
    if let Some(p) = std::env::var_os("NEPTUNE_FFMPEG") {
        return PathBuf::from(p);
    }
    locate(&["bin", "ffmpeg.exe"], &["node_modules", "ffmpeg-static", "ffmpeg.exe"])
}

/// Kullanılacak yt-dlp: ayar açıksa doğrulanmış daha yeni indirme, değilse uygulamayla gelen dosya.
pub fn yt_dlp() -> PathBuf {
    crate::ytdlp_update::active_path().unwrap_or_else(bundled_yt_dlp)
}

/// Kurulumla gelen yt-dlp; güncellemeler buna hiç dokunmaz.
pub fn bundled_yt_dlp() -> PathBuf {
    locate(&["bin", "yt-dlp.exe"], &["node_modules", "yt-dlp-exec", "bin", "yt-dlp.exe"])
}

pub fn vendor_dir() -> PathBuf {
    locate(&["vendor"], &["vendor"])
}

pub fn js_runtime() -> PathBuf {
    vendor_dir().join("node.exe")
}

pub fn onnxruntime_dir() -> PathBuf {
    locate(&["ort"], &["src-tauri", "resources", "ort"])
}

pub fn bundled_plugins() -> PathBuf {
    locate(&["plugins"], &["src-tauri", "resources", "plugins"])
}

pub fn ensure_app_dirs() {
    let _ = std::fs::create_dir_all(user_data());
    let _ = std::fs::create_dir_all(music_dir());
    let _ = std::fs::create_dir_all(playlists_music_dir());
}
