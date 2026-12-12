//! Rust çözümleyicisinin eski JavaScript sürümüyle aynı sonucu verdiğini doğrular.
//! Fikstürler JS kodunun deterministik sinyal üzerindeki çıktısıdır.
use serde_json::Value;

fn close(path: &str, a: &Value, b: &Value, tolerance: f64, diffs: &mut Vec<String>) {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            if (x - y).abs() > tolerance {
                diffs.push(format!("{path}: rust={x} js={y}"));
            }
        }
        (Value::Array(x), Value::Array(y)) => {
            if x.len() != y.len() {
                diffs.push(format!("{path}: uzunluk rust={} js={}", x.len(), y.len()));
                return;
            }
            for (i, (p, q)) in x.iter().zip(y).enumerate() {
                close(&format!("{path}[{i}]"), p, q, tolerance, diffs);
            }
        }
        (Value::Object(x), Value::Object(y)) => {
            for (k, v) in y {
                match x.get(k) {
                    Some(r) => close(&format!("{path}.{k}"), r, v, tolerance, diffs),
                    None => diffs.push(format!("{path}.{k}: rust tarafında yok")),
                }
            }
        }
        _ => {
            if a != b {
                diffs.push(format!("{path}: rust={a} js={b}"));
            }
        }
    }
}

fn run(name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures");
    let raw = std::fs::read(dir.join(format!("{name}.f32"))).unwrap();
    let samples: Vec<f32> = raw.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect();
    let fixture: Value = serde_json::from_slice(&std::fs::read(dir.join(format!("{name}.json"))).unwrap()).unwrap();
    let actual = neptune_lib::rhythm::analyze_pcm(&samples, 22050, &fixture["meta"]);
    let mut diffs = Vec::new();
    close("harita", &actual, &fixture["expected"], 0.0021, &mut diffs);
    assert!(diffs.is_empty(), "{} fark:\n{}", diffs.len(), diffs.iter().take(25).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn sabit_120_bpm_sinyali_js_ile_ayni() {
    run("beat120");
}

#[test]
fn sabit_92_bpm_sinyali_js_ile_ayni() {
    run("beat92");
}
