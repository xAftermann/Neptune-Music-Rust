//! İsveç Çakısı araçları, Python/Batch derleyicileri ve tam yedekleme.
use crate::paths;
use crate::util::{atomic_write, hide_console, now_ms, path_string, text, J};
use crate::ytdlp::{ffmpeg_output, ProcessHandle, Progress};
use anyhow::{anyhow, bail, Context, Result};
use regex::Regex;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::LazyLock;
use tokio::io::AsyncReadExt;
use tokio::process::Command;

async fn run_ffmpeg(args: &[&str]) -> Result<()> {
    let owned: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let (ok, stderr) = ffmpeg_output(&owned).await?;
    if !ok {
        bail!("ffmpeg başarısız: {stderr}");
    }
    Ok(())
}

pub async fn download_media(url: &str, format: &str, out_dir: &str, progress: Option<Progress>) -> Result<()> {
    let template = Path::new(out_dir).join("%(title).150B.%(ext)s");
    let ffmpeg = path_string(&paths::ffmpeg());
    let mut flags: Vec<String> = if format == "mp3" {
        crate::ytdlp::s(&["--extract-audio", "--audio-format", "mp3", "--audio-quality", "0"])
    } else {
        crate::ytdlp::s(&["--format", "bestvideo*+bestaudio/best", "--merge-output-format", "mp4"])
    };
    flags.extend(["--output".to_string(), path_string(&template), "--ffmpeg-location".to_string(), ffmpeg]);
    flags.extend(crate::ytdlp::s(&["--no-playlist", "--no-warnings", "--newline"]));
    crate::ytdlp::run_tracked(url, &flags, Option::<&ProcessHandle>::None, progress.as_ref()).await
}

pub async fn compress_video(input: &str, output: &str) -> Result<()> {
    run_ffmpeg(&["-y", "-i", input, "-c:v", "libx264", "-crf", "28", "-preset", "veryfast", "-c:a", "aac", "-b:a", "128k", output]).await
}

pub async fn video_to_gif(input: &str, output: &str, start: f64, duration: f64) -> Result<()> {
    let palette = format!("{output}.palette.png");
    let filter = "fps=12,scale=480:-1:flags=lanczos";
    let (start, duration) = (start.to_string(), duration.to_string());
    let palette_filter = format!("{filter},palettegen");
    let use_filter = format!("{filter}[x];[x][1:v]paletteuse");
    let result = async {
        run_ffmpeg(&["-y", "-ss", &start, "-t", &duration, "-i", input, "-vf", &palette_filter, &palette]).await?;
        run_ffmpeg(&["-y", "-ss", &start, "-t", &duration, "-i", input, "-i", &palette, "-lavfi", &use_filter, output]).await
    }
    .await;
    let _ = std::fs::remove_file(&palette);
    result
}

pub async fn convert_audio(input: &str, output: &str, target: &str) -> Result<()> {
    let codec: &[&str] = match target {
        "ogg" => &["-codec:a", "libvorbis", "-q:a", "5"],
        "flac" => &["-codec:a", "flac"],
        "wav" => &["-codec:a", "pcm_s16le"],
        "m4a" => &["-codec:a", "aac", "-b:a", "256k"],
        _ => &["-codec:a", "libmp3lame", "-q:a", "2"],
    };
    let mut args = vec!["-y", "-i", input];
    args.extend_from_slice(codec);
    args.push(output);
    run_ffmpeg(&args).await
}

pub fn mrpack_to_zip(input: &str, output: &str) -> Result<()> {
    std::fs::copy(input, output)?;
    Ok(())
}

pub async fn compress_image(input: &str, output: &str) -> Result<()> {
    let quality: &[&str] = match crate::util::ext_of(output).to_lowercase().as_str() {
        ".webp" => &["-quality", "75"],
        ".png" => &["-compression_level", "9"],
        _ => &["-q:v", "4"],
    };
    let mut args = vec!["-y", "-i", input];
    args.extend_from_slice(quality);
    args.push(output);
    run_ffmpeg(&args).await
}

