//! Model girişleri için ses özellikleri. Hesaplar transformers.js `utils/audio.js` ile aynıdır.
use rustfft::num_complex::Complex;
use rustfft::FftPlanner;

fn linspace(start: f64, end: f64, num: usize) -> Vec<f64> {
    let step = (end - start) / (num as f64 - 1.0);
    (0..num).map(|i| start + step * i as f64).collect()
}

#[derive(Clone, Copy, PartialEq)]
pub enum MelScale {
    Slaney,
    Kaldi,
}

fn hertz_to_mel(freq: f64, scale: MelScale) -> f64 {
    match scale {
        MelScale::Kaldi => 1127.0 * (1.0 + freq / 700.0).ln(),
        MelScale::Slaney => {
            if freq >= 1000.0 {
                15.0 + (freq / 1000.0).ln() * (27.0 / 6.4f64.ln())
            } else {
                3.0 * freq / 200.0
            }
        }
    }
}

fn mel_to_hertz(mels: f64, scale: MelScale) -> f64 {
    match scale {
        MelScale::Kaldi => 700.0 * ((mels / 1127.0).exp() - 1.0),
        MelScale::Slaney => {
            if mels >= 15.0 {
                1000.0 * (6.4f64.ln() / 27.0 * (mels - 15.0)).exp()
            } else {
                200.0 * mels / 3.0
            }
        }
    }
}

/// Şekil: [num_mel_filters][num_frequency_bins]
pub fn mel_filter_bank(bins: usize, filters: usize, min_hz: f64, max_hz: f64, sample_rate: f64, slaney_norm: bool, scale: MelScale, in_mel_space: bool) -> Vec<Vec<f32>> {
    let mel_freqs = linspace(hertz_to_mel(min_hz, scale), hertz_to_mel(max_hz, scale), filters + 2);
    let mut filter_freqs: Vec<f64> = mel_freqs.iter().map(|m| mel_to_hertz(*m, scale)).collect();
    let fft_freqs: Vec<f64> = if in_mel_space {
        let width = sample_rate / ((bins - 1) * 2) as f64;
        filter_freqs = mel_freqs.clone();
        (0..bins).map(|i| hertz_to_mel(i as f64 * width, scale)).collect()
    } else {
        linspace(0.0, (sample_rate / 2.0).floor(), bins)
    };
    let diff: Vec<f64> = filter_freqs.windows(2).map(|w| w[1] - w[0]).collect();
    let mut out = vec![vec![0f32; bins]; filters];
    for (j, freq) in fft_freqs.iter().enumerate() {
        for (i, row) in out.iter_mut().enumerate() {
            let down = -(filter_freqs[i] - freq) / diff[i];
            let up = (filter_freqs[i + 2] - freq) / diff[i + 1];
            let mut v = down.min(up).max(0.0);
            if slaney_norm {
                v *= 2.0 / (filter_freqs[i + 2] - filter_freqs[i]);
            }
            row[j] = v as f32;
        }
    }
    out
}

/// `periodic` Hann penceresi transformers.js'te length+1 uzunlukta üretilip kırpılır.
pub fn hann_window(length: usize, periodic: bool) -> Vec<f64> {
    let total = if periodic { length + 1 } else { length };
    (0..length).map(|i| 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (total - 1) as f64).cos()).collect()
}

struct Spectrogram<'a> {
    window: &'a [f64],
    frame_length: usize,
    hop_length: usize,
    fft_length: usize,
    center: bool,
    preemphasis: Option<f64>,
    remove_dc: bool,
    mel_filters: &'a [Vec<f32>],
    mel_floor: f32,
    max_num_frames: usize,
}

