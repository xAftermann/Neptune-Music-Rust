//! Ekran kartı ve VRAM algılama. DirectML için en güçlü (en çok ayrılmış VRAM'li) kart önerilir.
//!
//! Kart numarası DXGI sırasıdır: DirectML `device_id` değerini aynı sırayla çözer. WMI sırası
//! bundan farklı olabildiği için eski sürüm bazen seçilen kart yerine başka bir kartı kullanıyordu.
use crate::util::{js_round, J};
use parking_lot::Mutex;
use serde_json::json;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::LazyLock;

static CACHE: LazyLock<Mutex<Option<Vec<J>>>> = LazyLock::new(|| Mutex::new(None));
static GENERATION: AtomicU64 = AtomicU64::new(0);

/// Kart listesi her değiştiğinde artar; ayarların önbelleği varsayılan kartı buna göre yeniler.
pub fn generation() -> u64 {
    GENERATION.load(Ordering::SeqCst)
}

/// Ayarlarda kart numarasının DXGI sırasına göre kaydedildiğini gösteren sürüm.
pub const GPU_INDEX_VERSION: i64 = 2;

pub fn format_bytes(bytes: f64) -> String {
    if bytes <= 0.0 {
        return "Bilinmiyor".to_string();
    }
    let gb = bytes / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        return format!("{} GB VRAM", js_round(gb));
    }
    format!("{} MB VRAM", js_round(bytes / (1024.0 * 1024.0)))
}

/// DXGI bağdaştırıcıları; yazılım (Microsoft Basic Render Driver) bağdaştırıcısı atlanır ama
/// sıra numarası korunur, çünkü DirectML aynı numaralandırmayı kullanır.
#[cfg(windows)]
fn query_devices() -> Vec<J> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
    let mut list = Vec::new();
    let Ok(factory) = (unsafe { CreateDXGIFactory1::<IDXGIFactory1>() }) else { return list };
    for index in 0u32.. {
        let Ok(adapter) = (unsafe { factory.EnumAdapters1(index) }) else { break };
        let Ok(desc) = (unsafe { adapter.GetDesc1() }) else { continue };
        if desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 != 0 {
            continue;
        }
        let end = desc.Description.iter().position(|c| *c == 0).unwrap_or(desc.Description.len());
        let name = String::from_utf16_lossy(&desc.Description[..end]).trim().to_string();
        list.push(json!({"DeviceId": index, "Name": name, "MemoryBytes": desc.DedicatedVideoMemory as u64, "SharedBytes": desc.SharedSystemMemory as u64}));
    }
    list
}

#[cfg(not(windows))]
fn query_devices() -> Vec<J> {
    Vec::new()
}

pub fn build_gpu_list(parsed: &[J]) -> Vec<J> {
    let mut gpus: Vec<J> = Vec::new();
    for (index, item) in parsed.iter().enumerate() {
        let name = crate::util::text(item, "Name");
        if name.is_empty() {
            continue;
        }
        let vram = item.get("MemoryBytes").and_then(J::as_f64).unwrap_or(0.0);
        let dedicated = vram >= 1024.0 * 1024.0 * 1024.0;
        gpus.push(json!({
            "id": format!("gpu-{index}"),
            "deviceId": item.get("DeviceId").cloned().unwrap_or(json!(index)),
            "name": name, "vram": vram, "vramBytes": vram,
            "vramMB": js_round(vram / (1024.0 * 1024.0)) as i64,
            "vramFormatted": format_bytes(vram),
            "isDedicated": dedicated, "isCpu": false,
        }));
    }
    if gpus.is_empty() {
        let bytes = 4.0 * 1024.0 * 1024.0 * 1024.0;
        gpus.push(json!({"id": "gpu-0", "deviceId": 0, "name": "DirectX 12 / DirectML GPU", "vram": bytes, "vramBytes": bytes, "vramMB": 4096, "vramFormatted": "4 GB+ VRAM", "isDedicated": true, "isCpu": false}));
    }
    let mut best = 0;
    let mut max = -1.0;
    for (i, gpu) in gpus.iter().enumerate() {
        let v = gpu["vram"].as_f64().unwrap_or(0.0);
        if v > max {
            max = v;
            best = i;
        }
    }
    for (i, gpu) in gpus.iter_mut().enumerate() {
        gpu["isRecommended"] = json!(i == best);
    }
    gpus.push(json!({"id": "cpu", "deviceId": -1, "name": "İşlemci (Saf CPU SIMD Modu)", "vram": 0, "vramBytes": 0, "vramMB": 0, "vramFormatted": "Sistem RAM", "isDedicated": false, "isCpu": true, "isRecommended": false}));
    gpus
}