/// Birden fazla PDF dosyasını sırasıyla tek dosyada birleştirir.
pub fn merge_pdfs(inputs: &[String], output: &str) -> Result<()> {
    use lopdf::{Document, Object, ObjectId};
    let mut max_id = 1;
    let mut all_pages: Vec<(ObjectId, Object)> = Vec::new();
    let mut all_objects: std::collections::BTreeMap<ObjectId, Object> = Default::default();
    for path in inputs {
        let mut doc = Document::load(path).with_context(|| format!("PDF okunamadı: {path}"))?;
        doc.renumber_objects_with(max_id);
        max_id = doc.max_id + 1;
        for (_, id) in doc.get_pages() {
            all_pages.push((id, doc.get_object(id)?.clone()));
        }
        all_objects.extend(doc.objects);
    }
    let mut merged = Document::with_version("1.5");
    let (mut catalog, mut pages_root) = (None, None);
    for (id, object) in all_objects {
        match object.type_name().unwrap_or(b"") {
            b"Catalog" => catalog = Some((catalog.map(|c: (ObjectId, Object)| c.0).unwrap_or(id), object)),
            b"Pages" => {
                if let Ok(dict) = object.as_dict() {
                    let mut dict = dict.clone();
                    if let Some((_, Object::Dictionary(old))) = &pages_root {
                        dict.extend(old);
                    }
                    pages_root = Some((pages_root.as_ref().map(|p: &(ObjectId, Object)| p.0).unwrap_or(id), Object::Dictionary(dict)));
                }
            }
            b"Page" | b"Outlines" | b"Outline" => {}
            _ => {
                merged.objects.insert(id, object);
            }
        }
    }
    let (pages_id, pages_object) = pages_root.ok_or_else(|| anyhow!("PDF sayfa ağacı bulunamadı."))?;
    let (catalog_id, catalog_object) = catalog.ok_or_else(|| anyhow!("PDF katalogu bulunamadı."))?;
    for (id, object) in &all_pages {
        if let Ok(dict) = object.as_dict() {
            let mut dict = dict.clone();
            dict.set("Parent", pages_id);
            merged.objects.insert(*id, Object::Dictionary(dict));
        }
    }
    let mut pages_dict = pages_object.as_dict()?.clone();
    pages_dict.set("Count", all_pages.len() as u32);
    pages_dict.set("Kids", all_pages.iter().map(|(id, _)| Object::Reference(*id)).collect::<Vec<_>>());
    merged.objects.insert(pages_id, Object::Dictionary(pages_dict));
    let mut catalog_dict = catalog_object.as_dict()?.clone();
    catalog_dict.set("Pages", pages_id);
    catalog_dict.remove(b"Outlines");
    merged.objects.insert(catalog_id, Object::Dictionary(catalog_dict));
    merged.trailer.set("Root", catalog_id);
    merged.max_id = merged.objects.len() as u32;
    merged.renumber_objects();
    merged.save(output)?;
    Ok(())
}

// ---- Derleyiciler ---------------------------------------------------------------------
async fn try_version(cmd: &str) -> bool {
    let mut c = Command::new(cmd);
    c.arg("--version").stdout(Stdio::null()).stderr(Stdio::null());
    hide_console(&mut c);
    c.status().await.map(|s| s.success()).unwrap_or(false)
}

pub async fn find_python() -> Result<String> {
    let bundled = paths::vendor_dir().join("python311").join("python.exe");
    if bundled.exists() && try_version(&path_string(&bundled)).await {
        return Ok(path_string(&bundled));
    }
    for cmd in ["python", "py"] {
        if try_version(cmd).await {
            return Ok(cmd.to_string());
        }
    }
    bail!("Sistemde Python bulunamadı. Derleme için Python kurulu olmalı (python.org).")
}

