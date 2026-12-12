//! Görev çubuğu önizleme düğmeleri. Fare görev çubuğundaki pencerenin üzerine gelince açılan
//! küçük önizlemede önceki, oynat/duraklat ve sonraki düğmeleri gösterilir. Tıklamalar tepsi
//! menüsüyle aynı olayları (`tray:prev`, `tray:playPause`, `tray:next`) arayüze gönderir; böylece
//! kuyruk, karışık çalma ve geçiş efektleri oynatıcının kendi düğmeleriyle aynı şekilde çalışır.

use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

/// Düğme kimlikleri ve arayüze gönderilen olaylar.
pub const BUTTONS: [(u32, &str); 3] = [(1, "tray:prev"), (2, "tray:playPause"), (3, "tray:next")];

static PLAYING: AtomicBool = AtomicBool::new(false);
static HWND_VALUE: AtomicIsize = AtomicIsize::new(0);

/// Düğmeye karşılık gelen arayüz olayı.
pub fn event_for(id: u32) -> Option<&'static str> {
    BUTTONS.iter().find(|(button, _)| *button == id).map(|(_, event)| *event)
}

/// Oynat/duraklat düğmesinin ipucu; çalarken "Duraklat" gösterilir.
pub fn play_tooltip(playing: bool) -> &'static str {
    if playing { "Duraklat" } else { "Oynat" }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Glyph {
    Previous,
    Play,
    Pause,
    Next,
}

/// Simgenin bir noktasının kapsanıp kapsanmadığı (birim karede, 0..1).
pub fn covers(glyph: Glyph, x: f32, y: f32) -> bool {
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| x >= x0 && x <= x1 && y >= y0 && y <= y1;
    // Sola dayalı dikey kenarı (ax), sağdaki ucu (bx) olan ikizkenar üçgen; ters yön için ax > bx.
    let triangle = |ax: f32, bx: f32, top: f32, bottom: f32| {
        let mid = (top + bottom) / 2.0;
        let span = bx - ax;
        if span == 0.0 {
            return false;
        }
        let t = (x - ax) / span;
        if !(0.0..=1.0).contains(&t) {
            return false;
        }
        let half = (bottom - top) / 2.0 * (1.0 - t);
        (y - mid).abs() <= half
    };
    match glyph {
        Glyph::Play => triangle(0.30, 0.80, 0.20, 0.80),
        Glyph::Pause => rect(0.25, 0.20, 0.43, 0.80) || rect(0.57, 0.20, 0.75, 0.80),
        Glyph::Next => triangle(0.20, 0.64, 0.22, 0.78) || rect(0.66, 0.22, 0.78, 0.78),
        Glyph::Previous => triangle(0.80, 0.36, 0.22, 0.78) || rect(0.22, 0.22, 0.34, 0.78),
    }
}

/// Beyaz simgenin RGBA pikselleri (alttan yukarı değil, üstten aşağı sıralı); kenarlar 4x4 örnekle yumuşatılır.
pub fn render(glyph: Glyph, size: usize) -> Vec<[u8; 4]> {
    const SAMPLES: usize = 4;
    let mut out = Vec::with_capacity(size * size);
    for py in 0..size {
        for px in 0..size {
            let mut hits = 0;
            for sy in 0..SAMPLES {
                for sx in 0..SAMPLES {
                    let x = (px as f32 + (sx as f32 + 0.5) / SAMPLES as f32) / size as f32;
                    let y = (py as f32 + (sy as f32 + 0.5) / SAMPLES as f32) / size as f32;
                    if covers(glyph, x, y) {
                        hits += 1;
                    }
                }
            }
            let alpha = (hits * 255 / (SAMPLES * SAMPLES)) as u8;
            out.push([255, 255, 255, alpha]);
        }
    }
    out
}

/// Arayüzün bildirdiği çalma durumu değişince oynat/duraklat düğmesi güncellenir.
pub fn set_playing(playing: bool) {
    if PLAYING.swap(playing, Ordering::SeqCst) == playing {
        return;
    }
    #[cfg(windows)]
    platform::request_refresh();
}

