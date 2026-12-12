//! Açılış süresi profili: süreç başladığından beri her aşamanın geçtiği süreyi tutar. Çıktı hem hata
//! çıktısına (`[açılış] ...`) yazılır hem de `startup:getReport` ile arayüze verilir; yavaş açılışta
//! zamanın nerede harcandığını görmek için kullanılır.
use crate::util::J;
use parking_lot::Mutex;
use serde_json::json;
use std::sync::LazyLock;
use std::time::Instant;

static START: LazyLock<Instant> = LazyLock::new(Instant::now);
static MARKS: LazyLock<Mutex<Vec<(String, u64)>>> = LazyLock::new(|| Mutex::new(Vec::new()));

/// Saati başlatır; `run` içinde mümkün olan en erken noktada çağrılır.
pub fn init() {
    LazyLock::force(&START);
}

/// Aşamayı kaydeder. Aynı ad ikinci kez gelirse (ör. yeniden açılan pencere) yoksayılır.
pub fn mark(name: &str) {
    let ms = START.elapsed().as_millis() as u64;
    let mut marks = MARKS.lock();
    if marks.iter().any(|(n, _)| n == name) {
        return;
    }
    log::info!("[açılış] {name}: {ms} ms");
    marks.push((name.to_string(), ms));
}

/// Her aşama için başlangıçtan beri geçen süre ve bir önceki aşamadan beri geçen süre.
pub fn report_from(marks: &[(String, u64)]) -> J {
    let mut previous = 0;
    let stages: Vec<J> = marks
        .iter()
        .map(|(name, ms)| {
            let stage = json!({"name": name, "ms": ms, "deltaMs": ms.saturating_sub(previous)});
            previous = *ms;
            stage
        })
        .collect();
    let slowest = marks
        .iter()
        .scan(0u64, |prev, (name, ms)| {
            let delta = ms.saturating_sub(*prev);
            *prev = *ms;
            Some((name.clone(), delta))
        })
        .max_by_key(|(_, delta)| *delta);
    json!({
        "stages": stages,
        "totalMs": marks.last().map(|(_, ms)| *ms).unwrap_or(0),
        "slowest": slowest.map(|(name, delta)| json!({"name": name, "deltaMs": delta})).unwrap_or(J::Null),
    })
}

pub fn report() -> J {
    report_from(&MARKS.lock())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rapor_asama_farklarini_ve_en_yavasi_verir() {
        let marks = vec![("a".to_string(), 10), ("b".to_string(), 25), ("c".to_string(), 125), ("d".to_string(), 130)];
        let r = report_from(&marks);
        assert_eq!(r["totalMs"], 130);
        assert_eq!(r["stages"][1]["deltaMs"], 15);
        assert_eq!(r["slowest"]["name"], "c");
        assert_eq!(r["slowest"]["deltaMs"], 100);
        assert_eq!(report_from(&[])["slowest"], J::Null);
    }

    #[test]
    fn ayni_asama_iki_kez_yazilmaz() {
        mark("test-asamasi");
        mark("test-asamasi");
        assert_eq!(report()["stages"].as_array().unwrap().iter().filter(|s| s["name"] == "test-asamasi").count(), 1);
    }
}