async fn run_quiet(cmd: &str, args: &[&str]) -> Result<()> {
    let mut c = Command::new(cmd);
    c.args(args).stdin(Stdio::null());
    hide_console(&mut c);
    let out = c.output().await?;
    if !out.status.success() {
        bail!("{}", String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    Ok(())
}

pub async fn compile_python(script: &str, output: &str, show_console: bool, on_progress: Option<&(dyn Fn(String) + Send + Sync)>) -> Result<String> {
    let python = find_python().await?;
    if run_quiet(&python, &["-m", "PyInstaller", "--version"]).await.is_err() {
        run_quiet(&python, &["-m", "pip", "install", "--user", "--quiet", "pyinstaller"]).await?;
    }
    let work = std::env::temp_dir().join(format!("ne-pyc-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&work)?;
    let (dist, build) = (work.join("dist"), work.join("build"));
    let name = crate::util::stem_of(output);
    let result: Result<String> = async {
        let mut c = Command::new(&python);
        c.args(["-m", "PyInstaller", "--onefile", if show_console { "--console" } else { "--noconsole" }, "--noconfirm", "--name", &name])
            .arg("--distpath").arg(&dist).arg("--workpath").arg(&build).arg("--specpath").arg(&work).arg(script)
            .stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
        hide_console(&mut c);
        let mut child = c.spawn()?;
        let mut stdout = child.stdout.take().unwrap();
        let mut stderr = child.stderr.take().unwrap();
        let mut tail = String::new();
        let (mut out_buf, mut err_buf) = ([0u8; 4096], [0u8; 4096]);
        let (mut out_open, mut err_open) = (true, true);
        while out_open || err_open {
            tokio::select! {
                n = stdout.read(&mut out_buf), if out_open => match n {
                    Ok(0) | Err(_) => out_open = false,
                    Ok(n) => if let Some(cb) = on_progress { cb(String::from_utf8_lossy(&out_buf[..n]).to_string()) },
                },
                n = stderr.read(&mut err_buf), if err_open => match n {
                    Ok(0) | Err(_) => err_open = false,
                    Ok(n) => {
                        let piece = String::from_utf8_lossy(&err_buf[..n]).to_string();
                        tail.push_str(&piece);
                        if let Some(cb) = on_progress { cb(piece) }
                    }
                },
            }
        }
        let status = child.wait().await?;
        if !status.success() {
            let start = tail.len().saturating_sub(800);
            let start = (start..tail.len()).find(|i| tail.is_char_boundary(*i)).unwrap_or(0);
            bail!("PyInstaller başarısız: {}", &tail[start..]);
        }
        let produced = dist.join(format!("{name}.exe"));
        if !produced.exists() {
            bail!("Derleme tamamlandı ama çıktı .exe bulunamadı.");
        }
        std::fs::copy(&produced, output)?;
        Ok(output.to_string())
    }
    .await;
    let _ = std::fs::remove_dir_all(&work);
    result
}

const CSC_CANDIDATES: [&str; 4] = [
    r"C:\Windows\Microsoft.NET\Framework64\v4.0.30319\csc.exe",
    r"C:\Windows\Microsoft.NET\Framework\v4.0.30319\csc.exe",
    r"C:\Windows\Microsoft.NET\Framework64\v3.5\csc.exe",
    r"C:\Windows\Microsoft.NET\Framework\v3.5\csc.exe",
];

pub fn batch_wrapper_source(content: &str) -> String {
    let escaped = content.replace('"', "\"\"");
    format!(
        "using System;\nusing System.IO;\nusing System.Diagnostics;\n\nclass Program {{\n  static int Main(string[] args) {{\n    string script = @\"{escaped}\";\n    string tempFile = Path.Combine(Path.GetTempPath(), \"ne_\" + Guid.NewGuid().ToString(\"N\") + \".bat\");\n    File.WriteAllText(tempFile, script);\n    try {{\n      var psi = new ProcessStartInfo(\"cmd.exe\", \"/c \\\"\" + tempFile + \"\\\" \" + string.Join(\" \", args));\n      psi.UseShellExecute = false;\n      var proc = Process.Start(psi);\n      proc.WaitForExit();\n      return proc.ExitCode;\n    }} finally {{\n      try {{ File.Delete(tempFile); }} catch {{}}\n    }}\n  }}\n}}\n"
    )
}

pub async fn compile_bat(bat: &str, output: &str) -> Result<String> {
    let csc = CSC_CANDIDATES.iter().find(|p| Path::new(p).exists()).ok_or_else(|| anyhow!("Sistemde C# derleyicisi (.NET Framework) bulunamadı."))?;
    let source = batch_wrapper_source(&std::fs::read_to_string(bat)?);
    let work = std::env::temp_dir().join(format!("ne-batc-{}", uuid::Uuid::new_v4().simple()));
    std::fs::create_dir_all(&work)?;
    let cs = work.join("wrapper.cs");
    std::fs::write(&cs, source)?;
    let result = run_quiet(csc, &["/nologo", &format!("/out:{output}"), &path_string(&cs)]).await.and_then(|_| {
        if Path::new(output).exists() {
            Ok(output.to_string())
        } else {
            bail!("Derleme tamamlandı ama çıktı .exe bulunamadı.")
        }
    });
    let _ = std::fs::remove_dir_all(&work);
    result
}

// ---- Yedekleme ------------------------------------------------------------------------
pub const BACKUP_STORES: [&str; 15] = ["library", "playlists", "settings", "history", "stats", "lyric-edits", "lyrics-offsets", "smart-rules", "watched-folder", "recommendation-feedback", "offline-archive", "download-history", "plugins", "live-lyrics-cache", "translation-cache"];
const BACKUP_VERSION: i64 = 3;
const MEDIA_FIELDS: [&str; 3] = ["filePath", "filePath8D", "videoPath"];
const MAX_JSON_BYTES: u64 = 64 * 1024 * 1024;
const MAX_MEDIA_BYTES: u64 = 100 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 25000;
const MEDIA_PREFIX: &str = "neptune-media:";

fn array_section(name: &str) -> Option<&'static str> {
    match name {
        "library" => Some("tracks"),
        "playlists" => Some("playlists"),
        "history" => Some("entries"),
        "smart-rules" => Some("rules"),
        "download-history" => Some("items"),
        _ => None,
    }
}

fn object_section(name: &str) -> Option<&'static str> {
    match name {
        "lyric-edits" => Some("tracks"),
        "stats" => Some("perDay"),
        _ => None,
    }
}

pub fn validate_backup(backup: &J) -> Result<()> {
    let version = backup.get("version").and_then(J::as_i64).unwrap_or(0);
    let data = backup.get("data").filter(|d| d.is_object());
    let invalid = !backup.is_object() || text(backup, "app") != "neptune-music" || !(1..=BACKUP_VERSION).contains(&version) || data.is_none() || !BACKUP_STORES.iter().any(|n| data.unwrap().get(*n).is_some());
    if invalid {
        bail!("Geçersiz yedek dosyası.");
    }
    let data = data.unwrap();
    for name in BACKUP_STORES {
        let Some(value) = data.get(name) else { continue };
        let bad = !value.is_object() || array_section(name).map(|k| !value.get(k).map(J::is_array).unwrap_or(false)).unwrap_or(false) || object_section(name).map(|k| !value.get(k).map(J::is_object).unwrap_or(false)).unwrap_or(false);
        if bad {
            bail!("Geçersiz yedek bölümü: {name}.");
        }
    }
    Ok(())
}

fn store_path(name: &str) -> PathBuf {
    paths::user_data().join(format!("{name}.json"))
}

fn for_each_track(data: &mut J, mut f: impl FnMut(&mut J)) {
    if let Some(tracks) = data.pointer_mut("/library/tracks").and_then(J::as_array_mut) {
        tracks.iter_mut().for_each(&mut f);
    }
    if let Some(lists) = data.pointer_mut("/playlists/playlists").and_then(J::as_array_mut) {
        for list in lists {
            if let Some(tracks) = list.get_mut("tracks").and_then(J::as_array_mut) {
                tracks.iter_mut().for_each(&mut f);
            }
        }
    }
}

pub fn build_backup() -> Result<J> {
    let mut data = serde_json::Map::new();
    for name in BACKUP_STORES {
        let path = store_path(name);
        if !path.exists() {
            continue;
        }
        let text = std::fs::read(&path)?;
        let parsed: J = serde_json::from_slice(&text).map_err(|_| anyhow!("Yedek alınamadı: {name}.json okunamadı. Kayıt dosyasını kontrol edin."))?;
        if crate::util::truthy(&parsed) {
            data.insert(name.to_string(), parsed);
        }
    }
    let mut data = J::Object(data);
    for_each_track(&mut data, crate::covers::to_portable);
    Ok(json!({"app": "neptune-music", "version": BACKUP_VERSION, "createdAt": now_ms(), "data": data}))
}

static MEDIA_EXT: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)\.(mp3|flac|wav|m4a|ogg|opus|webm|mp4|aac)$").unwrap());
static UNSAFE_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[^a-zA-Z0-9._-]").unwrap());

fn scan_music(dir: &Path, out: &mut Vec<String>) {
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if path.is_dir() {
            scan_music(&path, out);
        } else if path.is_file() && MEDIA_EXT.is_match(&name) {
            out.push(path_string(&path));
        }
    }
}

