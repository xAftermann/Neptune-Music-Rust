//! AI işçi sürecinin istemcisi. Ağır işler ayrı süreçte çalışır; boşta kalınca süreç kapanır ve
//! ONNX model belleği işletim sistemine tamamen geri döner.
use crate::events;
use crate::settings;
use crate::util::{flag, opt_text, J};
use anyhow::{anyhow, Result};
use futures_util::future::{FutureExt, Shared};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::HashMap;
use std::process::Stdio;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, LazyLock};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::{oneshot, Semaphore};

pub const WORKER_FLAG: &str = "--ml-worker";
const IDLE_TIMEOUT_MS: u64 = 60_000;
const SHORT_IDLE_MS: u64 = 2_000;

pub type OnProgress = Arc<dyn Fn(J) + Send + Sync>;
type TaskResult = std::result::Result<J, String>;
type SharedTask = Shared<futures_util::future::BoxFuture<'static, TaskResult>>;

struct Pending {
    done: oneshot::Sender<TaskResult>,
    progress: Option<OnProgress>,
}

#[derive(Default)]
struct Worker {
    child: Option<Child>,
    stdin: Option<Arc<tokio::sync::Mutex<ChildStdin>>>,
    generation: u64,
    idle_token: u64,
}

static WORKER: LazyLock<Mutex<Worker>> = LazyLock::new(Default::default);
static PENDING: LazyLock<Mutex<HashMap<u64, Pending>>> = LazyLock::new(Default::default);
static KEYED: LazyLock<Mutex<HashMap<String, SharedTask>>> = LazyLock::new(Default::default);
static SEQ: AtomicU64 = AtomicU64::new(0);
static POOL: LazyLock<Semaphore> = LazyLock::new(|| Semaphore::new(2));

fn fail_all(message: &str) {
    let drained: Vec<Pending> = PENDING.lock().drain().map(|(_, p)| p).collect();
    for pending in drained {
        let _ = pending.done.send(Err(message.to_string()));
    }
}

pub fn shutdown_worker() {
    let child = {
        let mut w = WORKER.lock();
        w.generation += 1;
        w.idle_token += 1;
        w.stdin = None;
        w.child.take()
    };
    if let Some(mut child) = child {
        let _ = child.start_kill();
    }
    fail_all("AI yardımcı süreci kapatıldı.");
}

/// Seçilen kartın güncel DXGI numarası; kart adı bulunamazsa kayıtlı numara kullanılır.
fn gpu_device_for(s: &J) -> i64 {
    let stored = s.get("aiGpuDeviceId").and_then(J::as_i64).unwrap_or(0).max(0);
    crate::gpu::resolve_device_id(s.get("aiGpuName").and_then(J::as_str).unwrap_or(""), stored)
}

fn ensure_worker() -> Result<Arc<tokio::sync::Mutex<ChildStdin>>> {
    let mut w = WORKER.lock();
    if let Some(stdin) = &w.stdin {
        return Ok(stdin.clone());
    }
    let s = settings::get_all();
    let exe = std::env::current_exe()?;
    let mut cmd = Command::new(exe);
    cmd.arg(WORKER_FLAG)
        .env("NEPTUNE_ML_USER_DATA", crate::paths::user_data())
        .env("NEPTUNE_ML_FFMPEG", crate::paths::ffmpeg())
        .env("NEPTUNE_ML_DEVICE", opt_text(&s, "aiDevice").unwrap_or_else(|| "gpu".into()))
        .env("NEPTUNE_ML_GPU_DEVICE_ID", gpu_device_for(&s).to_string())
        .env("NEPTUNE_ML_GPU_NAME", s.get("aiGpuName").and_then(J::as_str).unwrap_or(""))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true);
    crate::util::hide_console(&mut cmd);
    let mut child = cmd.spawn()?;
    let stdin = Arc::new(tokio::sync::Mutex::new(child.stdin.take().ok_or_else(|| anyhow!("AI süreci girişi açılamadı."))?));
    let stdout = child.stdout.take().ok_or_else(|| anyhow!("AI süreci çıkışı açılamadı."))?;
    w.generation += 1;
    let generation = w.generation;
    w.child = Some(child);
    w.stdin = Some(stdin.clone());
    tauri::async_runtime::spawn(async move {
        let mut lines = BufReader::new(stdout).lines();
        while let Ok(Some(line)) = lines.next_line().await {
            let Ok(message) = serde_json::from_str::<J>(&line) else { continue };
            let Some(id) = message.get("id").and_then(J::as_u64) else { continue };
            if let Some(progress) = message.get("progress") {
                let callback = PENDING.lock().get(&id).and_then(|p| p.progress.clone());
                if let Some(callback) = callback {
                    callback(progress.clone());
                }
                continue;
            }
            if let Some(pending) = PENDING.lock().remove(&id) {
                let result = if flag(&message, "ok") { Ok(message.get("result").cloned().unwrap_or(J::Null)) } else { Err(opt_text(&message, "error").unwrap_or_else(|| "AI işlemi başarısız.".into())) };
                let _ = pending.done.send(result);
            }
        }
        let mut w = WORKER.lock();
        if w.generation == generation {
            w.child = None;
            w.stdin = None;
            drop(w);
            fail_all("AI yardımcı süreci beklenmedik biçimde kapandı.");
        }
    });
    Ok(stdin)
}

