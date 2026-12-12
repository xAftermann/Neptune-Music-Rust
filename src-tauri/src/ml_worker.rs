//! Ağır AI işlerinin çalıştığı ayrı süreç. Modeller transformers.js ile aynı önbellek düzenini
//! kullanır; süreç kapanınca tüm model belleği işletim sistemine döner.
use crate::lyrics_quality::{sanitize_transcribed_line, sanitize_translation_line, split_text_for_translation};
use crate::ml_audio::{apply_auto_gain, ast_features, denoise_48k, resample_slice, whisper_features};
use crate::util::{js_round, opt_text, text, J};
use anyhow::{anyhow, bail, Context, Result};
use ort::execution_providers::{CPUExecutionProvider, DirectMLExecutionProvider};
use ort::session::builder::SessionBuilder;
use ort::session::{Session, SessionInputValue};
use ort::tensor::TensorElementType;
use ort::value::{DynValue, Value, ValueType};
use parking_lot::Mutex;
use regex::Regex;
use serde_json::json;
use std::borrow::Cow;
use std::collections::HashMap;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock};
use tokenizers::Tokenizer;

const SAMPLE_RATE: usize = 16000;
static OUTPUT: Mutex<()> = Mutex::new(());
static CORRUPT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)deserialize tensor|out of bounds|tensorprotoutils|protobuf parsing|invalidprotobuf|corrupted|truncated|unexpected end of data").unwrap());

fn user_data() -> PathBuf {
    std::env::var_os("NEPTUNE_ML_USER_DATA").map(PathBuf::from).unwrap_or_else(crate::paths::user_data)
}

fn ffmpeg() -> PathBuf {
    std::env::var_os("NEPTUNE_ML_FFMPEG").map(PathBuf::from).unwrap_or_else(crate::paths::ffmpeg)
}

fn wants_gpu() -> bool {
    std::env::var("NEPTUNE_ML_DEVICE").map(|d| d != "cpu").unwrap_or(true) && cfg!(windows)
}

fn gpu_device_id() -> i32 {
    std::env::var("NEPTUNE_ML_GPU_DEVICE_ID").ok().and_then(|v| v.parse().ok()).unwrap_or(0)
}

// ---- GPU hata hafızası -------------------------------------------------------------------------
// Bazı sürücüler belirli modellerde DirectML çalışırken aygıtı sıfırlıyor (887A0005). Her denemede
// ekran bir an kararmasın diye model-kart çifti kaydedilir ve sonraki seferlerde doğrudan CPU
// kullanılır. Anahtar uygulama sürümünü içerir; yeni sürümde (güncel DirectML ile) bir kez yeniden denenir.
const GPU_STATE_FILE: &str = "ai-gpu-failures.json";

fn gpu_failure_key(repo: &str) -> String {
    let card = std::env::var("NEPTUNE_ML_GPU_NAME").unwrap_or_else(|_| format!("gpu-{}", gpu_device_id()));
    format!("{}|{}|{}", env!("CARGO_PKG_VERSION"), card.trim(), repo)
}

fn read_gpu_failures() -> J {
    std::fs::read(user_data().join(GPU_STATE_FILE)).ok().and_then(|b| serde_json::from_slice(&b).ok()).filter(J::is_object).unwrap_or_else(|| json!({}))
}

fn gpu_known_bad(repo: &str) -> bool {
    read_gpu_failures().get(gpu_failure_key(repo)).is_some()
}

fn remember_gpu_failure(repo: &str, error: &str) {
    let mut state = read_gpu_failures();
    let short: String = error.chars().take(300).collect();
    state[gpu_failure_key(repo)] = json!({"error": short, "time": crate::util::now_ms()});
    let path = user_data().join(GPU_STATE_FILE);
    let temp = path.with_extension("json.tmp");
    if std::fs::write(&temp, serde_json::to_vec_pretty(&state).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(&temp, &path);
    }
}

// ---- Model dosyaları ---------------------------------------------------------------------------
pub struct ModelInfo {
    pub repo: &'static str,
    pub cache: &'static str,
}

pub fn whisper_model(name: &str) -> (&'static str, ModelInfo) {
    match name {
        "large-v3-turbo" => ("large-v3-turbo", ModelInfo { repo: "Xenova/whisper-medium", cache: "whisper-models-medium" }),
        "large-v3" => ("large-v3", ModelInfo { repo: "Xenova/whisper-large-v3", cache: "whisper-models-large-v3" }),
        _ => ("base", ModelInfo { repo: "Xenova/whisper-base", cache: "whisper-models" }),
    }
}

fn model_dir(model: &ModelInfo) -> PathBuf {
    user_data().join(model.cache).join(model.repo.replace('/', std::path::MAIN_SEPARATOR_STR))
}