pub fn media_entry_name(source: &str) -> String {
    let base = crate::util::basename(source);
    let clean = UNSAFE_NAME.replace_all(&base, "_").into_owned();
    let tail: String = {
        let chars: Vec<char> = clean.chars().collect();
        chars[chars.len().saturating_sub(120)..].iter().collect()
    };
    let name = if tail.is_empty() { "media".to_string() } else { tail };
    let digest = hex::encode(Sha256::digest(source.as_bytes()));
    format!("media/{}-{name}", &digest[..20])
}

fn collect_media(data: &mut J) -> Vec<(String, String)> {
    let mut sources: Vec<String> = Vec::new();
    for_each_track(data, |t| {
        for field in MEDIA_FIELDS {
            if let Some(p) = t.get(field).and_then(J::as_str).filter(|p| !p.is_empty()) {
                sources.push(p.to_string());
            }
        }
    });
    if let Some(bg) = data.pointer("/settings/backgroundPath").and_then(J::as_str).filter(|b| !b.is_empty()) {
        sources.push(bg.to_string());
    }
    scan_music(&paths::music_dir(), &mut sources);
    let mut seen = HashSet::new();
    let mut mapping = Vec::new();
    for source in sources {
        if seen.insert(source.clone()) && Path::new(&source).is_file() {
            mapping.push((source.clone(), media_entry_name(&source)));
        }
    }
    mapping
}

