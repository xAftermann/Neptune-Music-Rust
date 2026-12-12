//! Öndeki pencerenin oyun olup olmadığını anlar. Oyun Modu ayarı kapalıyken de arayüz bu bilgiyle
//! modu kendiliğinden açar ve Neptune'a dönülünce kapatır (`app:game-detected`).
//!
//! Oyun sayılanlar: Windows'un oyun olarak tanıdığı uygulamalar (Game Bar kaydı,
//! `HKCU\System\GameConfigStore\Children`; oyunda Win+G ile "Bunun bir oyun olduğunu hatırla"
//! seçilen uygulamalar da buraya eklenir), tam ekran Direct3D uygulamaları ve bulunduğu ekranı
//! tümüyle kaplayan, büyütülmüş olmayan (çerçevesiz tam ekran) pencereler. Büyütülmüş sıradan
//! pencereler oyun sayılmaz. Neptune öndeyken oyun yoktur.

use serde_json::{json, Value as J};
use std::sync::atomic::{AtomicBool, Ordering};

static ACTIVE: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    KnownGame,
    Fullscreen,
}

impl Reason {
    pub fn as_str(self) -> &'static str {
        match self {
            Reason::KnownGame => "windows_game",
            Reason::Fullscreen => "fullscreen",
        }
    }
}

/// Ölçümlerden karar verir.
pub fn classify(known_game: bool, d3d_fullscreen: bool, fills_monitor: bool) -> Option<Reason> {
    if known_game {
        Some(Reason::KnownGame)
    } else if d3d_fullscreen || fills_monitor {
        Some(Reason::Fullscreen)
    } else {
        None
    }
}

/// `outer` dikdörtgeni `inner` dikdörtgenini tümüyle kaplıyorsa `true` döner (sol, üst, sağ, alt).
pub fn covers(outer: (i32, i32, i32, i32), inner: (i32, i32, i32, i32)) -> bool {
    outer.0 <= inner.0 && outer.1 <= inner.1 && outer.2 >= inner.2 && outer.3 >= inner.3
}

/// Yolları karşılaştırılabilir biçime getirir: küçük harf, ters bölü, boşluksuz.
pub fn normalize_path(path: &str) -> String {
    path.trim().replace('/', "\\").to_lowercase()
}

pub fn is_active() -> bool {
    ACTIVE.load(Ordering::SeqCst)
}

/// Durum değiştiyse arayüze `app:game-detected` gönderir. Örtüşme zamanlayıcısından çağrılır.
pub fn evaluate() {
    let found = foreground_game();
    let active = found.is_some();
    if ACTIVE.swap(active, Ordering::SeqCst) == active {
        return;
    }
    let (reason, exe) = match &found {
        Some((reason, exe)) => (json!(reason.as_str()), json!(file_name(exe))),
        None => (J::Null, J::Null),
    };
    log::info!("[oyun] {} ({}, {})", if active { "algılandı" } else { "bitti" }, reason, exe);
    crate::events::main("app:game-detected", json!({"active": active, "reason": reason, "exe": exe}));
}

fn file_name(path: &str) -> String {
    path.rsplit(['\\', '/']).next().unwrap_or(path).to_string()
}

#[cfg(windows)]
mod known {
    use super::normalize_path;
    use parking_lot::Mutex;
    use std::collections::HashSet;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    const REFRESH: Duration = Duration::from_secs(300);
    static CACHE: Mutex<Option<(Instant, Arc<HashSet<String>>)>> = Mutex::new(None);

    fn read() -> HashSet<String> {
        use winreg::enums::HKEY_CURRENT_USER;
        use winreg::RegKey;
        let Ok(children) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("System\\GameConfigStore\\Children") else {
            return HashSet::new();
        };
        children
            .enum_keys()
            .flatten()
            .filter_map(|name| children.open_subkey(&name).ok())
            .filter_map(|key| key.get_value::<String, _>("MatchedExeFullPath").ok())
            .map(|path| normalize_path(&path))
            .filter(|path| !path.is_empty())
            .collect()
    }

    /// Kayıt beş dakikada bir yeniden okunur.
    pub fn contains(path: &str) -> bool {
        let games = {
            let mut cache = CACHE.lock();
            if cache.as_ref().is_none_or(|(at, _)| at.elapsed() > REFRESH) {
                *cache = Some((Instant::now(), Arc::new(read())));
            }
            cache.as_ref().map(|(_, games)| games.clone()).unwrap_or_default()
        };
        games.contains(&normalize_path(path))
    }
}

#[cfg(windows)]
fn process_path(pid: u32) -> Option<String> {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};
    unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if handle.is_null() {
            return None;
        }
        let mut buffer = [0u16; 1024];
        let mut size = buffer.len() as u32;
        let ok = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut size) != 0;
        CloseHandle(handle);
        ok.then(|| String::from_utf16_lossy(&buffer[..size as usize]))
    }
}

#[cfg(windows)]
fn foreground_game() -> Option<(Reason, String)> {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::Shell::{SHQueryUserNotificationState, QUNS_RUNNING_D3D_FULL_SCREEN};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsZoomed};
    unsafe {
        let front = GetForegroundWindow();
        if front.is_null() || IsIconic(front) != 0 {
            return None;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(front, &mut pid);
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        let mut class = [0u16; 64];
        let length = GetClassNameW(front, class.as_mut_ptr(), class.len() as i32).max(0) as usize;
        if matches!(String::from_utf16_lossy(&class[..length]).as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return None;
        }
        let exe = process_path(pid).unwrap_or_default();
        let known_game = !exe.is_empty() && known::contains(&exe);
        let mut state = 0;
        let d3d_fullscreen = SHQueryUserNotificationState(&mut state) >= 0 && state == QUNS_RUNNING_D3D_FULL_SCREEN;
        let mut rect: RECT = std::mem::zeroed();
        let mut monitor: MONITORINFO = std::mem::zeroed();
        monitor.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        let fills_monitor = IsZoomed(front) == 0
            && GetWindowRect(front, &mut rect) != 0
            && GetMonitorInfoW(MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST), &mut monitor) != 0
            && covers((rect.left, rect.top, rect.right, rect.bottom), (monitor.rcMonitor.left, monitor.rcMonitor.top, monitor.rcMonitor.right, monitor.rcMonitor.bottom));
        classify(known_game, d3d_fullscreen, fills_monitor).map(|reason| (reason, exe))
    }
}

#[cfg(not(windows))]
fn foreground_game() -> Option<(Reason, String)> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tanınan_oyun_ve_tam_ekran_oyun_sayılır() {
        assert_eq!(classify(true, false, false), Some(Reason::KnownGame));
        assert_eq!(classify(false, true, false), Some(Reason::Fullscreen));
        assert_eq!(classify(false, false, true), Some(Reason::Fullscreen));
        assert_eq!(classify(false, false, false), None);
    }

    #[test]
    fn büyütülmüş_pencere_ekranı_kaplamaz() {
        let monitor = (0, 0, 1920, 1080);
        // Büyütülmüş pencere görev çubuğunu açıkta bırakır.
        assert!(!covers((-8, -8, 1928, 1048), monitor));
        assert!(covers((0, 0, 1920, 1080), monitor));
        assert!(!covers((1920, 0, 3840, 1080), monitor));
    }

    #[test]
    fn yollar_büyük_küçük_harf_ve_bölü_farkı_gözetmeden_eşleşir() {
        assert_eq!(normalize_path(" C:/Games/CS2/cs2.EXE "), "c:\\games\\cs2\\cs2.exe");
        assert_eq!(file_name("C:\\Games\\cs2.exe"), "cs2.exe");
    }
}