/// Eksik dosyayı Hugging Face'ten indirir; yarım dosya asıl adla kaydedilmez.
fn ensure_file(model: &ModelInfo, relative: &str) -> Result<PathBuf> {
    let target = model_dir(model).join(relative.replace('/', std::path::MAIN_SEPARATOR_STR));
    if target.exists() {
        return Ok(target);
    }
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let url = format!("https://huggingface.co/{}/resolve/main/{relative}", model.repo);
    let part = target.with_extension(format!("{}.part", uuid::Uuid::new_v4().simple()));
    let result = (|| -> Result<()> {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()?;
        runtime.block_on(async {
            use futures_util::StreamExt;
            let response = crate::net::client().get(&url).send().await?;
            if !response.status().is_success() {
                bail!("Model indirilemedi: HTTP {} ({relative})", response.status().as_u16());
            }
            let mut file = tokio::fs::File::create(&part).await?;
            let mut stream = response.bytes_stream();
            while let Some(chunk) = stream.next().await {
                tokio::io::AsyncWriteExt::write_all(&mut file, &chunk?).await?;
            }
            tokio::io::AsyncWriteExt::flush(&mut file).await?;
            Ok(())
        })?;
        std::fs::rename(&part, &target)?;
        Ok(())
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result?;
    Ok(target)
}

fn read_json(model: &ModelInfo, relative: &str) -> Result<J> {
    Ok(serde_json::from_slice(&std::fs::read(ensure_file(model, relative)?)?)?)
}

fn load_tokenizer(model: &ModelInfo) -> Result<Tokenizer> {
    Tokenizer::from_file(ensure_file(model, "tokenizer.json")?).map_err(|e| anyhow!("Tokenizer yüklenemedi: {e}"))
}

fn base_builder(threads: usize) -> Result<SessionBuilder> {
    Ok(Session::builder()?.with_memory_pattern(false)?.with_intra_threads(threads)?.with_inter_threads(1)?)
}

fn cpu_session(path: &Path) -> Result<Session> {
    Ok(base_builder(2)?.with_execution_providers([CPUExecutionProvider::default().build()])?.commit_from_file(path)?)
}

fn dml_session(path: &Path) -> Result<Session> {
    Ok(base_builder(4)?

        .with_parallel_execution(false)?
        .with_execution_providers([DirectMLExecutionProvider::default().with_device_id(gpu_device_id()).build().error_on_failure()])?
        .commit_from_file(path)?)
}

// ---- Yarım duyarlıklı (fp16) modeller için tensör yardımcıları ------------------------------------
fn input_is_f16(session: &Session, name: &str) -> bool {
    session.inputs.iter().find(|i| i.name == name).map(|i| matches!(i.input_type, ValueType::Tensor { ty: TensorElementType::Float16, .. })).unwrap_or(false)
}

fn float_tensor(shape: Vec<i64>, data: Vec<f32>, f16: bool) -> Result<DynValue> {
    Ok(if f16 {
        Value::from_array((shape, data.into_iter().map(half::f16::from_f32).collect::<Vec<_>>()))?.into_dyn()
    } else {
        Value::from_array((shape, data))?.into_dyn()
    })
}

fn extract_f32(value: &DynValue) -> Result<(Vec<i64>, Vec<f32>)> {
    if let Ok((shape, data)) = value.try_extract_raw_tensor::<f32>() {
        return Ok((shape.to_vec(), data.to_vec()));
    }
    let (shape, data) = value.try_extract_raw_tensor::<half::f16>()?;
    Ok((shape.to_vec(), data.iter().map(|v| v.to_f32()).collect()))
}

/// Bozuk nicemli dosyaları silip bir kez daha indirir.
fn load_cpu_with_repair(model: &ModelInfo, relative: &str) -> Result<Session> {
    let path = ensure_file(model, relative)?;
    match cpu_session(&path) {
        Ok(session) => Ok(session),
        Err(e) if CORRUPT.is_match(&e.to_string()) => {
            log::warn!("[ml] {relative} bozuk, yeniden indiriliyor: {e}");
            let _ = std::fs::remove_file(&path);
            cpu_session(&ensure_file(model, relative)?)
        }
        Err(e) => Err(e),
    }
}

// ---- Çıkış döngüsü (seq2seq) -------------------------------------------------------------------
struct Seq2Seq {
    encoder: Session,
    decoder: Session,
    heads: i64,
    head_dim: i64,
    /// Çözücü GPU'da: önbellek dalı DirectML'de bozuk sonuç verdiği için her adımda dizi baştan hesaplanır.
    full_recompute: bool,
    /// Kodlayıcı ya da çözücü GPU'da; hata olursa CPU'ya dönülür.
    uses_gpu: bool,
    repo: &'static str,
}

/// GPU modunda kullanılacak model dosyaları. Nicemli (q8) dosyalar DirectML'de süreci
/// çökerttiği için GPU'da tam (fp32) ya da yarım (fp16) duyarlıklı dosyalar kullanılır.
#[derive(Clone, Copy)]
struct GpuFiles {
    encoder: &'static str,
    decoder: Option<&'static str>,
}

/// GPU modunda kodlayıcı ve (varsa) çözücü DirectML'de, yani VRAM'de çalışır. GPU'ya
/// yüklenemeyen parça CPU'daki nicemli dosyaya döner.
fn load_seq2seq(model: &ModelInfo, gpu: Option<GpuFiles>) -> Result<Seq2Seq> {
    let config = read_json(model, "config.json")?;
    let heads = config.get("decoder_attention_heads").and_then(J::as_i64).unwrap_or(8);
    let dim = config.get("d_model").and_then(J::as_i64).unwrap_or(512);
    let gpu = gpu.filter(|_| wants_gpu());
    let gpu = match gpu {
        Some(_) if gpu_known_bad(model.repo) => {
            log::info!("[ml] {} bu kartta daha önce GPU hatası verdi, CPU kullanılıyor.", model.repo);
            None
        }
        other => other,
    };
    let mut encoder = None;
    if let Some(files) = gpu {
        match ensure_file(model, files.encoder).and_then(|p| dml_session(&p)) {
            Ok(session) => encoder = Some(session),
            Err(e) => log::warn!("[ml] DirectML başlatılamadı, CPU moduna geçiliyor: {e}"),
        }
    }
    let on_gpu = encoder.is_some();
    let encoder = match encoder {
        Some(session) => session,
        None => load_cpu_with_repair(model, "onnx/encoder_model_quantized.onnx")?,
    };
    let mut decoder = None;
    if let Some(file) = gpu.and_then(|f| f.decoder).filter(|_| on_gpu) {
        match ensure_file(model, file).and_then(|p| dml_session(&p)) {
            Ok(session) => decoder = Some(session),
            Err(e) => log::warn!("[ml] Çözücü GPU'ya yüklenemedi, CPU kullanılacak: {e}"),
        }
    }
    let full_recompute = decoder.is_some();
    log::info!("[ml] {}: kodlayıcı {}, çözücü {}", model.repo, if on_gpu { "GPU" } else { "CPU" }, if full_recompute { "GPU" } else { "CPU" });
    let decoder = match decoder {
        Some(session) => session,
        None => load_cpu_with_repair(model, "onnx/decoder_model_merged_quantized.onnx")?,
    };
    Ok(Seq2Seq { encoder, decoder, heads, head_dim: dim / heads, full_recompute, uses_gpu: on_gpu, repo: model.repo })
}

impl Seq2Seq {
    /// Tek adım; `past` önceki durum, ilk adımda boş tensörler verilir. Son konumun logits'ini döndürür.
    fn step(&self, ids: &[i64], encoder_out: &DynValue, attention: Option<&DynValue>, past: &mut HashMap<String, DynValue>) -> Result<Vec<f32>> {
        let first = past.is_empty();
        let mut inputs: Vec<(Cow<'_, str>, SessionInputValue<'_>)> = Vec::new();
        let empty: Vec<(String, DynValue)> = if first {
            let mut list = Vec::new();
            for input in &self.decoder.inputs {
                if input.name.starts_with("past_key_values.") {
                    // Ham veriden sıfır boyutlu tensör oluşturulamıyor; ndarray yolu bu denetimi uygulamaz.
                    let shape = ndarray::IxDyn(&[1, self.heads as usize, 0, self.head_dim as usize]);
                    let value: DynValue = if input_is_f16(&self.decoder, &input.name) {
                        Value::from_array(ndarray::ArrayD::<half::f16>::from_elem(shape, half::f16::ZERO))?.into_dyn()
                    } else {
                        Value::from_array(ndarray::ArrayD::<f32>::zeros(shape))?.into_dyn()
                    };
                    list.push((input.name.clone(), value));
                }
            }
            list
        } else {
            Vec::new()
        };
        let input_ids: DynValue = Value::from_array((vec![1i64, ids.len() as i64], ids.to_vec()))?.into_dyn();
        let use_cache: DynValue = Value::from_array((vec![1i64], vec![!first]))?.into_dyn();
        for input in &self.decoder.inputs {
            let name = input.name.as_str();
            match name {
                "input_ids" => inputs.push((Cow::Borrowed("input_ids"), SessionInputValue::from(input_ids.view()))),
                "encoder_hidden_states" => inputs.push((Cow::Borrowed("encoder_hidden_states"), SessionInputValue::from(encoder_out.view()))),
                "encoder_attention_mask" => {
                    let mask = attention.ok_or_else(|| anyhow!("Çözücü dikkat maskesi bekliyor."))?;
                    inputs.push((Cow::Borrowed("encoder_attention_mask"), SessionInputValue::from(mask.view())));
                }
                "use_cache_branch" => inputs.push((Cow::Borrowed("use_cache_branch"), SessionInputValue::from(use_cache.view()))),
                _ if name.starts_with("past_key_values.") => {
                    let value = if first { empty.iter().find(|(n, _)| n == name).map(|(_, v)| v) } else { past.get(name) };
                    let value = value.ok_or_else(|| anyhow!("Eksik önbellek girdisi: {name}"))?;
                    inputs.push((Cow::Owned(name.to_string()), SessionInputValue::from(value.view())));
                }
                other => bail!("Beklenmeyen çözücü girdisi: {other}"),
            }
        }
        let mut outputs = self.decoder.run(inputs)?;
        let logits = {
            let (shape, data) = extract_f32(&outputs["logits"])?;
            let vocab = shape[shape.len() - 1] as usize;
            data[data.len() - vocab..].to_vec()
        };
        if !logits.iter().any(|v| v.is_finite()) {
            bail!("Çözücü geçersiz sayısal sonuç üretti.");
        }
        let names: Vec<String> = self.decoder.outputs.iter().map(|o| o.name.clone()).filter(|n| n.starts_with("present.")).collect();
        for name in names {
            let key = name.replacen("present.", "past_key_values.", 1);
            // Çapraz dikkat durumu ilk adımdan sonra değişmez; önbellek dalındaki çıktılar boştur.
            if !first && name.contains(".encoder.") {
                continue;
            }
            if let Some(value) = outputs.remove(name.as_str()) {
                past.insert(key, value);
            }
        }
        Ok(logits)
    }
}

// ---- Logits işlemcileri ------------------------------------------------------------------------
fn repetition_penalty(logits: &mut [f32], ids: &[i64], penalty: f32) {
    let unique: std::collections::HashSet<i64> = ids.iter().copied().collect();
    for id in unique {
        let slot = &mut logits[id as usize];
        if *slot < 0.0 {
            *slot *= penalty;
        } else {
            *slot /= penalty;
        }
    }
}

pub fn banned_ngram_tokens(ids: &[i64], size: usize) -> Vec<i64> {
    if ids.len() + 1 < size {
        return Vec::new();
    }
    let prefix = &ids[ids.len() + 1 - size..];
    ids.windows(size).filter(|w| &w[..size - 1] == prefix).map(|w| w[size - 1]).collect()
}

fn argmax(logits: &[f32]) -> i64 {
    let mut best = 0;
    let mut value = f32::NEG_INFINITY;
    for (i, v) in logits.iter().enumerate() {
        if *v > value {
            value = *v;
            best = i;
        }
    }
    best as i64
}

struct TimestampRules {
    eos: usize,
    no_timestamps: usize,
    begin: usize,
    begin_index: usize,
    max_initial: usize,
}

impl TimestampRules {
    fn apply(&self, logits: &mut [f32], ids: &[i64]) {
        logits[self.no_timestamps] = f32::NEG_INFINITY;
        if ids.len() + 1 == self.begin_index {
            logits.fill(f32::NEG_INFINITY);
            logits[self.begin] = 0.0;
            return;
        }
        let seq = &ids[self.begin_index.min(ids.len())..];
        let begin = self.begin as i64;
        let last_ts = seq.last().map(|t| *t >= begin).unwrap_or(false);
        let penultimate_ts = seq.len() < 2 || seq[seq.len() - 2] >= begin;
        if last_ts {
            if penultimate_ts {
                logits[self.begin..].fill(f32::NEG_INFINITY);
            } else {
                logits[..self.eos].fill(f32::NEG_INFINITY);
            }
        }
        if ids.len() == self.begin_index {
            logits[self.begin + self.max_initial + 1..].fill(f32::NEG_INFINITY);
        }
        let max = logits.iter().fold(f32::NEG_INFINITY, |m, v| m.max(*v)) as f64;
        let total: f64 = logits.iter().map(|v| (*v as f64 - max).exp()).sum();
        let log_prob = |v: f32| v as f64 - max - total.ln();
        let timestamp_sum: f64 = logits[self.begin..].iter().map(|v| log_prob(*v).exp()).sum();
        let best_text = logits[..self.begin].iter().fold(f64::NEG_INFINITY, |m, v| m.max(log_prob(*v)));
        if timestamp_sum.ln() > best_text {
            logits[..self.begin].fill(f32::NEG_INFINITY);
        }
    }
}

// ---- Whisper ------------------------------------------------------------------------------------
struct Whisper {
    name: &'static str,
    net: Seq2Seq,
    tokenizer: Tokenizer,
    config: J,
    mel_bins: usize,
}

static WHISPER: Mutex<Option<Arc<Mutex<Whisper>>>> = Mutex::new(None);

/// Whisper GPU dosyaları fp32'dir; fp16 dosyalar denemede AMD sürücüsünde aygıtı sıfırlattı.
/// Large v3'ün fp32 dosyaları ayrı veri dosyası gerektirdiği için onun yalnızca fp16 kodlayıcısı
/// GPU'da denenir, çözücüsü CPU'da kalır.
fn whisper_gpu_files(resolved: &str) -> GpuFiles {
    if resolved == "large-v3" {
        return GpuFiles { encoder: "onnx/encoder_model_fp16.onnx", decoder: None };
    }
    GpuFiles { encoder: "onnx/encoder_model.onnx", decoder: Some("onnx/decoder_model_merged.onnx") }
}

fn load_whisper_with(name: &str, gpu: bool) -> Result<Whisper> {
    let (resolved, model) = whisper_model(name);
    let net = load_seq2seq(&model, gpu.then(|| whisper_gpu_files(resolved)))?;
    let tokenizer = load_tokenizer(&model)?;
    let config = read_json(&model, "generation_config.json")?;
    let preprocessor = read_json(&model, "preprocessor_config.json")?;
    let mel_bins = preprocessor.get("feature_size").and_then(J::as_u64).unwrap_or(80) as usize;
    let _ = read_json(&model, "config.json")?;
    Ok(Whisper { name: resolved, net, tokenizer, config, mel_bins })
}

fn get_whisper(name: &str) -> Result<Arc<Mutex<Whisper>>> {
    let (resolved, model) = whisper_model(name);
    let mut slot = WHISPER.lock();
    if let Some(found) = slot.as_ref() {
        if found.lock().name == resolved {
            return Ok(found.clone());
        }
    }
    *slot = None;
    match load_whisper_with(name, true) {
        Ok(loaded) => {
            let arc = Arc::new(Mutex::new(loaded));
            *slot = Some(arc.clone());
            Ok(arc)
        }
        Err(e) if CORRUPT.is_match(&e.to_string()) => {
            log::warn!("[ml] {resolved} modeli bozuk, önbellek temizleniyor: {e}");
            let _ = std::fs::remove_dir_all(user_data().join(model.cache));
            if resolved != "base" {
                drop(slot);
                return get_whisper("base");
            }
            Err(e)
        }
        Err(e) => Err(e),
    }
}

fn dispose_whisper() {
    *WHISPER.lock() = None;
}

/// GPU çözücüsü hata verirse söz tanıma yarıda kalmaz; model CPU çözücüsüyle yeniden kurulur.
fn transcribe_with_fallback(whisper: &mut Whisper, audio: &[f32], options: &WhisperOptions) -> Result<WhisperOutput> {
    match whisper.transcribe(audio, options) {
        Err(e) if whisper.net.uses_gpu => {
            log::warn!("[ml] GPU'da söz tanıma başarısız, CPU'ya geçiliyor: {e}");
            remember_gpu_failure(whisper.net.repo, &e.to_string());
            *whisper = load_whisper_with(whisper.name, false)?;
            whisper.transcribe(audio, options)
        }
        other => other,
    }
}

#[derive(Default, Clone)]
struct WhisperOptions {
    language: Option<String>,
    timestamps: bool,
    repetition_penalty: Option<f32>,
    no_repeat_ngram: Option<usize>,
}

struct WhisperOutput {
    text: String,
    chunks: Vec<(f64, String)>,
}

fn language_code(name: &str) -> Option<&'static str> {
    Some(match name {
        "turkish" => "tr",
        "english" => "en",
        "hungarian" => "hu",
        "russian" => "ru",
        _ => return None,
    })
}

impl Whisper {
    fn special(&self, token: &str) -> Result<i64> {
        self.tokenizer.token_to_id(token).map(|i| i as i64).ok_or_else(|| anyhow!("Whisper belirteci bulunamadı: {token}"))
    }

    fn transcribe(&self, audio: &[f32], o: &WhisperOptions) -> Result<WhisperOutput> {
        let features = whisper_features(audio, self.mel_bins);
        let tensor = float_tensor(vec![1i64, self.mel_bins as i64, 3000], features, input_is_f16(&self.net.encoder, "input_features"))?;
        let mut encoded = self.net.encoder.run(ort::inputs!["input_features" => tensor]?)?;
        let hidden = encoded.remove("last_hidden_state").ok_or_else(|| anyhow!("Kodlayıcı çıktısı yok."))?;
        let cfg = &self.config;
        let eos = cfg.get("eos_token_id").and_then(J::as_i64).unwrap_or(50257);
        let no_timestamps = cfg.get("no_timestamps_token_id").and_then(J::as_i64).ok_or_else(|| anyhow!("no_timestamps belirteci yok."))?;
        let timestamp_begin = no_timestamps + 1;
        let mut ids = vec![cfg.get("decoder_start_token_id").and_then(J::as_i64).unwrap_or(50258)];
        if let Some(code) = o.language.as_deref().and_then(language_code) {
            ids.push(self.special(&format!("<|{code}|>"))?);
        }
        ids.push(self.special("<|transcribe|>")?);
        if !o.timestamps {
            ids.push(no_timestamps);
        }
        let mut begin_index = ids.len();
        if ids.last() == Some(&no_timestamps) {
            begin_index -= 1;
        }
        let begin_suppress: Vec<usize> = cfg.get("begin_suppress_tokens").and_then(J::as_array).map(|a| a.iter().filter_map(|v| v.as_u64().map(|n| n as usize)).collect()).unwrap_or_default();
        let max_length = cfg.get("max_length").and_then(J::as_u64).unwrap_or(448) as usize;
        let rules = o.timestamps.then(|| TimestampRules { eos: eos as usize, no_timestamps: no_timestamps as usize, begin: timestamp_begin as usize, begin_index, max_initial: cfg.get("max_initial_timestamp_index").and_then(J::as_u64).unwrap_or(1) as usize });
        let suppress_at = ids.len();
        let mut past = HashMap::new();
        let mut next_input = ids.clone();
        while ids.len() < max_length {
            let mut logits = self.net.step(&next_input, &hidden, None, &mut past)?;
            if let Some(p) = o.repetition_penalty {
                repetition_penalty(&mut logits, &ids, p);
            }
            if let Some(size) = o.no_repeat_ngram {
                for token in banned_ngram_tokens(&ids, size) {
                    logits[token as usize] = f32::NEG_INFINITY;
                }
            }
            if ids.len() == suppress_at {
                for t in &begin_suppress {
                    logits[*t] = f32::NEG_INFINITY;
                }
            }
            if let Some(rules) = &rules {
                rules.apply(&mut logits, &ids);
            }
            let token = argmax(&logits);
            ids.push(token);
            if token == eos {
                break;
            }
            if self.net.full_recompute {
                past.clear();
                next_input = ids.clone();
            } else {
                next_input = vec![token];
            }
        }
        let generated = &ids[suppress_at.min(ids.len())..];
        let decode = |tokens: &[i64]| -> Result<String> {
            let list: Vec<u32> = tokens.iter().map(|t| *t as u32).collect();
            self.tokenizer.decode(&list, true).map_err(|e| anyhow!("Metin çözülemedi: {e}"))
        };
        let text_tokens: Vec<i64> = generated.iter().copied().filter(|t| *t < timestamp_begin && *t != eos).collect();
        let full = decode(&text_tokens)?;
        let mut chunks = Vec::new();
        if o.timestamps {
            let mut start = 0.0;
            let mut buffer: Vec<i64> = Vec::new();
            for token in generated {
                if *token >= timestamp_begin {
                    if !buffer.is_empty() {
                        chunks.push((start, decode(&buffer)?));
                        buffer.clear();
                    }
                    start = (*token - timestamp_begin) as f64 * 0.02;
                } else if *token != eos {
                    buffer.push(*token);
                }
            }
            if !buffer.is_empty() {
                chunks.push((start, decode(&buffer)?));
            }
        }
        Ok(WhisperOutput { text: full, chunks })
    }
}

// ---- Dosyadan söz çıkarma ------------------------------------------------------------------------
fn run_ffmpeg_pcm(args: &[String], input: Option<&[u8]>) -> Result<Vec<f32>> {
    let mut cmd = std::process::Command::new(ffmpeg());
    cmd.args(args).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).stdin(if input.is_some() { std::process::Stdio::piped() } else { std::process::Stdio::null() });
    crate::util::hide_console_std(&mut cmd);
    let mut child = cmd.spawn().context("ffmpeg not found")?;
    let writer = input.map(|bytes| {
        let mut stdin = child.stdin.take().unwrap();
        let data = bytes.to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&data);
        })
    });
    let out = child.wait_with_output()?;
    if let Some(handle) = writer {
        let _ = handle.join();
    }
    if !out.status.success() && out.stdout.is_empty() {
        let message = String::from_utf8_lossy(&out.stderr);
        let tail: String = message.chars().rev().take(500).collect::<Vec<_>>().into_iter().rev().collect();
        bail!("ffmpeg çözümleme başarısız: {tail}");
    }
    Ok(out.stdout.chunks_exact(4).map(|c| f32::from_le_bytes(c.try_into().unwrap())).collect())
}