fn replace_references(data: &mut J, f: &dyn Fn(&str) -> Option<String>) {
    let apply = |value: &mut J| {
        if let Some(replaced) = value.as_str().and_then(f) {
            *value = json!(replaced);
        }
    };
    for_each_track(data, |t| {
        for field in MEDIA_FIELDS {
            if let Some(v) = t.get_mut(field) {
                apply(v);
            }
        }
    });
    if let Some(bg) = data.pointer_mut("/settings/backgroundPath") {
        apply(bg);
    }
}

fn list_references(data: &mut J) -> HashSet<String> {
    let mut refs = HashSet::new();
    for_each_track(data, |t| {
        for field in MEDIA_FIELDS {
            if let Some(r) = t.get(field).and_then(J::as_str).and_then(|v| v.strip_prefix(MEDIA_PREFIX)) {
                refs.insert(r.to_string());
            }
        }
    });
    if let Some(r) = data.pointer("/settings/backgroundPath").and_then(J::as_str).and_then(|v| v.strip_prefix(MEDIA_PREFIX)) {
        refs.insert(r.to_string());
    }
    refs
}

pub fn write_backup_archive(file_path: &str) -> Result<J> {
    let mut backup = build_backup()?;
    let media = collect_media(&mut backup["data"]);
    let map: HashMap<&str, &str> = media.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    replace_references(&mut backup["data"], &|v| map.get(v).map(|e| format!("{MEDIA_PREFIX}{e}")));
    backup["mediaIncluded"] = json!(media.len());
    let file = std::fs::OpenOptions::new().write(true).create_new(true).open(file_path)?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));
    let large = zip::write::SimpleFileOptions::default().large_file(true);
    zip.start_file("backup.json", large.compression_method(zip::CompressionMethod::Deflated))?;
    zip.write_all(serde_json::to_string(&backup)?.as_bytes())?;
    for (source, entry) in &media {
        zip.start_file(entry, large.compression_method(zip::CompressionMethod::Stored))?;
        let mut input = std::fs::File::open(source)?;
        std::io::copy(&mut input, &mut zip)?;
    }
    zip.finish()?;
    Ok(json!({"path": file_path, "mediaCount": media.len()}))
}