fn schedule_idle_shutdown(delay_ms: u64) {
    let token = {
        let mut w = WORKER.lock();
        w.idle_token += 1;
        w.idle_token
    };
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
        if WORKER.lock().idle_token != token {
            return;
        }
        if PENDING.lock().is_empty() {
            shutdown_worker();
        } else {
            schedule_idle_shutdown(delay_ms);
        }
    });
}

async fn run_raw(task: J, progress: Option<OnProgress>, idle_ms: u64) -> TaskResult {
    let limit = settings::get("aiConcurrency").as_u64().unwrap_or(1).clamp(1, 2) as u32;
    let _permit = POOL.acquire_many(3 - limit).await.map_err(|e| e.to_string())?;
    let stdin = ensure_worker().map_err(|e| e.to_string())?;
    let id = SEQ.fetch_add(1, Ordering::SeqCst) + 1;
    let (tx, rx) = oneshot::channel();
    PENDING.lock().insert(id, Pending { done: tx, progress });
    let line = json!({"id": id, "task": task}).to_string();
    let written = {
        let mut guard = stdin.lock().await;
        match guard.write_all(line.as_bytes()).await {
            Ok(()) => guard.write_all(b"\n").await,
            Err(e) => Err(e),
        }
    };
    if let Err(e) = written {
        PENDING.lock().remove(&id);
        return Err(e.to_string());
    }
    let result = rx.await.unwrap_or_else(|_| Err("AI yardımcı süreci kapatıldı.".to_string()));
    schedule_idle_shutdown(idle_ms);
    result
}

/// Aynı anahtarlı görev sürüyorsa yenisi başlatılmaz, sonucu paylaşılır.
async fn run_task(task: J, progress: Option<OnProgress>, idle_ms: u64, key: Option<String>) -> Result<J> {
    let Some(key) = key else {
        return run_raw(task, progress, idle_ms).await.map_err(|e| anyhow!(e));
    };
    let shared = {
        let mut keyed = KEYED.lock();
        keyed.entry(key.clone()).or_insert_with(|| run_raw(task, progress, idle_ms).boxed().shared()).clone()
    };
    let result = shared.await;
    KEYED.lock().remove(&key);
    result.map_err(|e| anyhow!(e))
}

pub async fn transcribe_file(file: &str, language: Option<&str>, options: J, progress: Option<OnProgress>) -> Result<J> {
    let model = opt_text(&options, "modelName").unwrap_or_else(|| "base".into());
    run_task(json!({"type": "transcribeFile", "filePath": file, "languageCode": language, "options": options}), progress, SHORT_IDLE_MS, Some(format!("transcribe:{file}:{model}"))).await
}

pub async fn translate_lines(lines: &[J], source: &str, target: &str, progress: Option<OnProgress>) -> Result<J> {
    run_task(json!({"type": "translateLines", "lines": lines, "sourceLang": source, "targetLang": target}), progress, SHORT_IDLE_MS, None).await
}