fn decode_file(path: &str, rate: usize, limit_seconds: Option<usize>) -> Result<Vec<f32>> {
    let mut args = vec!["-v".to_string(), "error".to_string()];
    if let Some(limit) = limit_seconds {
        args.extend(["-t".to_string(), limit.to_string()]);
    }
    args.extend(["-i".to_string(), path.to_string(), "-ac".to_string(), "1".to_string(), "-ar".to_string(), rate.to_string(), "-f".to_string(), "f32le".to_string(), "pipe:1".to_string()]);
    run_ffmpeg_pcm(&args, None)
}

fn detect_song_language(samples: &[f32], whisper: &mut Whisper) -> Option<String> {
    let total = samples.len() as f64 / SAMPLE_RATE as f64;
    if total < 8.0 {
        return None;
    }
    let probe_start = js_round((20f64).min(total / 4.0) * SAMPLE_RATE as f64) as usize;
    let probe_len = (SAMPLE_RATE * 12).min(samples.len() - probe_start);
    if probe_len < SAMPLE_RATE * 5 {
        return None;
    }
    let probe = &samples[probe_start..probe_start + probe_len];
    for (name, code) in [("turkish", "tr"), ("english", "en")] {
        let options = WhisperOptions { language: Some(name.to_string()), timestamps: false, repetition_penalty: Some(1.3), no_repeat_ngram: Some(3) };
        let Ok(result) = transcribe_with_fallback(whisper, probe, &options) else { continue };
        let text = result.text.trim();
        if text.encode_utf16().count() < 15 {
            continue;
        }
        if crate::ai_lyrics::detect_text_language(text).as_deref() == Some(code) {
            return Some(name.to_string());
        }
    }
    None
}