pub fn restore_backup_archive(file_path: &str) -> Result<()> {
    let file = std::fs::File::open(file_path)?;
    let mut zip = zip::ZipArchive::new(std::io::BufReader::new(file))?;
    if zip.len() > MAX_ENTRIES {
        bail!("Yedek içinde izin verilenden fazla dosya var.");
    }
    let root = paths::user_data().join("restored-media").join(uuid::Uuid::new_v4().to_string());
    let mut started = false;
    let result: Result<()> = (|| {
        let mut backup: J = {
            let mut entry = zip.by_name("backup.json").map_err(|_| anyhow!("ZIP yedeğinde backup.json bulunamadı."))?;
            if entry.size() > MAX_JSON_BYTES {
                bail!("Yedek bilgileri geçersiz veya çok büyük.");
            }
            let mut text = Vec::new();
            entry.by_ref().take(MAX_JSON_BYTES + 1).read_to_end(&mut text)?;
            if text.len() as u64 > MAX_JSON_BYTES {
                bail!("Yedek bilgileri 64 MB sınırını aşıyor.");
            }
            serde_json::from_slice(&text)?
        };
        validate_backup(&backup)?;
        let references = list_references(&mut backup["data"]);
        let mut expanded = 0u64;
        let mut extracted: HashMap<String, String> = HashMap::new();
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index)?;
            let name = entry.name().to_string();
            if name == "backup.json" {
                continue;
            }
            let Some(media_name) = name.strip_prefix("media/") else { bail!("ZIP yedeğinde bilinmeyen dosya girdisi var.") };
            if media_name.is_empty() || media_name == "." || media_name == ".." || media_name.contains('/') || media_name.contains('\\') {
                bail!("Yedekte güvenli olmayan medya yolu var.");
            }
            expanded += entry.size();
            if expanded > MAX_MEDIA_BYTES {
                bail!("Yedek medya boyutu 100 GB sınırını aşıyor.");
            }
            if !references.contains(&name) {
                bail!("Yedek arşivinde kullanılmayan medya girdisi var.");
            }
            std::fs::create_dir_all(&root)?;
            started = true;
            let destination = root.join(media_name);
            let mut output = std::fs::OpenOptions::new().write(true).create_new(true).open(&destination)?;
            std::io::copy(&mut entry, &mut output)?;
            extracted.insert(name, path_string(&destination));
        }
        for reference in &references {
            if !extracted.contains_key(reference) {
                bail!("Yedekte tanımlanan bir medya dosyası bulunamadı.");
            }
        }
        replace_references(&mut backup["data"], &|v| v.strip_prefix(MEDIA_PREFIX).and_then(|e| extracted.get(e).cloned()));
        restore_backup(&backup)
    })();
    if result.is_err() && started {
        let _ = std::fs::remove_dir_all(&root);
    }
    result
}