pub async fn recognize_voice_command(buffer: Vec<u8>, language: Option<&str>) -> Result<J> {
    use base64::Engine;
    let encoded = base64::engine::general_purpose::STANDARD.encode(buffer);
    run_task(json!({"type": "recognizeVoiceCommand", "buffer": encoded, "languageCode": language}), None, IDLE_TIMEOUT_MS, None).await
}

pub async fn preload_models(models: &[String], model_name: &str) -> Result<J> {
    run_task(json!({"type": "preloadModels", "models": models, "modelName": model_name}), None, SHORT_IDLE_MS, Some(format!("preload:{model_name}:{}", models.join(",")))).await
}

pub async fn analyze_rhythm(file: &str, meta: &J, use_ai: bool) -> Result<J> {
    let idle = if use_ai { SHORT_IDLE_MS } else { IDLE_TIMEOUT_MS };
    run_task(json!({"type": "analyzeRhythm", "filePath": file, "meta": meta, "useAi": use_ai}), None, idle, Some(format!("rhythm:{file}:{}", if use_ai { "ai" } else { "dsp" }))).await
}

// ---- Açılışta model hazırlığı ------------------------------------------------------------------
fn whisper_cache(name: &str) -> &'static str {
    crate::ml_worker::whisper_model(name).1.cache
}

fn is_model_cached(folder: &str) -> bool {
    std::fs::read_dir(crate::paths::user_data().join(folder)).map(|mut d| d.next().is_some()).unwrap_or(false)
}

pub async fn maybe_prompt_model_preload() {
    let s = settings::get_all();
    let selected = match s.get("aiModel").and_then(J::as_str) {
        Some(name @ ("base" | "large-v3-turbo" | "large-v3")) => name.to_string(),
        _ => "base".to_string(),
    };
    let mut needed: Vec<String> = Vec::new();
    let mut need = |name: &str| {
        if !needed.iter().any(|n| n == name) {
            needed.push(name.to_string());
        }
    };
    let whisper_ok = is_model_cached(whisper_cache(&selected));
    let translate_ok = is_model_cached("translate-models");
    if flag(&s, "liveLyricsTranscription") && !whisper_ok {
        need("whisper");
    }
    if flag(&s, "bilingualLyrics") && s["lyricsTranslationProvider"] != json!("google") && !translate_ok {
        need("translate");
    }
    if flag(&s, "lyricsOverlayEnabled") && flag(&s, "lyricsOverlayTranslate") && s["lyricsOverlayTranslationProvider"] != json!("google") && !translate_ok {
        need("translate");
    }
    if flag(&s, "voiceCommands") {
        if !whisper_ok {
            need("whisper");
        }
        if !is_model_cached("voice-intent-models") {
            need("voiceIntent");
        }
    }
    if needed.is_empty() {
        return;
    }
    let mut model = selected;
    if needed.iter().any(|n| n == "whisper") && !flag(&s, "aiModelChosen") {
        let info = "Base: RAM 250 MB, VRAM 0 MB, disk 75 MB\nMedium: RAM 850 MB, VRAM 0 MB, disk 780 MB\nLarge v3: RAM 1.6 GB, VRAM 0 MB, disk 1.5 GB";
        let choice = crate::dialogs::ask("AI modelini seç", &format!("Kullanılacak söz tanıma modelini seç.\n\n{info}\n\nBase hızlı ve hafif seçenektir."), ["Base", "Medium", "Large v3"]).await;
        model = match choice.as_str() {
            "Medium" => "large-v3-turbo",
            "Large v3" => "large-v3",
            _ => "base",
        }
        .to_string();
        crate::core::apply_settings_patch(&json!({"aiModel": model, "aiModelChosen": true}));
    }
    let label = match model.as_str() {
        "large-v3-turbo" => "Medium",
        "large-v3" => "Large v3",
        _ => "Base",
    };
    events::main("app:toast", json!({"message": format!("{label} modeli hazırlanıyor…"), "type": "info"}));
    match preload_models(&needed, &model).await {
        Ok(_) => events::main("app:toast", json!({"message": "Yapay zeka modelleri hazır.", "type": "success"})),
        Err(e) => events::main("app:toast", json!({"message": format!("Model indirme başarısız: {e}"), "type": "error"})),
    }
    shutdown_worker();
}

pub fn worker_main() {
    crate::ml_worker::worker_main();
}