fn language_name(code: &str) -> Option<&'static str> {
    Some(match code {
        "tr" => "turkish",
        "en" => "english",
        "hu" => "hungarian",
        "ru" => "russian",
        _ => return None,
    })
}

fn is_non_speech(line: &str) -> bool {
    let bytes = line.as_bytes();
    bytes.len() >= 2 && matches!(bytes[0], b'(' | b'[') && matches!(bytes[bytes.len() - 1], b')' | b']')
}

fn transcribe_file(task: &J, emit: &dyn Fn(J)) -> Result<J> {
    dispose_translator();
    let options = task.get("options").cloned().unwrap_or(json!({}));
    let model = opt_text(&options, "modelName").unwrap_or_else(|| "base".into());
    let low_power = crate::util::flag(&options, "lowPower");
    let samples = decode_file(text(task, "filePath"), SAMPLE_RATE, None)?;
    let whisper = get_whisper(&model)?;
    let mut guard = whisper.lock();
    let language = detect_song_language(&samples, &mut guard).or_else(|| language_name(text(task, "languageCode")).map(str::to_string));
    let mut lines: Vec<J> = Vec::new();
    let mut last = String::new();
    let segment_samples = SAMPLE_RATE * 30;
    let total = samples.len().max(1);
    let mut offset = 0;
    while offset < samples.len() {
        let end = samples.len().min(offset + segment_samples);
        let segment = &samples[offset..end];
        let step = (segment.len() / 4000).max(1);
        let (mut sum, mut count) = (0f64, 0);
        for value in segment.iter().step_by(step) {
            sum += *value as f64 * *value as f64;
            count += 1;
        }
        let rms = if count > 0 { (sum / count as f64).sqrt() } else { 0.0 };
        let progress = (js_round(end as f64 / total as f64 * 100.0) as i64).min(100);
        if rms >= 0.0015 {
            let result = transcribe_with_fallback(&mut guard, segment, &WhisperOptions { language: language.clone(), timestamps: true, repetition_penalty: Some(1.3), no_repeat_ngram: Some(3) })?;
            for (start, chunk) in result.chunks {
                let line = sanitize_transcribed_line(&chunk);
                if line.is_empty() || is_non_speech(&line) || line == last {
                    continue;
                }
                last = line.clone();
                lines.push(json!({"startMs": js_round(offset as f64 / SAMPLE_RATE as f64 * 1000.0 + start * 1000.0) as i64, "text": line}));
            }
        }
        emit(json!({"lines": lines, "progress": progress}));
        if low_power && end < samples.len() {
            std::thread::sleep(std::time::Duration::from_millis(250));
        }
        offset += segment_samples;
    }
    drop(guard);
    dispose_whisper();
    Ok(J::Array(lines))
}

// ---- NLLB çevirisi --------------------------------------------------------------------------------
const NLLB: ModelInfo = ModelInfo { repo: "Xenova/nllb-200-distilled-600M", cache: "translate-models" };

struct Translator {
    net: Seq2Seq,
    tokenizer: Tokenizer,
    eos: i64,
    start: i64,
}

static TRANSLATOR: Mutex<Option<Arc<Mutex<Translator>>>> = Mutex::new(None);

pub fn nllb_code(lang: &str) -> Option<&'static str> {
    Some(match lang {
        "tr" => "tur_Latn",
        "en" => "eng_Latn",
        "de" => "deu_Latn",
        "fr" => "fra_Latn",
        "es" => "spa_Latn",
        "it" => "ita_Latn",
        "pt" => "por_Latn",
        "ru" => "rus_Cyrl",
        "ja" => "jpn_Jpan",
        "ko" => "kor_Hang",
        "ar" => "arb_Arab",
        "nl" => "nld_Latn",
        "pl" => "pol_Latn",
        "uk" => "ukr_Cyrl",
        "zh" => "zho_Hans",
        "hi" => "hin_Deva",
        "id" => "ind_Latn",
        "sv" => "swe_Latn",
        "el" => "ell_Grek",
        "hu" => "hun_Latn",
        _ => return None,
    })
}

fn load_translator(gpu: bool) -> Result<Translator> {
    let files = GpuFiles { encoder: "onnx/encoder_model.onnx", decoder: Some("onnx/decoder_model_merged.onnx") };
    let net = load_seq2seq(&NLLB, gpu.then_some(files))?;
    let tokenizer = load_tokenizer(&NLLB)?;
    let config = read_json(&NLLB, "generation_config.json")?;
    let eos = config.get("eos_token_id").and_then(J::as_i64).unwrap_or(2);
    let start = config.get("decoder_start_token_id").and_then(J::as_i64).unwrap_or(2);
    Ok(Translator { net, tokenizer, eos, start })
}