/// Yedekteki verileri kayıt dosyalarının üzerine yazar; hata olursa eski kayıtlar geri konur.
pub fn restore_backup(backup: &J) -> Result<()> {
    validate_backup(backup)?;
    let mut changes = Vec::new();
    for name in BACKUP_STORES {
        if let Some(value) = backup["data"].get(name) {
            let file = store_path(name);
            let previous = std::fs::read(&file).ok();
            changes.push((file, previous, serde_json::to_vec_pretty(value)?));
        }
    }
    let mut attempted: Vec<usize> = Vec::new();
    for (i, (file, _, content)) in changes.iter().enumerate() {
        attempted.push(i);
        if let Err(error) = atomic_write(file, content) {
            let mut rollback_failed = false;
            for j in attempted.iter().rev() {
                let (f, previous, _) = &changes[*j];
                let undone = match previous {
                    Some(bytes) => atomic_write(f, bytes),
                    None => std::fs::remove_file(f).or_else(|e| if e.kind() == std::io::ErrorKind::NotFound { Ok(()) } else { Err(e) }),
                };
                rollback_failed |= undone.is_err();
            }
            if rollback_failed {
                bail!("Yedek geri yüklenemedi ve eski kayıtların bir bölümü geri yazılamadı: {error}");
            }
            return Err(error.into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yedek_dogrulama() {
        assert!(validate_backup(&json!({"app": "x", "version": 1, "data": {"library": {"tracks": []}}})).is_err());
        assert!(validate_backup(&json!({"app": "neptune-music", "version": 99, "data": {"library": {"tracks": []}}})).is_err());
        assert!(validate_backup(&json!({"app": "neptune-music", "version": 3, "data": {}})).is_err());
        assert!(validate_backup(&json!({"app": "neptune-music", "version": 3, "data": {"library": {"tracks": {}}}})).is_err());
        assert!(validate_backup(&json!({"app": "neptune-music", "version": 3, "data": {"stats": {"perDay": []}}})).is_err());
        assert!(validate_backup(&json!({"app": "neptune-music", "version": 3, "data": {"library": {"tracks": []}, "stats": {"perDay": {}}}})).is_ok());
    }

    #[test]
    fn medya_girdi_adi_guvenli() {
        let entry = media_entry_name(r"C:\Müzik\a b?.mp3");
        assert!(entry.starts_with("media/"));
        assert!(entry.ends_with("-a_b_.mp3"), "{entry}");
        assert!(!entry["media/".len()..].contains('/'));
    }

    #[test]
    fn batch_sarmalayici_tirnak_kacirir() {
        let source = batch_wrapper_source("echo \"merhaba\"");
        assert!(source.contains("@\"echo \"\"merhaba\"\"\""));
        assert!(source.contains("class Program"));
    }

    fn temp() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("neptune-tool-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn tiny_pdf(path: &Path, label: &str) {
        use lopdf::{dictionary, Document, Object, Stream};
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let content = doc.add_object(Stream::new(dictionary! {}, format!("% {label}").into_bytes()));
        let page_id = doc.add_object(dictionary! {"Type" => "Page", "Parent" => pages_id, "Contents" => content, "MediaBox" => vec![0.into(), 0.into(), 100.into(), 100.into()]});
        doc.objects.insert(pages_id, Object::Dictionary(dictionary! {"Type" => "Pages", "Kids" => vec![Object::Reference(page_id)], "Count" => 1}));
        let catalog = doc.add_object(dictionary! {"Type" => "Catalog", "Pages" => pages_id});
        doc.trailer.set("Root", catalog);
        doc.save(path).unwrap();
    }

    #[test]
    fn pdf_birlestirme_tum_sayfalari_tasir() {
        let dir = temp();
        let (a, b, c, out) = (dir.join("a.pdf"), dir.join("b.pdf"), dir.join("c.pdf"), dir.join("out.pdf"));
        tiny_pdf(&a, "A");
        tiny_pdf(&b, "B");
        tiny_pdf(&c, "C");
        merge_pdfs(&[path_string(&a), path_string(&b), path_string(&c)], &path_string(&out)).unwrap();
        let merged = lopdf::Document::load(&out).unwrap();
        assert_eq!(merged.get_pages().len(), 3);
        let _ = std::fs::remove_dir_all(dir);
    }
}