/// Ana pencereye bağlanır; düğmeler Windows görev çubuğu düğmesini oluşturunca eklenir.
pub fn attach(win: &tauri::WebviewWindow) {
    #[cfg(windows)]
    platform::attach(win);
    #[cfg(not(windows))]
    let _ = win;
}

#[cfg(windows)]
mod platform {
    use super::*;
    use std::cell::RefCell;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{CreateBitmap, CreateDIBSection, DeleteObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS};
    use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
    use windows::Win32::UI::Shell::{DefSubclassProc, ITaskbarList3, SetWindowSubclass, TaskbarList, THBF_ENABLED, THBN_CLICKED, THB_FLAGS, THB_ICON, THB_TOOLTIP, THUMBBUTTON};
    use windows::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, GetSystemMetrics, PostMessageW, RegisterWindowMessageW, HICON, ICONINFO, SM_CXSMICON, WM_APP, WM_COMMAND};

    const SUBCLASS_ID: usize = 0x4e50_5442;
    const WM_REFRESH: u32 = WM_APP + 0x4e;

    thread_local! {
        static TASKBAR: RefCell<Option<ITaskbarList3>> = const { RefCell::new(None) };
        static ICONS: RefCell<Option<[HICON; 4]>> = const { RefCell::new(None) };
    }

    pub fn attach(win: &tauri::WebviewWindow) {
        let Ok(hwnd) = win.hwnd() else { return };
        let raw = hwnd.0 as isize;
        HWND_VALUE.store(raw, Ordering::SeqCst);
        // Pencere iletileri arayüz iş parçacığında işlenir; alt sınıf da orada kurulmalıdır.
        let _ = win.run_on_main_thread(move || unsafe {
            if !SetWindowSubclass(HWND(raw as _), Some(subclass), SUBCLASS_ID, 0).as_bool() {
                log::warn!("[görev çubuğu] pencere alt sınıfı kurulamadı");
            }
        });
    }

    pub fn request_refresh() {
        let raw = HWND_VALUE.load(Ordering::SeqCst);
        if raw != 0 {
            unsafe {
                let _ = PostMessageW(Some(HWND(raw as _)), WM_REFRESH, WPARAM(0), LPARAM(0));
            }
        }
    }

    fn taskbar_created_message() -> u32 {
        use std::sync::OnceLock;
        static MESSAGE: OnceLock<u32> = OnceLock::new();
        *MESSAGE.get_or_init(|| unsafe { RegisterWindowMessageW(w!("TaskbarButtonCreated")) })
    }

    unsafe fn make_icon(glyph: Glyph, size: usize) -> Option<HICON> {
        let pixels = render(glyph, size);
        let mut info = BITMAPINFO::default();
        info.bmiHeader = BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size as i32,
            // Negatif yükseklik: satırlar üstten aşağı.
            biHeight: -(size as i32),
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        };
        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let color = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            let _ = DeleteObject(color.into());
            return None;
        }
        let dst = std::slice::from_raw_parts_mut(bits as *mut u8, size * size * 4);
        for (i, [r, g, b, a]) in pixels.iter().enumerate() {
            // DIB bayt sırası BGRA.
            dst[i * 4] = *b;
            dst[i * 4 + 1] = *g;
            dst[i * 4 + 2] = *r;
            dst[i * 4 + 3] = *a;
        }
        let mask = CreateBitmap(size as i32, size as i32, 1, 1, None);
        let icon_info = ICONINFO { fIcon: true.into(), xHotspot: 0, yHotspot: 0, hbmMask: mask, hbmColor: color };
        let icon = CreateIconIndirect(&icon_info).ok();
        let _ = DeleteObject(color.into());
        let _ = DeleteObject(mask.into());
        icon
    }

    fn icons() -> Option<[HICON; 4]> {
        ICONS.with(|cell| {
            if cell.borrow().is_none() {
                let size = unsafe { GetSystemMetrics(SM_CXSMICON) }.clamp(16, 64) as usize;
                let made = unsafe { [Glyph::Previous, Glyph::Play, Glyph::Pause, Glyph::Next].map(|g| make_icon(g, size)) };
                if made.iter().all(Option::is_some) {
                    *cell.borrow_mut() = Some(made.map(Option::unwrap));
                }
            }
            *cell.borrow()
        })
    }

    fn tip(text: &str) -> [u16; 260] {
        let mut out = [0u16; 260];
        for (slot, unit) in out.iter_mut().zip(text.encode_utf16().take(259)) {
            *slot = unit;
        }
        out
    }

    fn buttons(playing: bool) -> Option<[THUMBBUTTON; 3]> {
        let [prev, play, pause, next] = icons()?;
        let make = |id: u32, icon: HICON, text: &str| THUMBBUTTON { dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS, iId: id, iBitmap: 0, hIcon: icon, szTip: tip(text), dwFlags: THBF_ENABLED };
        Some([make(1, prev, "Önceki"), make(2, if playing { pause } else { play }, play_tooltip(playing)), make(3, next, "Sonraki")])
    }

    unsafe fn add_buttons(hwnd: HWND) {
        let list: ITaskbarList3 = match CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER) {
            Ok(list) => list,
            Err(e) => {
                log::warn!("[görev çubuğu] ITaskbarList3 oluşturulamadı: {e}");
                return;
            }
        };
        if list.HrInit().is_err() {
            return;
        }
        let Some(set) = buttons(PLAYING.load(Ordering::SeqCst)) else { return };
        if let Err(e) = list.ThumbBarAddButtons(hwnd, &set) {
            log::warn!("[görev çubuğu] düğmeler eklenemedi: {e}");
            return;
        }
        log::info!("[görev çubuğu] önizleme düğmeleri eklendi");
        TASKBAR.with(|cell| *cell.borrow_mut() = Some(list));
    }

    unsafe fn refresh(hwnd: HWND) {
        let Some(set) = buttons(PLAYING.load(Ordering::SeqCst)) else { return };
        TASKBAR.with(|cell| {
            if let Some(list) = cell.borrow().as_ref() {
                let _ = list.ThumbBarUpdateButtons(hwnd, &set);
            }
        });
    }

    unsafe extern "system" fn subclass(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
        if msg == taskbar_created_message() {
            // Explorer yeniden başlarsa ileti tekrar gelir; eski liste bırakılıp düğmeler yeniden eklenir.
            TASKBAR.with(|cell| *cell.borrow_mut() = None);
            add_buttons(hwnd);
        } else if msg == WM_REFRESH {
            refresh(hwnd);
            return LRESULT(0);
        } else if msg == WM_COMMAND && ((wparam.0 >> 16) & 0xffff) as u32 == THBN_CLICKED {
            if let Some(event) = event_for((wparam.0 & 0xffff) as u32) {
                crate::events::main_empty(event);
                return LRESULT(0);
            }
        }
        DefSubclassProc(hwnd, msg, wparam, lparam)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dugme_olaylari_tepsi_olaylariyla_ayni() {
        assert_eq!(event_for(1), Some("tray:prev"));
        assert_eq!(event_for(2), Some("tray:playPause"));
        assert_eq!(event_for(3), Some("tray:next"));
        assert_eq!(event_for(4), None);
        assert_eq!(play_tooltip(true), "Duraklat");
        assert_eq!(play_tooltip(false), "Oynat");
    }

    #[test]
    fn simgeler_dolu_ve_birbirinden_farkli() {
        let size = 20;
        let filled = |g| render(g, size).iter().filter(|p| p[3] > 128).count();
        for glyph in [Glyph::Previous, Glyph::Play, Glyph::Pause, Glyph::Next] {
            let n = filled(glyph);
            assert!(n > size * size / 10 && n < size * size / 2, "{glyph:?}: {n} piksel");
        }
        assert_ne!(render(Glyph::Play, size), render(Glyph::Pause, size));
        // Önceki ve sonraki birbirinin aynası.
        let next = render(Glyph::Next, size);
        let prev = render(Glyph::Previous, size);
        for y in 0..size {
            for x in 0..size {
                let a = next[y * size + x][3] as i32;
                let b = prev[y * size + (size - 1 - x)][3] as i32;
                assert!((a - b).abs() <= 64, "ayna bozuk ({x},{y}): {a} / {b}");
            }
        }
    }
}