fn get_translator() -> Result<Arc<Mutex<Translator>>> {
    let mut slot = TRANSLATOR.lock();
    if let Some(found) = slot.as_ref() {
        return Ok(found.clone());
    }
    let arc = Arc::new(Mutex::new(load_translator(true)?));
    *slot = Some(arc.clone());
    Ok(arc)
}

/// GPU çözücüsü hata verirse çeviri yarıda kalmaz; çevirmen CPU çözücüsüyle yeniden kurulur.
fn translate_with_fallback(translator: &mut Translator, text: &str, source: &str, target: &str) -> Result<String> {
    match translator.translate(text, source, target) {
        Err(e) if translator.net.uses_gpu => {
            log::warn!("[ml] GPU'da çeviri başarısız, CPU'ya geçiliyor: {e}");
            remember_gpu_failure(translator.net.repo, &e.to_string());
            *translator = load_translator(false)?;
            translator.translate(text, source, target)
        }
        other => other,
    }
}

fn dispose_translator() {
    *TRANSLATOR.lock() = None;
}

impl Translator {
    fn translate(&self, source_text: &str, source: &str, target: &str) -> Result<String> {
        let (src, tgt) = (nllb_code(source).ok_or_else(|| anyhow!("Desteklenmeyen dil: {source}"))?, nllb_code(target).ok_or_else(|| anyhow!("Desteklenmeyen dil: {target}"))?);
        let token = |name: &str| self.tokenizer.token_to_id(name).map(|i| i as i64).ok_or_else(|| anyhow!("Dil belirteci bulunamadı: {name}"));
        let encoded = self.tokenizer.encode(source_text, false).map_err(|e| anyhow!("Metin kodlanamadı: {e}"))?;
        let mut input: Vec<i64> = vec![token(src)?];
        input.extend(encoded.get_ids().iter().map(|i| *i as i64));
        input.push(self.eos);
        let forced = token(tgt)?;
        let shape = vec![1i64, input.len() as i64];
        let ids_tensor = Value::from_array((shape.clone(), input.clone()))?;
        let mask: DynValue = Value::from_array((shape.clone(), vec![1i64; input.len()]))?.into_dyn();
        let mask_for_encoder = Value::from_array((shape, vec![1i64; input.len()]))?;
        let mut encoded_out = self.net.encoder.run(ort::inputs!["input_ids" => ids_tensor, "attention_mask" => mask_for_encoder]?)?;
        let hidden = encoded_out.remove("last_hidden_state").ok_or_else(|| anyhow!("Kodlayıcı çıktısı yok."))?;
        let words = source_text.split_whitespace().count() as f64;
        let max_new = (js_round(words * 2.8) as usize + 16).max(36).min(128);
        let mut ids = vec![self.start];
        let mut past = HashMap::new();
        let mut next_input = ids.clone();
        for step in 0..max_new {
            let mut logits = self.net.step(&next_input, &hidden, Some(&mask), &mut past)?;
            repetition_penalty(&mut logits, &ids, 1.25);
            for banned in banned_ngram_tokens(&ids, 3) {
                logits[banned as usize] = f32::NEG_INFINITY;
            }
            let next = if step == 0 { forced } else { argmax(&logits) };
            ids.push(next);
            if next == self.eos {
                break;
            }
            if self.net.full_recompute {
                past.clear();
                next_input = ids.clone();
            } else {
                next_input = vec![next];
            }
        }
        let list: Vec<u32> = ids.iter().map(|t| *t as u32).collect();
        self.tokenizer.decode(&list, true).map_err(|e| anyhow!("Metin çözülemedi: {e}"))
    }
}

fn translate_lines(task: &J, emit: &dyn Fn(J)) -> Result<J> {
    dispose_whisper();
    let lines = task.get("lines").and_then(J::as_array).cloned().unwrap_or_default();
    let (source, target) = (text(task, "sourceLang"), text(task, "targetLang"));
    if lines.is_empty() || source == target {
        return Ok(lines.iter().map(|l| l.get("text").cloned().unwrap_or(J::Null)).collect());
    }
    let translator = get_translator()?;
    let mut guard = translator.lock();
    let groups: Vec<Vec<String>> = lines.iter().map(|l| split_text_for_translation(text(l, "text"), 220)).collect();
    let total: usize = groups.iter().map(Vec::len).sum();
    let mut seen: HashMap<String, String> = HashMap::new();
    let mut done = 0;
    let mut out = Vec::with_capacity(groups.len());
    for group in &groups {
        let mut parts = Vec::with_capacity(group.len());
        for segment in group {
            done += 1;
            let key = segment.trim().to_string();
            if key.is_empty() {
                parts.push(String::new());
                continue;
            }
            if let Some(cached) = seen.get(&key) {
                parts.push(cached.clone());
                continue;
            }
            let raw = translate_with_fallback(&mut guard, segment, source, target)?;
            let cleaned = sanitize_translation_line(if raw.is_empty() { segment } else { &raw }, segment, target);
            seen.insert(key, cleaned.clone());
            parts.push(cleaned);
            emit(json!({"progress": (js_round(done as f64 / total as f64 * 100.0) as i64).min(100), "current": done, "total": total}));
        }
        out.push(json!(parts.join(" ")));
    }
    Ok(J::Array(out))
}

// ---- Sesli komut ----------------------------------------------------------------------------------
const INTENT: ModelInfo = ModelInfo { repo: "Xenova/paraphrase-multilingual-MiniLM-L12-v2", cache: "voice-intent-models" };
const INTENT_THRESHOLD: f32 = 0.55;

const COMMAND_KEYWORDS: [(&str, &[&[&str]]); 12] = [
    ("volumeUp", &[&["ses", "aç"], &["ses", "artır"], &["ses", "yükselt"], &["sesi", "yukarı"], &["volume", "up"], &["louder"], &["turn", "up"], &["raise", "volume"], &["increase", "volume"]]),
    ("volumeDown", &[&["ses", "kıs"], &["ses", "azalt"], &["ses", "düşür"], &["sesi", "aşağı"], &["volume", "down"], &["quieter"], &["turn", "down"], &["lower", "volume"], &["decrease", "volume"]]),
    ("mute", &[&["ses", "kapat"], &["sessize", "al"], &["sessiz"], &["mute"], &["silence"], &["no", "sound"]]),
    ("favorite", &[&["favori"], &["favorile"], &["beğen"], &["kalp"], &["sevdim"], &["favorite"], &["like", "this"], &["add", "to", "favorites"], &["heart"]]),
    ("shuffle", &[&["karışık", "çal"], &["karıştır"], &["rastgele"], &["shuffle"], &["random"], &["mix"]]),
    ("repeat", &[&["tekrar", "et"], &["tekrarla"], &["döngü"], &["repeat"], &["loop"], &["replay"]]),
    ("sleepTimer", &[&["uyku", "zamanlayıcı"], &["uyku", "modu"], &["sleep", "timer"], &["sleep", "mode"]]),
    ("miniPlayer", &[&["mini", "oynatıcı"], &["küçük", "pencere"], &["mini", "player"], &["small", "window"]]),
    ("karaoke", &[&["karaoke"], &["tam", "ekran"], &["fullscreen"], &["full", "screen"]]),
    ("next", &[&["sonraki"], &["sıradaki"], &["geç", "bunu"], &["diğer", "şarkı"], &["next"], &["skip"], &["forward"]]),
    ("prev", &[&["önceki"], &["geri", "al"], &["geri", "dön"], &["bir", "önceki"], &["previous"], &["go", "back"], &["last", "song"]]),
    ("playPause", &[&["duraklat"], &["durdur"], &["oynat"], &["başlat"], &["devam", "et"], &["çal", "bunu"], &["müziği", "çal"], &["play"], &["pause"], &["resume"], &["stop"], &["start"]]),
];