pub fn detect_gpus(force: bool) -> Vec<J> {
    let mut cache = CACHE.lock();
    if !force {
        if let Some(list) = cache.as_ref() {
            return list.clone();
        }
    }
    let list = build_gpu_list(&query_devices());
    if cache.as_ref() != Some(&list) {
        *cache = Some(list.clone());
        GENERATION.fetch_add(1, Ordering::SeqCst);
    }
    list
}

/// Ayarlar sık okunur; PowerShell yalnızca bir kez, önbellek boşken çalışır.
pub fn default_gpu() -> (i64, String) {
    let list = detect_gpus(false);
    let pick = list
        .iter()
        .find(|g| crate::util::flag(g, "isRecommended") && !crate::util::flag(g, "isCpu"))
        .or_else(|| list.iter().find(|g| !crate::util::flag(g, "isCpu")))
        .or_else(|| list.first());
    match pick {
        Some(g) => (g["deviceId"].as_i64().unwrap_or(0), crate::util::text(g, "name").to_string()),
        None => (0, "DirectML GPU Hızlandırıcı".to_string()),
    }
}

/// Kart adına göre güncel DXGI numarasını bulur; sürücü değişince sıra kaysa da doğru kart seçilir.
pub fn resolve_device_id_in(list: &[J], name: &str, fallback: i64) -> i64 {
    let wanted = name.trim().to_lowercase();
    if wanted.is_empty() {
        return fallback;
    }
    list.iter()
        .filter(|g| !crate::util::flag(g, "isCpu"))
        .find(|g| crate::util::text(g, "name").trim().to_lowercase() == wanted)
        .and_then(|g| g["deviceId"].as_i64())
        .unwrap_or(fallback)
}

pub fn resolve_device_id(name: &str, fallback: i64) -> i64 {
    resolve_device_id_in(&detect_gpus(false), name, fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn en_yuksek_vram_onerilir_cpu_sona_eklenir() {
        let list = build_gpu_list(&[json!({"DeviceId": 0, "Name": "Intel UHD Graphics", "MemoryBytes": 1073741824u64 / 2}), json!({"DeviceId": 1, "Name": "NVIDIA RTX", "MemoryBytes": 8589934592u64})]);
        assert_eq!(list.len(), 3);
        assert_eq!(list[1]["isRecommended"], true);
        assert_eq!(list[0]["isDedicated"], false);
        assert_eq!(list[1]["vramFormatted"], "8 GB VRAM");
        assert_eq!(list[0]["vramFormatted"], "512 MB VRAM");
        assert_eq!(list[2]["isCpu"], true);
    }

    #[test]
    fn dxgi_numarasi_korunur_ve_en_guclu_kart_onerilir() {
        // DXGI sırasında harici kart ikinci sırada olabilir; numara listedeki yerinden değil DXGI'den gelir.
        let list = build_gpu_list(&[
            json!({"DeviceId": 0, "Name": "AMD Radeon(TM) Graphics", "MemoryBytes": 536870912u64}),
            json!({"DeviceId": 2, "Name": "AMD Radeon RX 9070", "MemoryBytes": 17163091968u64}),
        ]);
        assert_eq!(list[1]["deviceId"], 2);
        assert_eq!(list[1]["isRecommended"], true);
        assert_eq!(list[1]["isDedicated"], true);
        assert_eq!(list[0]["isDedicated"], false);
        assert_eq!(resolve_device_id_in(&list, "amd radeon rx 9070 ", 1), 2);
        assert_eq!(resolve_device_id_in(&list, "Olmayan Kart", 1), 1);
        assert_eq!(resolve_device_id_in(&list, "", 0), 0);
    }

    #[test]
    fn kart_bulunamazsa_directml_varsayilir() {
        let list = build_gpu_list(&[]);
        assert_eq!(list[0]["name"], "DirectX 12 / DirectML GPU");
        assert_eq!(list[0]["isRecommended"], true);
    }
}