/// Çıkış: mel filtre sırasıyla [mel][kare] düzeninde; log dönüşümü `apply_log` ile yapılır.
fn compute_mel(waveform: &[f32], s: &Spectrogram, apply_log: fn(f32) -> f32) -> (Vec<Vec<f32>>, usize) {
    let padded: Vec<f32>;
    let wave: &[f32] = if s.center {
        let half = (s.fft_length - 1) / 2 + 1;
        let w = waveform.len() - 1;
        let reflect = |offset: i64| -> usize {
            let w = w as i64;
            let r = offset.rem_euclid(2 * w);
            (if r > w { 2 * w - r } else { r }) as usize
        };
        let mut out = vec![0f32; waveform.len() + 2 * half];
        out[half..half + waveform.len()].copy_from_slice(waveform);
        for i in 1..=half {
            out[half - i] = waveform[reflect(i as i64)];
            out[w + half + i] = waveform[reflect(w as i64 - i as i64)];
        }
        padded = out;
        &padded
    } else {
        waveform
    };
    let available = if wave.len() >= s.frame_length { (wave.len() - s.frame_length) / s.hop_length + 1 } else { 0 };
    let d1 = available.min(s.max_num_frames);
    let bins = s.fft_length / 2 + 1;
    let frames = s.max_num_frames.max(1);
    let mut planner = FftPlanner::<f64>::new();
    let fft = planner.plan_fft_forward(s.fft_length);
    let mut buffer = vec![Complex::new(0.0f64, 0.0); s.fft_length];
    let mut input = vec![0f64; s.fft_length];
    let mut magnitudes = vec![0f32; bins * frames];
    for i in 0..d1 {
        let offset = i * s.hop_length;
        let size = (wave.len() - offset).min(s.frame_length);
        if size != s.frame_length {
            input[..s.frame_length].fill(0.0);
        }
        for j in 0..size {
            input[j] = wave[offset + j] as f64;
        }
        if s.remove_dc {
            let mean = input[..size].iter().sum::<f64>() / size as f64;
            input[..size].iter_mut().for_each(|v| *v -= mean);
        }
        if let Some(p) = s.preemphasis {
            for j in (1..size).rev() {
                input[j] -= p * input[j - 1];
            }
            input[0] *= 1.0 - p;
        }
        for (j, w) in s.window.iter().enumerate() {
            input[j] *= w;
        }
        for (slot, value) in buffer.iter_mut().zip(input.iter()) {
            *slot = Complex::new(*value, 0.0);
        }
        fft.process(&mut buffer);
        for j in 0..bins {
            magnitudes[j * frames + i] = (buffer[j].re * buffer[j].re + buffer[j].im * buffer[j].im) as f32;
        }
    }
    let mut out = vec![vec![0f32; frames]; s.mel_filters.len()];
    for (m, filter) in s.mel_filters.iter().enumerate() {
        for t in 0..frames {
            let mut sum = 0f32;
            for b in 0..bins {
                if filter[b] != 0.0 {
                    sum += filter[b] * magnitudes[b * frames + t];
                }
            }
            let floored = sum.max(s.mel_floor);
            // transformers.js log dönüşümünü yalnızca dolu karelere uygular.
            out[m][t] = if t < d1 { apply_log(floored) } else { floored };
        }
    }
    (out, d1)
}

/// Whisper girdisi: 30 sn'ye doldurulmuş ses, düzen [1, mel, 3000].
pub fn whisper_features(audio: &[f32], mel_bins: usize) -> Vec<f32> {
    const SAMPLES: usize = 480_000;
    const FRAMES: usize = 3000;
    let mut wave = vec![0f32; SAMPLES];
    let n = audio.len().min(SAMPLES);
    wave[..n].copy_from_slice(&audio[..n]);
    let filters = mel_filter_bank(201, mel_bins, 0.0, 8000.0, 16000.0, true, MelScale::Slaney, false);
    let window = hann_window(400, true);
    let spec = Spectrogram { window: &window, frame_length: 400, hop_length: 160, fft_length: 400, center: true, preemphasis: None, remove_dc: false, mel_filters: &filters, mel_floor: 1e-10, max_num_frames: FRAMES };
    let (mel, _) = compute_mel(&wave, &spec, |v| (v as f64).log10() as f32);
    let max = mel.iter().flatten().fold(f32::MIN, |m, v| m.max(*v));
    let mut out = Vec::with_capacity(mel_bins * FRAMES);
    for row in &mel {
        out.extend(row.iter().map(|v| ((v.max(max - 8.0) as f64 + 4.0) / 4.0) as f32));
    }
    out
}

/// AST girdisi: düzen [1, kare, mel].
pub fn ast_features(audio: &[f32], mel_bins: usize, max_length: usize, normalize: Option<(f64, f64)>) -> Vec<f32> {
    let filters = mel_filter_bank(257, mel_bins, 20.0, 8000.0, 16000.0, false, MelScale::Kaldi, true);
    let window = hann_window(400, false);
    let spec = Spectrogram { window: &window, frame_length: 400, hop_length: 160, fft_length: 512, center: false, preemphasis: Some(0.97), remove_dc: true, mel_filters: &filters, mel_floor: 1.192092955078125e-07, max_num_frames: max_length };
    let (mel, _) = compute_mel(audio, &spec, |v| (v as f64).ln() as f32);
    let mut out = Vec::with_capacity(mel_bins * max_length);
    for t in 0..max_length {
        for row in &mel {
            let v = row[t];
            out.push(match normalize {
                Some((mean, std)) => ((v as f64 - mean) / (std * 2.0)) as f32,
                None => v,
            });
        }
    }
    out
}