const ACTION_EXAMPLES: [(&str, &[&str]); 12] = [
    ("playPause", &["müziği duraklat", "şarkıyı oynat", "çalmayı başlat ya da durdur", "devam et", "pause the music", "play the song", "start or stop the playback"]),
    ("next", &["sonraki şarkıya geç", "bir sonraki parçayı çal", "bu şarkıyı geç", "skip to the next song", "play the next track", "move to the next song"]),
    ("prev", &["önceki şarkıya dön", "bir öncekine geç", "az önceki şarkıyı tekrar çal", "go back to the previous song", "play the last track again"]),
    ("volumeUp", &["sesi yükselt", "sesi biraz artırır mısın", "daha yüksek sesle çal", "increase the volume", "make it louder", "turn the sound up"]),
    ("volumeDown", &["sesi kıs", "sesi biraz azalt", "daha kısık sesle çal", "çok yüksek sesle çalıyor kısar mısın", "lower the volume", "make it quieter", "turn the sound down", "this is way too loud"]),
    ("mute", &["sesi tamamen kapat", "sessize al", "hiç ses istemiyorum", "mute the sound", "turn off the audio completely"]),
    ("favorite", &["bu şarkıyı favorilere ekle", "bunu çok beğendim", "bu parçayı kaydet", "add this song to my favorites", "i really like this song"]),
    ("shuffle", &["şarkıları karışık çal", "rastgele sırayla dinlemek istiyorum", "shuffle the playlist", "play the songs in random order"]),
    ("repeat", &["bu şarkıyı tekrar tekrar çal", "döngüye al", "bitince yeniden başlasın", "bu parçayı bir daha dinlemek istiyorum", "repeat this song", "loop the current track", "i want to listen to this again"]),
    ("sleepTimer", &["uyku zamanlayıcısını başlat", "belirli bir süre sonra otomatik kapansın", "start the sleep timer", "turn off the music automatically later"]),
    ("miniPlayer", &["küçük oynatıcı penceresini aç", "mini görünüme geç", "open the mini player", "switch to the small floating window"]),
    ("karaoke", &["karaoke görünümüne geç", "tam ekran sözleri göster", "büyük ekranda söz göster", "switch to karaoke view", "show the lyrics in fullscreen"]),
];

pub fn match_voice_command(input: &str) -> Option<&'static str> {
    let normalized = crate::records::lower_tr(input.trim());
    if normalized.is_empty() {
        return None;
    }
    COMMAND_KEYWORDS.iter().find(|(_, groups)| groups.iter().any(|group| group.iter().all(|word| normalized.contains(word)))).map(|(action, _)| *action)
}

struct Embedder {
    session: Session,
    tokenizer: Tokenizer,
    prototypes: Option<Vec<(&'static str, Vec<f32>)>>,
}

static EMBEDDER: Mutex<Option<Arc<Mutex<Embedder>>>> = Mutex::new(None);

fn get_embedder() -> Result<Arc<Mutex<Embedder>>> {
    let mut slot = EMBEDDER.lock();
    if let Some(found) = slot.as_ref() {
        return Ok(found.clone());
    }
    let mut session = None;
    if wants_gpu() {
        session = ensure_file(&INTENT, "onnx/model.onnx").and_then(|p| dml_session(&p)).ok();
    }
    let session = match session {
        Some(s) => s,
        None => match load_cpu_with_repair(&INTENT, "onnx/model_quantized.onnx") {
            Ok(s) => s,
            Err(_) => load_cpu_with_repair(&INTENT, "onnx/model.onnx")?,
        },
    };
    let tokenizer = load_tokenizer(&INTENT)?;
    let arc = Arc::new(Mutex::new(Embedder { session, tokenizer, prototypes: None }));
    *slot = Some(arc.clone());
    Ok(arc)
}

pub fn mean_pool_normalize(hidden: &[f32], mask: &[i64], dim: usize) -> Vec<f32> {
    let mut out = vec![0f64; dim];
    let mut count = 0f64;
    for (t, m) in mask.iter().enumerate() {
        if *m != 0 {
            count += 1.0;
            for d in 0..dim {
                out[d] += hidden[t * dim + d] as f64;
            }
        }
    }
    if count > 0.0 {
        out.iter_mut().for_each(|v| *v /= count);
    }
    let norm = out.iter().map(|v| v * v).sum::<f64>().sqrt();
    let norm = if norm > 0.0 { norm } else { 1.0 };
    out.iter().map(|v| (*v / norm) as f32).collect()
}

impl Embedder {
    fn embed(&self, input: &str) -> Result<Vec<f32>> {
        let encoded = self.tokenizer.encode(input, true).map_err(|e| anyhow!("Metin kodlanamadı: {e}"))?;
        let ids: Vec<i64> = encoded.get_ids().iter().map(|i| *i as i64).collect();
        let mask: Vec<i64> = encoded.get_attention_mask().iter().map(|i| *i as i64).collect();
        let types = vec![0i64; ids.len()];
        let shape = vec![1i64, ids.len() as i64];
        let mut inputs: Vec<(Cow<'_, str>, SessionInputValue<'_>)> = Vec::new();
        for input in &self.session.inputs {
            let data = match input.name.as_str() {
                "input_ids" => ids.clone(),
                "attention_mask" => mask.clone(),
                "token_type_ids" => types.clone(),
                other => bail!("Beklenmeyen model girdisi: {other}"),
            };
            let value: DynValue = Value::from_array((shape.clone(), data))?.into_dyn();
            inputs.push((Cow::Owned(input.name.clone()), SessionInputValue::from(value)));
        }
        let outputs = self.session.run(inputs)?;
        let (out_shape, data) = outputs[0].try_extract_raw_tensor::<f32>()?;
        let dim = out_shape[out_shape.len() - 1] as usize;
        Ok(mean_pool_normalize(data, &mask, dim))
    }
}

fn classify_intent(input: &str) -> Result<Option<&'static str>> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let embedder = get_embedder()?;
    let mut guard = embedder.lock();
    if guard.prototypes.is_none() {
        let mut list = Vec::new();
        for (action, examples) in ACTION_EXAMPLES {
            let mut mean: Vec<f64> = Vec::new();
            for example in examples {
                let v = guard.embed(example)?;
                if mean.is_empty() {
                    mean = vec![0.0; v.len()];
                }
                v.iter().enumerate().for_each(|(i, x)| mean[i] += *x as f64);
            }
            let n = examples.len() as f64;
            mean.iter_mut().for_each(|v| *v /= n);
            let norm = mean.iter().map(|v| v * v).sum::<f64>().sqrt();
            let norm = if norm > 0.0 { norm } else { 1.0 };
            list.push((action, mean.iter().map(|v| (*v / norm) as f32).collect::<Vec<f32>>()));
        }
        guard.prototypes = Some(list);
    }
    let query = guard.embed(trimmed)?;
    let protos = guard.prototypes.as_ref().unwrap();
    let mut best = None;
    let mut score = f32::NEG_INFINITY;
    for (action, proto) in protos {
        let s: f32 = proto.iter().zip(&query).map(|(a, b)| a * b).sum();
        if s > score {
            score = s;
            best = Some(*action);
        }
    }
    Ok(best.filter(|_| score >= INTENT_THRESHOLD))
}

fn recognize_voice(task: &J) -> Result<J> {
    use base64::Engine;
    let buffer = base64::engine::general_purpose::STANDARD.decode(text(task, "buffer"))?;
    let decode_at = |rate: usize| run_ffmpeg_pcm(&["-i".to_string(), "pipe:0".to_string(), "-ac".to_string(), "1".to_string(), "-ar".to_string(), rate.to_string(), "-f".to_string(), "f32le".to_string(), "pipe:1".to_string()], Some(&buffer));
    let enhanced = (|| -> Result<Vec<f32>> {
        let samples = decode_at(48000)?;
        let boosted = apply_auto_gain(&denoise_48k(&samples));
        let bytes: Vec<u8> = boosted.iter().flat_map(|v| v.to_le_bytes()).collect();
        run_ffmpeg_pcm(&["-f", "f32le", "-ar", "48000", "-ac", "1", "-i", "pipe:0", "-ar", "16000", "-f", "f32le", "pipe:1"].map(String::from), Some(&bytes))
    })();
    let samples = match enhanced {
        Ok(s) => s,
        Err(_) => decode_at(SAMPLE_RATE)?,
    };
    if (samples.len() as f64) < SAMPLE_RATE as f64 * 0.3 {
        return Ok(json!({"text": "", "action": null}));
    }
    let whisper = get_whisper("base")?;
    let language = language_name(text(task, "languageCode")).unwrap_or("turkish").to_string();
    let result = transcribe_with_fallback(&mut whisper.lock(), &samples, &WhisperOptions { language: Some(language), ..Default::default() })?;
    let spoken = result.text.trim().to_string();
    let action = match_voice_command(&spoken).or_else(|| classify_intent(&spoken).ok().flatten());
    Ok(json!({"text": spoken, "action": action}))
}

// ---- Ritim AI sınıflandırıcısı ---------------------------------------------------------------------
const RHYTHM: ModelInfo = ModelInfo { repo: "Xenova/ast-finetuned-audioset-10-10-0.4593", cache: "rhythm-models" };

struct Classifier {
    session: Session,
    labels: HashMap<String, String>,
    mel_bins: usize,
    max_length: usize,
    normalize: Option<(f64, f64)>,
}

