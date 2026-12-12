//! Merkez kanal ayrıştırma ile vokal ve enstrümantal parçaları üretir.
use crate::util::{path_string, text, value_exists, J};
use crate::{library, settings, ytdlp};
use anyhow::{anyhow, bail, Result};
use serde_json::json;
use std::path::Path;

pub async fn split_stems(input: &str) -> Result<J> {
    let path = Path::new(input);
    if !path.exists() {
        bail!("Ses dosyası bulunamadı: {input}");
    }
    let dir = path.parent().unwrap_or(Path::new("."));
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("parca");
    let vocal = path_string(&dir.join(format!("{stem}_vocal.mp3")));
    let instrumental = path_string(&dir.join(format!("{stem}_instrumental.mp3")));
    ytdlp::ffmpeg_run(&["-hide_banner", "-loglevel", "error", "-y", "-i", input, "-af", "pan=stereo|c0=c0-c1|c1=c1-c0", "-c:a", "libmp3lame", "-b:a", "256k", &instrumental]).await?;
    ytdlp::ffmpeg_run(&["-hide_banner", "-loglevel", "error", "-y", "-i", input, "-af", "pan=stereo|c0=0.5*c0+0.5*c1|c1=0.5*c0+0.5*c1,bandpass=f=1200:width_type=h:w=2600", "-c:a", "libmp3lame", "-b:a", "256k", &vocal]).await?;
    Ok(json!({"vocalPath": vocal, "instrumentalPath": instrumental}))
}

pub async fn split_for_track(id: &J) -> Result<J> {
    if !settings::get_flag("aiStemSplitterEnabled") {
        bail!("AI Stem Splitter özelliği ayarlardan kapalıdır.");
    }
    let track = library::get_by_id(&crate::util::valid_id(id, "Kimlik")?).filter(|t| value_exists(t, "filePath")).ok_or_else(|| anyhow!("Ses dosyası bulunamadı."))?;
    split_stems(text(&track, "filePath")).await
}