/// 22050 Hz dizisinden hedef hıza doğrusal enterpolasyon.
pub fn resample_slice(samples: &[f32], src_rate: f64, start_sec: f64, length_sec: f64, dst_rate: f64) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    let start = ((start_sec * src_rate).floor() as i64).clamp(0, samples.len() as i64 - 1) as usize;
    let src_len = (samples.len() - start).min((length_sec * src_rate).floor() as usize);
    if src_len == 0 {
        return Vec::new();
    }
    let ratio = src_rate / dst_rate;
    let dst_len = (src_len as f64 / ratio).floor() as usize;
    (0..dst_len)
        .map(|i| {
            let pos = start as f64 + i as f64 * ratio;
            let i0 = pos.floor() as usize;
            let i1 = (samples.len() - 1).min(i0 + 1);
            let frac = pos - i0 as f64;
            (samples[i0] as f64 * (1.0 - frac) + samples[i1] as f64 * frac) as f32
        })
        .collect()
}

pub fn apply_auto_gain(samples: &[f32]) -> Vec<f32> {
    const TARGET: f32 = 0.85;
    const MAX_GAIN: f32 = 12.0;
    let peak = samples.iter().fold(0f32, |m, v| m.max(v.abs()));
    if peak <= 0.0 || peak >= TARGET {
        return samples.to_vec();
    }
    let gain = MAX_GAIN.min(TARGET / peak);
    samples.iter().map(|v| (v * gain).clamp(-1.0, 1.0)).collect()
}

/// 48 kHz mono PCM üzerinde RNNoise gürültü bastırma (10 ms kareler, 16 bit ölçek).
pub fn denoise_48k(samples: &[f32]) -> Vec<f32> {
    if samples.is_empty() {
        return Vec::new();
    }
    const FRAME: usize = nnnoiseless::DenoiseState::FRAME_SIZE;
    const SCALE: f32 = 32768.0;
    let mut state = nnnoiseless::DenoiseState::new();
    let mut output = vec![0f32; samples.len()];
    let (mut input, mut denoised) = ([0f32; FRAME], [0f32; FRAME]);
    for (index, chunk) in samples.chunks(FRAME).enumerate() {
        input.fill(0.0);
        for (i, s) in chunk.iter().enumerate() {
            input[i] = s * SCALE;
        }
        state.process_frame(&mut denoised, &input);
        for (i, _) in chunk.iter().enumerate() {
            output[index * FRAME + i] = denoised[i] / SCALE;
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slaney_olcegi_gidis_donus() {
        for hz in [100.0, 999.0, 1000.0, 7999.0] {
            let back = mel_to_hertz(hertz_to_mel(hz, MelScale::Slaney), MelScale::Slaney);
            assert!((back - hz).abs() < 1e-6);
        }
    }

    #[test]
    fn whisper_ozelligi_dogru_boyut_ve_aralik() {
        let audio: Vec<f32> = (0..16000).map(|i| (2.0 * std::f32::consts::PI * 440.0 * i as f32 / 16000.0).sin()).collect();
        let out = whisper_features(&audio, 80);
        assert_eq!(out.len(), 80 * 3000);
        let (min, max) = out.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!(max <= (max + 4.0) && (max - min) <= 2.0 + 1e-3, "aralik {min}..{max}");
    }

    #[test]
    fn whisper_mel_tepesi_dogru_filtrede() {
        let audio: Vec<f32> = (0..160000).map(|i| (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / 16000.0).sin()).collect();
        let out = whisper_features(&audio, 80);
        let frame = 100;
        let peak = (0..80).max_by(|a, b| out[a * 3000 + frame].partial_cmp(&out[b * 3000 + frame]).unwrap()).unwrap();
        let filters = mel_filter_bank(201, 80, 0.0, 8000.0, 16000.0, true, MelScale::Slaney, false);
        let bin = 25; // 1000 Hz / (16000/400)
        let expected = (0..80).max_by(|a, b| filters[*a][bin].partial_cmp(&filters[*b][bin]).unwrap()).unwrap();
        assert!((peak as i64 - expected as i64).abs() <= 1, "{peak} {expected}");
    }

    #[test]
    fn ast_ozelligi_boyutu() {
        let audio = vec![0.01f32; 16000 * 2];
        let out = ast_features(&audio, 128, 1024, Some((-4.2677393, 4.5689974)));
        assert_eq!(out.len(), 128 * 1024);
    }

    #[test]
    fn yeniden_ornekleme_ve_kazanc() {
        let samples: Vec<f32> = (0..22050).map(|i| i as f32 / 22050.0).collect();
        let out = resample_slice(&samples, 22050.0, 0.0, 1.0, 16000.0);
        assert_eq!(out.len(), 16000);
        assert!((out[8000] - 0.5).abs() < 1e-3);
        let boosted = apply_auto_gain(&[0.1, -0.2]);
        assert!((boosted[1] + 0.85).abs() < 1e-5);
        assert_eq!(apply_auto_gain(&[0.9]), vec![0.9]);
    }

    #[test]
    fn gurultu_bastirma_uzunlugu_korur() {
        let samples = vec![0.001f32; 1000];
        assert_eq!(denoise_48k(&samples).len(), 1000);
        assert!(denoise_48k(&[]).is_empty());
    }
}