fn load_classifier() -> Result<Classifier> {
    let build = || -> Result<Classifier> {
        let mut session = None;
        if wants_gpu() {
            session = ensure_file(&RHYTHM, "onnx/model.onnx").and_then(|p| dml_session(&p)).ok();
        }
        let session = match session {
            Some(s) => s,
            None => match cpu_session(&ensure_file(&RHYTHM, "onnx/model_quantized.onnx")?) {
                Ok(s) => s,
                Err(e) if CORRUPT.is_match(&e.to_string()) => return Err(e),
                Err(_) => cpu_session(&ensure_file(&RHYTHM, "onnx/model.onnx")?)?,
            },
        };
        let config = read_json(&RHYTHM, "config.json")?;
        let pre = read_json(&RHYTHM, "preprocessor_config.json")?;
        let labels = config.get("id2label").and_then(J::as_object).map(|m| m.iter().map(|(k, v)| (k.clone(), crate::records::js_string(v))).collect()).unwrap_or_default();
        let normalize = if crate::util::flag(&pre, "do_normalize") { Some((pre.get("mean").and_then(J::as_f64).unwrap_or(0.0), pre.get("std").and_then(J::as_f64).unwrap_or(1.0))) } else { None };
        Ok(Classifier { session, labels, mel_bins: pre.get("num_mel_bins").and_then(J::as_u64).unwrap_or(128) as usize, max_length: pre.get("max_length").and_then(J::as_u64).unwrap_or(1024) as usize, normalize })
    };
    build().map_err(|e| {
        if CORRUPT.is_match(&e.to_string()) {
            let _ = std::fs::remove_dir_all(user_data().join(RHYTHM.cache));
            return anyhow!("Ritim AI modeli bozulmus veya yarim inmis; bozuk onbellek temizlendi. Lutfen tekrar deneyin.");
        }
        e
    })
}

impl Classifier {
    fn top(&self, clip: &[f32], k: usize) -> Result<Vec<(String, f64)>> {
        let features = ast_features(clip, self.mel_bins, self.max_length, self.normalize);
        let tensor = Value::from_array((vec![1i64, self.max_length as i64, self.mel_bins as i64], features))?;
        let outputs = self.session.run(ort::inputs![tensor]?)?;
        let (_, logits) = outputs[0].try_extract_raw_tensor::<f32>()?;
        let max = logits.iter().fold(f32::NEG_INFINITY, |m, v| m.max(*v)) as f64;
        let total: f64 = logits.iter().map(|v| (*v as f64 - max).exp()).sum();
        let mut scored: Vec<(usize, f64)> = logits.iter().enumerate().map(|(i, v)| (i, (*v as f64 - max).exp() / total)).collect();
        scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        Ok(scored.into_iter().take(k).map(|(i, s)| (self.labels.get(&i.to_string()).cloned().unwrap_or_else(|| format!("LABEL_{i}")), s)).collect())
    }
}

/// AudioSet etiketlerini sahne enstrümanlarına ve türlerine eşler.
pub fn map_audioset_labels(predictions: &[(String, f64)]) -> J {
    const INSTRUMENTS: [&str; 7] = ["electric_guitar", "acoustic_guitar", "drums", "cajon", "bass", "synth", "turntable"];
    const GENRES: [&str; 4] = ["rock", "electronic", "hiphop", "acoustic"];
    let mut inst = [0f64; 7];
    let mut genre = [0f64; 4];
    let idx = |name: &str| INSTRUMENTS.iter().position(|n| *n == name).unwrap();
    let gen = |name: &str| GENRES.iter().position(|n| *n == name).unwrap();
    macro_rules! rx {
        ($p:expr) => {{
            static R: LazyLock<Regex> = LazyLock::new(|| Regex::new($p).unwrap());
            &*R
        }};
    }
    let mut tags = Vec::new();
    for (raw, score) in predictions {
        let label = raw.to_lowercase();
        let score = *score;
        if score < 0.03 {
            continue;
        }
        if tags.len() < 6 {
            tags.push(json!({"label": raw, "score": crate::util::num(js_round(score * 100.0) / 100.0)}));
        }
        if rx!(r"electric guitar|heavy metal|punk rock|grunge|power chord").is_match(&label) {
            inst[idx("electric_guitar")] += score * 1.4;
            genre[gen("rock")] += score * 1.3;
        } else if rx!(r"acoustic guitar|classical guitar|banjo|ukulele|mandolin|plucked string").is_match(&label) {
            inst[idx("acoustic_guitar")] += score * 1.4;
            genre[gen("acoustic")] += score * 1.2;
        } else if rx!(r"(?-u:\b)guitar(?-u:\b)").is_match(&label) {
            inst[idx("electric_guitar")] += score * 0.7;
            inst[idx("acoustic_guitar")] += score * 0.5;
        }
        if rx!(r"drum kit|snare drum|bass drum|hi-hat|cymbal|timpani|drum roll|(?-u:\b)drum(?-u:\b)").is_match(&label) && !label.contains("drum machine") {
            inst[idx("drums")] += score * 1.3;
        }
        if rx!(r"(?i)drum machine|beatboxing|electronic drums").is_match(&label) {
            inst[idx("drums")] += score * 1.1;
            inst[idx("turntable")] += score * 0.8;
            genre[gen("electronic")] += score * 0.6;
            genre[gen("hiphop")] += score * 0.6;
        }
        if rx!(r"bongo|conga|tambourine|percussion|marimba|shaker").is_match(&label) {
            inst[idx("cajon")] += score * 1.1;
            genre[gen("acoustic")] += score * 0.4;
        }
        if rx!(r"bass guitar|double bass|(?-u:\b)bass(?-u:\b)").is_match(&label) {
            inst[idx("bass")] += score * 1.3;
        }
        if rx!(r"synthesizer|electronic music|techno|house music|trance|dubstep|electronica|drum and bass|sampler").is_match(&label) {
            inst[idx("synth")] += score * 1.3;
            inst[idx("turntable")] += score * 0.9;
            genre[gen("electronic")] += score * 1.4;
        }
        if rx!(r"scratching|hip hop|rap|trap music").is_match(&label) {
            inst[idx("turntable")] += score * 1.3;
            inst[idx("bass")] += score * 0.7;
            genre[gen("hiphop")] += score * 1.5;
        }
        if rx!(r"rock music|alternative rock|progressive rock|hard rock|pop rock").is_match(&label) {
            genre[gen("rock")] += score * 1.4;
            inst[idx("electric_guitar")] += score * 0.6;
            inst[idx("drums")] += score * 0.6;
        }
        if rx!(r"folk|country|jazz|blues|ballad|lullaby|piano|electric piano|keyboard").is_match(&label) {
            genre[gen("acoustic")] += score * 1.1;
        }
    }
    let mut best: Option<&str> = None;
    let mut best_score = 0.08;
    for (i, name) in GENRES.iter().enumerate() {
        if genre[i] > best_score {
            best_score = genre[i];
            best = Some(name);
        }
    }
    let mut chosen: Vec<(&str, f64)> = INSTRUMENTS.iter().enumerate().map(|(i, n)| (*n, inst[i])).filter(|(_, s)| *s >= 0.08).collect();
    chosen.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let mut names: Vec<&str> = chosen.iter().map(|(n, _)| *n).collect();
    if !names.is_empty() && !names.contains(&"drums") && !names.contains(&"cajon") {
        names.push(if best == Some("acoustic") { "cajon" } else { "drums" });
    }
    if !names.is_empty() && !names.contains(&"bass") {
        names.push("bass");
    }
    json!({"genre": best, "instruments": names, "tags": tags})
}

fn classify_instruments(samples: &[f32], rate: f64) -> Result<Option<J>> {
    let duration = samples.len() as f64 / rate;
    if duration < 2.0 {
        return Ok(None);
    }
    let classifier = load_classifier()?;
    let window = duration.min(8.0);
    let t1 = (duration * 0.32 - window / 2.0).max(0.0);
    let mut merged: Vec<(String, f64)> = classifier.top(&resample_slice(samples, rate, t1, window, 16000.0), 12)?;
    if duration >= 24.0 {
        let t2 = (duration * 0.65 - window / 2.0).max(0.0);
        for (label, score) in classifier.top(&resample_slice(samples, rate, t2, window, 16000.0), 12)? {
            match merged.iter_mut().find(|(l, _)| *l == label) {
                Some(e) => e.1 += score,
                None => merged.push((label, score)),
            }
        }
        merged.iter_mut().for_each(|e| e.1 *= 0.5);
    }
    merged.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    Ok(Some(map_audioset_labels(&merged)))
}

fn analyze_rhythm(task: &J, emit: &dyn Fn(J)) -> Result<J> {
    use crate::rhythm::{analyze_pcm, DEFAULT_SAMPLE_RATE, MAX_ANALYZE_SECONDS};
    emit(json!({"stage": "decode", "percent": 15}));
    let samples = decode_file(text(task, "filePath"), DEFAULT_SAMPLE_RATE, Some(MAX_ANALYZE_SECONDS))?;
    emit(json!({"stage": "dsp", "percent": 55}));
    let mut beatmap = analyze_pcm(&samples, DEFAULT_SAMPLE_RATE, task.get("meta").unwrap_or(&J::Null));
    if crate::util::flag(task, "useAi") {
        emit(json!({"stage": "ai", "percent": 80}));
        match classify_instruments(&samples, DEFAULT_SAMPLE_RATE as f64) {
            Ok(Some(result)) if result["instruments"].as_array().map(|i| !i.is_empty()).unwrap_or(false) => {
                beatmap["instruments"] = result["instruments"].clone();
                if crate::util::truthy(&result["genre"]) {
                    beatmap["genre"] = result["genre"].clone();
                }
                beatmap["aiTags"] = result["tags"].clone();
                beatmap["aiClassified"] = json!(true);
            }
            Ok(_) => {}
            Err(e) => beatmap["aiError"] = json!(e.to_string()),
        }
    }
    emit(json!({"stage": "done", "percent": 100}));
    Ok(beatmap)
}

fn preload_models(task: &J) -> Result<J> {
    let models: Vec<&str> = task.get("models").and_then(J::as_array).map(|m| m.iter().filter_map(J::as_str).collect()).unwrap_or_default();
    let mut results = json!({});
    if models.contains(&"whisper") {
        get_whisper(opt_text(task, "modelName").as_deref().unwrap_or("base"))?;
        dispose_whisper();
        results["whisper"] = json!(true);
    }
    if models.contains(&"translate") {
        translate_with_fallback(&mut get_translator()?.lock(), "merhaba", "tr", "en")?;
        dispose_translator();
        results["translate"] = json!(true);
    }
    if models.contains(&"voiceIntent") {
        classify_intent("sonraki şarkı")?;
        results["voiceIntent"] = json!(true);
    }
    if models.contains(&"rhythm") {
        load_classifier()?;
        results["rhythm"] = json!(true);
    }
    Ok(results)
}

fn handle_task(task: &J, emit: &dyn Fn(J)) -> Result<J> {
    match text(task, "type") {
        "transcribeFile" => transcribe_file(task, emit),
        "translateLines" => translate_lines(task, emit),
        "recognizeVoiceCommand" => recognize_voice(task),
        "preloadModels" => preload_models(task),
        "analyzeRhythm" => analyze_rhythm(task, emit),
        other => bail!("Bilinmeyen görev türü: {other}"),
    }
}

fn write_line(value: &J) {
    let _guard = OUTPUT.lock();
    let mut out = std::io::stdout().lock();
    let _ = writeln!(out, "{value}");
    let _ = out.flush();
}

fn init_runtime() -> Result<()> {
    let dll = crate::paths::onnxruntime_dir().join("onnxruntime.dll");
    if !dll.exists() {
        bail!("Kurulum dosyası eksik: onnxruntime.dll. Kurulumu yeniden çalıştırın.");
    }
    ort::init_from(dll.to_string_lossy().to_string()).with_name("neptune").commit()?;
    Ok(())
}

/// İşçi süreç: stdin'den JSON satırları alır, stdout'a ilerleme ve sonuç yazar.
pub fn worker_main() {
    let runtime_error = init_runtime().err().map(|e| e.to_string());
    let stdin = std::io::stdin();
    for line in stdin.lock().lines() {
        let Ok(line) = line else { break };
        let Ok(message) = serde_json::from_str::<J>(&line) else { continue };
        let id = message["id"].clone();
        let task = message["task"].clone();
        let runtime_error = runtime_error.clone();
        std::thread::spawn(move || {
            let needs_runtime = !(text(&task, "type") == "analyzeRhythm" && !crate::util::flag(&task, "useAi"));
            let emit_id = id.clone();
            let emit = move |progress: J| write_line(&json!({"id": emit_id, "progress": progress}));
            let result = match &runtime_error {
                Some(e) if needs_runtime => Err(anyhow!(e.clone())),
                _ => handle_task(&task, &emit),
            };
            match result {
                Ok(value) => write_line(&json!({"id": id, "ok": true, "result": value})),
                Err(e) => write_line(&json!({"id": id, "ok": false, "error": format!("{e:#}")})),
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ses_komutu_eslesmesi() {
        assert_eq!(match_voice_command("SESİ biraz AÇ"), Some("volumeUp"));
        assert_eq!(match_voice_command("sesi kıs lütfen"), Some("volumeDown"));
        assert_eq!(match_voice_command("Sonraki şarkı"), Some("next"));
        assert_eq!(match_voice_command("Pause"), Some("playPause"));
        assert_eq!(match_voice_command("alakasız cümle"), None);
        assert_eq!(match_voice_command(""), None);
    }

    #[test]
    fn ngram_yasagi() {
        assert_eq!(banned_ngram_tokens(&[1, 2, 3, 1, 2], 3), vec![3]);
        assert!(banned_ngram_tokens(&[1], 3).is_empty());
        assert!(banned_ngram_tokens(&[1, 2, 3], 3).is_empty());
    }

    #[test]
    fn tekrar_cezasi() {
        let mut logits = vec![2.0, -2.0, 1.0];
        repetition_penalty(&mut logits, &[0, 1, 1], 2.0);
        assert_eq!(logits, vec![1.0, -4.0, 1.0]);
    }

    #[test]
    fn zaman_damgasi_kurali() {
        let rules = TimestampRules { eos: 5, no_timestamps: 6, begin: 7, begin_index: 2, max_initial: 1 };
        let mut logits = vec![9.0; 12];
        rules.apply(&mut logits, &[1, 2]);
        assert!(logits[6].is_infinite());
        assert!(logits[9].is_infinite() && logits[11].is_infinite());
        // Metinden sonra ilk damga serbest; iki damga art arda geldiyse sıradaki metin olmalı.
        let mut logits = vec![1.0; 12];
        rules.apply(&mut logits, &[1, 2, 8, 9]);
        assert!(logits[7..].iter().all(|v| v.is_infinite()));
    }

    #[test]
    fn ortalama_havuzlama() {
        let out = mean_pool_normalize(&[3.0, 0.0, 0.0, 4.0, 99.0, 99.0], &[1, 1, 0], 2);
        assert!((out[0] - 0.6).abs() < 1e-5);
        assert!((out[1] - 0.8).abs() < 1e-5);
    }

    #[test]
    fn audioset_esleme() {
        let out = map_audioset_labels(&[("Electric guitar".to_string(), 0.5), ("Rock music".to_string(), 0.3), ("kısık".to_string(), 0.01)]);
        assert_eq!(out["genre"], "rock");
        assert_eq!(out["instruments"][0], "electric_guitar");
        assert!(out["instruments"].as_array().unwrap().iter().any(|i| i == "drums"));
        assert!(out["instruments"].as_array().unwrap().iter().any(|i| i == "bass"));
        assert_eq!(out["tags"].as_array().unwrap().len(), 2);
        assert_eq!(map_audioset_labels(&[])["instruments"], json!([]));
    }

    #[test]
    fn dil_kodlari() {
        assert_eq!(nllb_code("tr"), Some("tur_Latn"));
        assert_eq!(nllb_code("xx"), None);
        assert_eq!(whisper_model("olmayan").0, "base");
        assert_eq!(whisper_model("large-v3-turbo").1.cache, "whisper-models-medium");
    }

    #[test]
    fn gpu_hata_hafizasi_model_ve_kart_bazinda() {
        let dir = std::env::temp_dir().join(format!("neptune-gpu-state-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_var("NEPTUNE_ML_USER_DATA", &dir);
        std::env::set_var("NEPTUNE_ML_GPU_NAME", "Deneme Kart");
        assert!(!gpu_known_bad("Xenova/whisper-medium"));
        remember_gpu_failure("Xenova/whisper-medium", "887A0005");
        assert!(gpu_known_bad("Xenova/whisper-medium"));
        assert!(!gpu_known_bad("Xenova/whisper-base"));
        std::env::set_var("NEPTUNE_ML_GPU_NAME", "Baska Kart");
        assert!(!gpu_known_bad("Xenova/whisper-medium"));
        std::env::remove_var("NEPTUNE_ML_USER_DATA");
        std::env::remove_var("NEPTUNE_ML_GPU_NAME");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sozsuz_satir() {
        assert!(is_non_speech("(Müzik)"));
        assert!(is_non_speech("[whistling]"));
        assert!(!is_non_speech("gerçek söz"));
    }
}
