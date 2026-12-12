//! Ritim Sahnesi çözümleyicisi: STFT, HPSS (Fitzgerald 2010), bant bazlı onset tespiti, tempo
//! tahmini, Ellis (2007) vuruş takibi, ölçü başı, bölümleme ve enstrüman etkinliği.
//! Ara değerler JavaScript sürümüyle aynı sonuç versin diye f32 dizilerde, işlemler f64 ile yapılır.
use crate::util::{num, J};
use serde_json::json;
use std::sync::LazyLock;

pub const ANALYZER_VERSION: u32 = 2;
pub const DEFAULT_SAMPLE_RATE: usize = 22050;
const FFT_SIZE: usize = 2048;
const HOP_SIZE: usize = 512;
const HPSS_BINS: usize = 512;
pub const MAX_ANALYZE_SECONDS: usize = 600;

struct Tables {
    hann: Vec<f32>,
    bit_reverse: Vec<u32>,
    cos: Vec<f32>,
    sin: Vec<f32>,
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    let hann = (0..FFT_SIZE).map(|i| (0.5 * (1.0 - (2.0 * std::f64::consts::PI * i as f64 / (FFT_SIZE - 1) as f64).cos())) as f32).collect();
    let bits = FFT_SIZE.trailing_zeros();
    let bit_reverse = (0..FFT_SIZE as u32).map(|i| i.reverse_bits() >> (32 - bits)).collect();
    let angle = |i: usize| -2.0 * std::f64::consts::PI * i as f64 / FFT_SIZE as f64;
    let cos = (0..FFT_SIZE / 2).map(|i| angle(i).cos() as f32).collect();
    let sin = (0..FFT_SIZE / 2).map(|i| angle(i).sin() as f32).collect();
    Tables { hann, bit_reverse, cos, sin }
});

fn fft2048(real: &mut [f32], imag: &mut [f32]) {
    let t = &*TABLES;
    for i in 0..FFT_SIZE {
        let j = t.bit_reverse[i] as usize;
        if j > i {
            real.swap(i, j);
            imag.swap(i, j);
        }
    }
    let mut size = 2;
    while size <= FFT_SIZE {
        let half = size >> 1;
        let step = FFT_SIZE / size;
        let mut i = 0;
        while i < FFT_SIZE {
            let mut tw = 0;
            for j in i..i + half {
                let k = j + half;
                let (wr, wi) = (t.cos[tw] as f64, t.sin[tw] as f64);
                let tr = wr * real[k] as f64 - wi * imag[k] as f64;
                let ti = wr * imag[k] as f64 + wi * real[k] as f64;
                real[k] = (real[j] as f64 - tr) as f32;
                imag[k] = (imag[j] as f64 - ti) as f32;
                real[j] = (real[j] as f64 + tr) as f32;
                imag[j] = (imag[j] as f64 + ti) as f32;
                tw += step;
            }
            i += size;
        }
        size <<= 1;
    }
}

fn median_of_buf(buf: &mut [f32]) -> f32 {
    let len = buf.len();
    for i in 1..len {
        let v = buf[i];
        let mut j = i;
        while j > 0 && buf[j - 1] > v {
            buf[j] = buf[j - 1];
            j -= 1;
        }
        buf[j] = v;
    }
    let mid = len >> 1;
    if len & 1 == 1 {
        buf[mid]
    } else {
        (0.5 * (buf[mid - 1] as f64 + buf[mid] as f64)) as f32
    }
}

fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

fn round3(v: f64) -> f64 {
    js_round(v * 1000.0) / 1000.0
}

fn round2(v: f64) -> f64 {
    js_round(v * 100.0) / 100.0
}

#[derive(Clone, Copy)]
struct PeakOptions {
    k_mad: f64,
    min_abs: f64,
    min_max_val: f64,
    min_raw_val: f64,
    refractory_sec: f64,
}

#[derive(Clone, Copy, Debug)]
struct Event {
    time: f64,
    strength: f64,
    frame: usize,
}

fn pick_onset_peaks(flux: &[f32], frame_sec: f64, o: PeakOptions) -> Vec<Event> {
    let n = flux.len();
    if n < 4 {
        return Vec::new();
    }
    let win_radius = (js_round(0.75 / frame_sec) as usize).max(4);
    let refractory = (js_round(o.refractory_sec / frame_sec) as i64).max(1);
    let max_val = flux.iter().fold(0f32, |m, v| if *v > m { *v } else { m });
    if (max_val as f64) <= o.min_max_val {
        return Vec::new();
    }
    let norm: Vec<f32> = flux.iter().map(|v| (*v as f64 / max_val as f64) as f32).collect();
    let mut scratch = vec![0f32; win_radius * 2 + 1];
    let mut dev = vec![0f32; win_radius * 2 + 1];
    let mut events: Vec<Event> = Vec::new();
    let mut last_peak: i64 = -refractory - 1;
    let event_at = |i: usize, val: f32| {
        let (prev, next, v) = (norm[i - 1] as f64, norm[i + 1] as f64, val as f64);
        let denom = prev - 2.0 * v + next;
        let delta = if denom.abs() > 1e-6 { (0.5 * (prev - next) / denom).clamp(-0.5, 0.5) } else { 0.0 };
        Event { time: round3((i as f64 + delta) * frame_sec), strength: round2(v), frame: i }
    };
    for i in 1..n - 1 {
        if (flux[i] as f64) < o.min_raw_val {
            continue;
        }
        let val = norm[i];
        if (val as f64) < o.min_abs || val < norm[i - 1] || val < norm[i + 1] {
            continue;
        }
        let s = i.saturating_sub(win_radius);
        let e = (n - 1).min(i + win_radius);
        let mut len = 0;
        for &v in &norm[s..=e] {
            scratch[len] = v;
            len += 1;
        }
        let med = median_of_buf(&mut scratch[..len]) as f64;
        for j in 0..len {
            dev[j] = (scratch[j] as f64 - med).abs() as f32;
        }
        let mad = median_of_buf(&mut dev[..len]) as f64 * 1.4826;
        let threshold = med + o.k_mad * mad.max(0.012);
        if (val as f64) <= threshold {
            continue;
        }
        if (i as i64) - last_peak < refractory {
            if let Some(last) = events.last_mut() {
                if (val as f64) > last.strength {
                    *last = event_at(i, val);
                    last_peak = i as i64;
                }
            }
            continue;
        }
        events.push(event_at(i, val));
        last_peak = i as i64;
    }
    events
}

fn compute_hpss(mag: &[f32], frames: usize, bins: usize) -> (Vec<f32>, Vec<f32>) {
    const RADIUS: usize = 7;
    let total = frames * bins;
    let mut harmonic = vec![0f32; total];
    let mut percussive = vec![0f32; total];
    let mut buf = [0f32; RADIUS * 2 + 1];
    for b in 0..bins {
        for t in 0..frames {
            let (s, e) = (t.saturating_sub(RADIUS), (frames - 1).min(t + RADIUS));
            let mut len = 0;
            for k in s..=e {
                buf[len] = mag[k * bins + b];
                len += 1;
            }
            harmonic[t * bins + b] = median_of_buf(&mut buf[..len]);
        }
    }
    for t in 0..frames {
        let row = t * bins;
        for b in 0..bins {
            let (s, e) = (b.saturating_sub(RADIUS), (bins - 1).min(b + RADIUS));
            let mut len = 0;
            for k in s..=e {
                buf[len] = mag[row + k];
                len += 1;
            }
            percussive[row + b] = median_of_buf(&mut buf[..len]);
        }
    }
    let mut sh = vec![0f32; total];
    let mut sp = vec![0f32; total];
    for i in 0..total {
        let (h, p) = (harmonic[i] as f64, percussive[i] as f64);
        let (h2, p2) = (h * h, p * p);
        let sum = h2 + p2 + 1e-12;
        let orig = mag[i] as f64;
        sh[i] = (orig * (h2 / sum)) as f32;
        sp[i] = (orig * (p2 / sum)) as f32;
    }
    (sh, sp)
}

pub fn estimate_tempo_bpm(onset: &[f32], frame_sec: f64) -> f64 {
    let n = onset.len();
    if n < 32 {
        return 120.0;
    }
    let mean = onset.iter().map(|v| *v as f64).sum::<f64>() / n as f64;
    let env: Vec<f32> = onset.iter().map(|v| { let d = *v as f64 - mean; if d > 0.0 { d as f32 } else { 0.0 } }).collect();
    let mut smooth = vec![0f32; n];
    for i in 1..n - 1 {
        smooth[i] = (0.25 * env[i - 1] as f64 + 0.5 * env[i] as f64 + 0.25 * env[i + 1] as f64) as f32;
    }
    let (min_bpm, max_bpm) = (56.0, 205.0);
    let min_lag = ((60.0 / (max_bpm * frame_sec)).floor() as usize).max(2);
    let max_lag = (n / 2).min((60.0 / (min_bpm * frame_sec)).ceil() as usize * 3 + 4);
    let mut acf = vec![0f32; max_lag + 1];
    for lag in min_lag..=max_lag {
        let limit = n - lag;
        let mut sum = 0f64;
        for i in 0..limit {
            sum += smooth[i] as f64 * smooth[i + lag] as f64;
        }
        acf[lag] = if limit > 0 { (sum / limit as f64) as f32 } else { 0.0 };
    }
    let mut best_bpm = 120.0;
    let mut best_score = -1.0;
    let mut bpm10 = 580;
    while bpm10 <= 2000 {
        let bpm = bpm10 as f64 / 10.0;
        bpm10 += 5;
        let exact = 60.0 / (bpm * frame_sec);
        let l0 = exact.floor() as usize;
        let frac = exact - l0 as f64;
        if l0 < min_lag || l0 + 1 > max_lag {
            continue;
        }
        let r1 = acf[l0] as f64 * (1.0 - frac) + acf[l0 + 1] as f64 * frac;
        let at = |lag: f64| -> f64 {
            let l = lag.floor() as usize;
            if l + 1 <= max_lag {
                acf[l] as f64 * (1.0 - (lag - l as f64)) + acf[l + 1] as f64 * (lag - l as f64)
            } else {
                0.0
            }
        };
        let (r2, r3) = (at(exact * 2.0), at(exact * 3.0));
        let log_ratio = (bpm / 118.0).log2();
        let prior = (-0.5 * (log_ratio / 1.15) * (log_ratio / 1.15)).exp();
        let comb = (r1 + 0.35 * r2 + 0.18 * r3) * (0.78 + 0.22 * prior);
        if comb > best_score {
            best_score = comb;
            best_bpm = bpm;
        }
    }
    let local_max = |center: i64, radius: i64| -> f64 {
        let lo = (center - radius).max(0) as usize;
        let hi = (center + radius).min(n as i64 - 1) as usize;
        smooth[lo..=hi].iter().fold(0f64, |m, v| m.max(*v as f64))
    };
    let evaluate = |candidate: f64| -> (f64, f64) {
        let period = 60.0 / (candidate * frame_sec);
        if period < 4.0 {
            return (0.0, 0.0);
        }
        let radius = ((period * 0.12).floor() as i64).clamp(1, 2);
        let steps = (js_round(period) as i64).clamp(6, 48);
        let (mut max_on, mut off_assoc) = (0.0, 0.0);
        for s in 0..steps {
            let phase = s as f64 / steps as f64 * period;
            let (mut on, mut off, mut count) = (0.0, 0.0, 0);
            let mut pos = phase;
            while pos < (n - 1) as f64 {
                let idx = js_round(pos) as i64;
                let off_idx = js_round(pos + period * 0.5) as i64;
                on += local_max(idx, radius);
                if off_idx < n as i64 {
                    off += local_max(off_idx, radius);
                }
                count += 1;
                pos += period;
            }
            if count > 0 {
                let avg = on / count as f64;
                if avg > max_on {
                    max_on = avg;
                    off_assoc = off / count as f64;
                }
            }
        }
        (max_on, off_assoc)
    };
    if best_bpm <= 98.0 && best_bpm * 2.0 <= 196.0 {
        let (on, off) = evaluate(best_bpm);
        if on > 1e-6 && off / on > 0.42 {
            best_bpm = js_round(best_bpm * 2.0 * 10.0) / 10.0;
        }
    } else if best_bpm >= 132.0 {
        let half = js_round(best_bpm / 2.0 * 10.0) / 10.0;
        if half >= 60.0 {
            let (on, off) = evaluate(half);
            if on > 1e-6 && off / on < 0.18 {
                best_bpm = half;
            }
        }
    }
    js_round(best_bpm * 10.0) / 10.0
}

pub fn track_beats_dp(onset: &[f32], bpm: f64, frame_sec: f64, duration: f64) -> Vec<f64> {
    let n = onset.len();
    let period = 60.0 / (bpm * frame_sec);
    if n < 8 || period < 2.0 {
        return Vec::new();
    }
    let mut local = vec![0f32; n];
    let mut max_o = 0f32;
    for i in 0..n {
        let prev = if i > 0 { onset[i - 1] as f64 } else { 0.0 };
        let next = if i + 1 < n { onset[i + 1] as f64 } else { 0.0 };
        let v = (0.2 * prev + 0.6 * onset[i] as f64 + 0.2 * next) as f32;
        local[i] = v;
        if v > max_o {
            max_o = v;
        }
    }
    if (max_o as f64) > 1e-8 {
        for v in local.iter_mut() {
            *v = (*v as f64 / max_o as f64) as f32;
        }
    }
    let min_p = (js_round(period * 0.65) as i64).max(2);
    let max_p = (js_round(period * 1.5) as i64).max(min_p + 1);
    let mut cum = vec![0f32; n];
    let mut back = vec![-1i32; n];
    for i in 0..n as i64 {
        let (mut best_prev, mut best_val) = (-1i64, -1e9f64);
        let (lo, hi) = (i - max_p, i - min_p);
        if hi >= 0 {
            for k in lo.max(0)..=hi {
                let dev = ((i - k) as f64 / period).ln();
                let candidate = cum[k as usize] as f64 - 180.0 * dev * dev * 0.01;
                if candidate > best_val {
                    best_val = candidate;
                    best_prev = k;
                }
            }
        }
        if best_prev >= 0 && best_val > 0.0 {
            cum[i as usize] = (local[i as usize] as f64 + best_val) as f32;
            back[i as usize] = best_prev as i32;
        } else {
            cum[i as usize] = local[i as usize];
        }
    }
    let mut best_end = n - 1;
    let mut best_score = -1e9f64;
    let start = n.saturating_sub((period * 2.2).ceil() as usize);
    for i in start..n {
        if (cum[i] as f64) > best_score {
            best_score = cum[i] as f64;
            best_end = i;
        }
    }
    let mut frames = Vec::new();
    let mut cur = best_end as i64;
    while cur >= 0 {
        frames.push(cur as usize);
        cur = back[cur as usize] as i64;
    }
    frames.reverse();
    let mut times: std::collections::VecDeque<f64> = frames
        .iter()
        .map(|&f| {
            let val = local[f] as f64;
            let prev = if f > 0 { local[f - 1] as f64 } else { val };
            let next = if f + 1 < n { local[f + 1] as f64 } else { val };
            let denom = prev - 2.0 * val + next;
            let delta = if denom.abs() > 1e-6 { (0.5 * (prev - next) / denom).clamp(-0.5, 0.5) } else { 0.0 };
            round3((f as f64 + delta) * frame_sec)
        })
        .collect();
    if times.len() >= 2 {
        let period_sec = 60.0 / bpm;
        while times[0] - period_sec >= 0.05 {
            let t = round3(times[0] - period_sec);
            times.push_front(t);
        }
        while times[times.len() - 1] + period_sec < duration - 0.05 {
            let t = round3(times[times.len() - 1] + period_sec);
            times.push_back(t);
        }
    }
    times.into()
}

fn detect_downbeats(beats: &[f64], kick: &[f32], chroma: &[f32], frame_sec: f64) -> Vec<f64> {
    if beats.is_empty() {
        return Vec::new();
    }
    if beats.len() < 4 {
        return vec![beats[0]];
    }
    let mut scores = [0f64; 4];
    let n = kick.len() as i64;
    for (i, beat) in beats.iter().enumerate() {
        let f = (js_round(beat / frame_sec) as i64).max(0).min(n - 1);
        let u = f as usize;
        let mut energy = kick[u];
        if f > 0 && kick[u - 1] > energy {
            energy = kick[u - 1];
        }
        if f + 1 < n && kick[u + 1] > energy {
            energy = kick[u + 1];
        }
        let mut diff = 0f64;
        if f >= 2 && f + 2 < n {
            let (prev, now) = ((u - 2) * 12, (u + 1) * 12);
            for c in 0..12 {
                let d = chroma[now + c] as f64 - chroma[prev + c] as f64;
                diff += d * d;
            }
            diff = diff.sqrt();
        }
        scores[i % 4] += energy as f64 * 1.4 + diff * 0.6;
    }
    let mut best = 0;
    for p in 1..4 {
        if scores[p] > scores[best] {
            best = p;
        }
    }
    beats.iter().skip(best).step_by(4).copied().collect()
}

#[allow(clippy::too_many_arguments)]
fn segment_sections(rms: &[f32], perc: &[f32], lead: &[f32], chroma: &[f32], frame_sec: f64, duration: f64, genre: &str) -> J {
    if duration <= 12.0 || rms.len() < 20 {
        return json!([{"start": 0, "end": num(round2(duration)), "label": "verse", "energy": 0.5}]);
    }
    const STEP: f64 = 0.5;
    let per_block = (js_round(STEP / frame_sec) as usize).max(1);
    let blocks = (rms.len() / per_block).max(2);
    let mut b_rms = vec![0f32; blocks];
    let mut b_perc = vec![0f32; blocks];
    let mut b_lead = vec![0f32; blocks];
    let mut b_chroma = vec![0f32; blocks * 12];
    let (mut max_r, mut max_p, mut max_l) = (1e-8f64, 1e-8f64, 1e-8f64);
    for b in 0..blocks {
        let start = b * per_block;
        let end = rms.len().min(start + per_block);
        let len = end.saturating_sub(start).max(1) as f64;
        let (mut r, mut p, mut l) = (0f64, 0f64, 0f64);
        for f in start..end {
            r += rms[f] as f64;
            p += perc[f] as f64;
            l += lead[f] as f64;
            for c in 0..12 {
                b_chroma[b * 12 + c] = (b_chroma[b * 12 + c] as f64 + chroma[f * 12 + c] as f64) as f32;
            }
        }
        b_rms[b] = (r / len) as f32;
        b_perc[b] = (p / len) as f32;
        b_lead[b] = (l / len) as f32;
        max_r = max_r.max(b_rms[b] as f64);
        max_p = max_p.max(b_perc[b] as f64);
        max_l = max_l.max(b_lead[b] as f64);
    }
    for b in 0..blocks {
        b_rms[b] = (b_rms[b] as f64 / max_r) as f32;
        b_perc[b] = (b_perc[b] as f64 / max_p) as f32;
        b_lead[b] = (b_lead[b] as f64 / max_l) as f32;
        let mut norm = 0f64;
        for c in 0..12 {
            norm += b_chroma[b * 12 + c] as f64 * b_chroma[b * 12 + c] as f64;
        }
        let norm = norm.sqrt() + 1e-8;
        for c in 0..12 {
            b_chroma[b * 12 + c] = (b_chroma[b * 12 + c] as f64 / norm) as f32;
        }
    }
    let win = (blocks / 8).max(4).min(16);
    let mut novelty = vec![0f32; blocks];
    if blocks > win * 2 {
        for b in win..blocks - win {
            let (mut r_b, mut r_a, mut p_b, mut p_a) = (0f64, 0f64, 0f64, 0f64);
            let (mut c_b, mut c_a) = ([0f32; 12], [0f32; 12]);
            for k in 1..=win {
                r_b += b_rms[b - k] as f64;
                r_a += b_rms[b + k - 1] as f64;
                p_b += b_perc[b - k] as f64;
                p_a += b_perc[b + k - 1] as f64;
                for c in 0..12 {
                    c_b[c] = (c_b[c] as f64 + b_chroma[(b - k) * 12 + c] as f64) as f32;
                    c_a[c] = (c_a[c] as f64 + b_chroma[(b + k - 1) * 12 + c] as f64) as f32;
                }
            }
            let mut dist = 0f64;
            for c in 0..12 {
                let d = (c_a[c] as f64 - c_b[c] as f64) / win as f64;
                dist += d * d;
            }
            novelty[b] = ((r_a - r_b).abs() / win as f64 * 1.3 + (p_a - p_b).abs() / win as f64 * 0.9 + dist.sqrt() * 0.8) as f32;
        }
    }
    let min_gap = (blocks / 6).max(8).min(20);
    let mut bounds = vec![0usize];
    let mut last = 0;
    let max_nov = novelty.iter().fold(0f32, |m, v| if *v > m { *v } else { m }) as f64;
    if max_nov > 1e-6 && blocks > win * 2 {
        for b in win..blocks - win {
            if novelty[b] as f64 > max_nov * 0.34 && novelty[b] >= novelty[b - 1] && novelty[b] >= novelty[b + 1] && b - last >= min_gap {
                bounds.push(b);
                last = b;
            }
        }
    }
    if blocks - bounds[bounds.len() - 1] < 8 && bounds.len() > 1 {
        bounds.pop();
    }
    bounds.push(blocks);
    struct Raw {
        start: f64,
        end: f64,
        energy: f64,
        perc: f64,
        lead: f64,
    }
    let mut raw = Vec::new();
    let mut highest = 0f64;
    let count = bounds.len() - 1;
    for i in 0..count {
        let (s, e) = (bounds[i], bounds[i + 1]);
        let len = e.saturating_sub(s).max(1) as f64;
        let (mut en, mut pe, mut le) = (0f64, 0f64, 0f64);
        for b in s..e {
            en += b_rms[b] as f64;
            pe += b_perc[b] as f64;
            le += b_lead[b] as f64;
        }
        let energy = en / len;
        if energy > highest {
            highest = energy;
        }
        raw.push(Raw { start: if i == 0 { 0.0 } else { round2(s as f64 * STEP) }, end: if i == count - 1 { round2(duration) } else { round2(e as f64 * STEP) }, energy: round2(energy), perc: pe / len, lead: le / len });
    }
    let peak = if genre == "electronic" || genre == "hiphop" { "drop" } else { "chorus" };
    let total = raw.len();
    raw.iter()
        .enumerate()
        .map(|(i, sec)| {
            let label = if i == 0 && total > 1 && sec.energy < highest * 0.78 && sec.end <= 38.0 {
                "intro"
            } else if i == total - 1 && total > 2 && sec.energy < highest * 0.72 {
                "outro"
            } else if sec.energy >= highest * 0.82 && sec.perc >= 0.45 {
                peak
            } else if sec.lead >= 0.72 && sec.energy >= highest * 0.65 && genre == "rock" {
                "solo"
            } else if sec.energy < highest * 0.48 && i > 0 && i < total - 1 {
                "breakdown"
            } else {
                "verse"
            };
            json!({"start": num(sec.start), "end": num(sec.end), "label": label, "energy": num(sec.energy)})
        })
        .collect()
}

pub struct GenreStats {
    pub bpm: f64,
    pub perc_ratio: f64,
    pub sub_bass_ratio: f64,
    pub mid_harmonic_ratio: f64,
    pub high_hat_ratio: f64,
}

pub fn infer_genre(stats: &GenreStats, meta: &J) -> (&'static str, Vec<&'static str>) {
    use regex::Regex;
    static ROCK: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:metal|rock|punk|grunge|hardcore|guitar|alternative|indie rock|anadolu rock)(?-u:\b)").unwrap());
    static ELECTRONIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:edm|techno|house|trance|dubstep|dnb|drum and bass|phonk|synthwave|electro|remix|club|dj)(?-u:\b)").unwrap());
    static HIPHOP: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:hip[\s-]?hop|rap|trap|drill|808|boom bap|r&b)(?-u:\b)").unwrap());
    static ACOUSTIC: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?-u:\b)(?:acoustic|akustik|unplugged|piano|piyano|folk|jazz|lofi|lo-fi|classical|ambient|ballad)(?-u:\b)").unwrap());
    let t = |k: &str| crate::util::text(meta, k);
    let text = format!("{} {} {}", t("title"), t("artist"), t("genre")).to_lowercase();
    let genre = if ROCK.is_match(&text) {
        "rock"
    } else if ELECTRONIC.is_match(&text) {
        "electronic"
    } else if HIPHOP.is_match(&text) {
        "hiphop"
    } else if ACOUSTIC.is_match(&text) {
        "acoustic"
    } else if stats.perc_ratio < 0.24 && stats.sub_bass_ratio < 0.28 {
        "acoustic"
    } else if stats.sub_bass_ratio > 0.44 && (65.0..=105.0).contains(&stats.bpm) && stats.mid_harmonic_ratio < 0.36 {
        "hiphop"
    } else if stats.sub_bass_ratio > 0.38 && stats.high_hat_ratio > 0.22 && (stats.bpm >= 122.0 || stats.mid_harmonic_ratio < 0.34) {
        "electronic"
    } else if stats.mid_harmonic_ratio >= 0.34 {
        "rock"
    } else if stats.bpm >= 120.0 {
        "electronic"
    } else {
        "rock"
    };
    let instruments = match genre {
        "rock" => vec!["electric_guitar", "drums", "bass"],
        "electronic" => vec!["turntable", "drums", "synth", "bass"],
        "hiphop" => vec!["turntable", "drums", "bass"],
        _ => vec!["acoustic_guitar", "cajon", "bass"],
    };
    (genre, instruments)
}

fn nums(values: &[f64]) -> J {
    J::Array(values.iter().map(|v| num(*v)).collect())
}

fn hypot(a: f32, b: f32) -> f32 {
    (a as f64).hypot(b as f64) as f32
}

fn log1p(v: f32, scale: f64) -> f64 {
    (v as f64 * scale).ln_1p()
}

pub fn analyze_pcm(samples: &[f32], sample_rate: usize, meta: &J) -> J {
    let max_samples = samples.len().min(sample_rate * MAX_ANALYZE_SECONDS);
    let duration = max_samples as f64 / sample_rate as f64;
    if max_samples < FFT_SIZE {
        return json!({
            "version": ANALYZER_VERSION, "bpm": 120, "duration": num(round2(duration)), "beats": [], "downbeats": [],
            "sections": [{"start": 0, "end": num(round2(duration)), "label": "verse", "energy": 0.2}],
            "drums": {"kick": [], "snare": [], "hat": [], "crash": [], "fills": []},
            "activity": {"step": 0.5, "drums": [], "guitar": [], "bass": [], "dominantPitch": []},
            "genre": "rock", "instruments": ["electric_guitar", "drums", "bass"], "aiClassified": false,
        });
    }
    let frames = max_samples / HOP_SIZE + 1;
    let frame_sec = HOP_SIZE as f64 / sample_rate as f64;
    let bin_hz = sample_rate as f64 / FFT_SIZE as f64;
    let half = (FFT_SIZE >> 1) as i64;
    let mut mag = vec![0f32; frames * HPSS_BINS];
    let mut hat_band = vec![0f32; frames];
    let mut rms = vec![0f32; frames];
    let mut real = vec![0f32; FFT_SIZE];
    let mut imag = vec![0f32; FFT_SIZE];
    let bin = |hz: f64| js_round(hz / bin_hz) as usize;
    let hat_start = (FFT_SIZE / 2 - 2).min(HPSS_BINS.max(bin(5800.0)));
    let hat_end = (FFT_SIZE / 2 - 1).min(bin(10800.0));
    let t = &*TABLES;
    for f in 0..frames {
        let start = (f * HOP_SIZE) as i64 - half;
        let mut sum_sq = 0f64;
        for i in 0..FFT_SIZE {
            let idx = start + i as i64;
            let s = if idx >= 0 && (idx as usize) < max_samples { samples[idx as usize] } else { 0.0 };
            sum_sq += s as f64 * s as f64;
            real[i] = (s as f64 * t.hann[i] as f64) as f32;
            imag[i] = 0.0;
        }
        rms[f] = (sum_sq / FFT_SIZE as f64).sqrt() as f32;
        fft2048(&mut real, &mut imag);
        let row = f * HPSS_BINS;
        for b in 0..HPSS_BINS {
            mag[row + b] = hypot(real[b], imag[b]);
        }
        let mut hat = 0f64;
        for b in hat_start..=hat_end {
            hat += (real[b] as f64).hypot(imag[b] as f64);
        }
        hat_band[f] = (hat / (hat_end - hat_start + 1).max(1) as f64) as f32;
    }
    let (sh, sp) = compute_hpss(&mag, frames, HPSS_BINS);
    let lo_bin = |hz: f64| bin(hz).max(1);
    let hi_bin = |hz: f64| (HPSS_BINS - 1).min(bin(hz));
    let (kick_lo, kick_hi) = (lo_bin(35.0), hi_bin(130.0));
    let (body_lo, body_hi) = (lo_bin(155.0), hi_bin(420.0));
    let (wire_lo, wire_hi) = (lo_bin(1700.0), hi_bin(5400.0));
    let (bass_lo, bass_hi) = (lo_bin(45.0), hi_bin(240.0));
    let (guitar_lo, guitar_hi) = (lo_bin(220.0), hi_bin(3800.0));
    let (lead_lo, lead_hi) = (lo_bin(900.0), hi_bin(4200.0));
    let mut kick_flux = vec![0f32; frames];
    let mut snare_flux = vec![0f32; frames];
    let mut hat_flux = vec![0f32; frames];
    let mut guitar_flux = vec![0f32; frames];
    let mut bass_flux = vec![0f32; frames];
    let mut broad = vec![0f32; frames];
    let mut perc_env = vec![0f32; frames];
    let mut bass_env = vec![0f32; frames];
    let mut guitar_env = vec![0f32; frames];
    let mut lead_env = vec![0f32; frames];
    let mut chroma = vec![0f32; frames * 12];
    let (mut total_sub, mut total_mid, mut total_perc, mut total_harm, mut total_hat) = (0f64, 0f64, 0f64, 0f64, 0f64);
    let mut pitch = vec![-1i8; HPSS_BINS];
    for (b, p) in pitch.iter_mut().enumerate().skip(2) {
        let hz = b as f64 * bin_hz;
        if (65.0..=2600.0).contains(&hz) {
            let midi = js_round(69.0 + 12.0 * (hz / 440.0).log2()) as i64;
            *p = midi.rem_euclid(12) as i8;
        }
    }
    let span = |lo: usize, hi: usize| (hi as i64 - lo as i64 + 1).max(1) as f64;
    for f in 0..frames {
        let off = f * HPSS_BINS;
        let prev_off = if f > 0 { (f - 1) * HPSS_BINS } else { off };
        let ahead_off = (frames - 1).min(f + 4) * HPSS_BINS;
        let (mut k_flux, mut k_energy) = (0f64, 0f64);
        for b in kick_lo..=kick_hi {
            let cur_mag = mag[off + b];
            let prev_mag = if f > 0 { mag[prev_off + b] } else { cur_mag };
            let (cur, prv) = (log1p(cur_mag, 14.0), log1p(prev_mag, 14.0));
            if cur > prv {
                let sustained = f + 4 < frames && mag[ahead_off + b] as f64 > cur_mag as f64 * 0.82 && sh[off + b] as f64 > sp[off + b] as f64 * 1.6;
                k_flux += (cur - prv) * if sustained { 0.12 } else { 1.0 };
            }
            k_energy += cur_mag as f64;
        }
        let mut body = 0f64;
        for b in body_lo..=body_hi {
            let cur = log1p(sp[off + b], 12.0);
            let prv = if f > 0 { log1p(sp[prev_off + b], 12.0) } else { cur };
            if cur > prv {
                body += cur - prv;
            }
        }
        let (mut wire, mut wire_energy) = (0f64, 0f64);
        for b in wire_lo..=wire_hi {
            let cur = log1p(sp[off + b], 16.0);
            let prv = if f > 0 { log1p(sp[prev_off + b], 16.0) } else { cur };
            if cur > prv {
                wire += cur - prv;
            }
            wire_energy += sp[off + b] as f64;
        }
        body /= span(body_lo, body_hi);
        wire /= span(wire_lo, wire_hi);
        wire_energy /= span(wire_lo, wire_hi);
        k_flux /= span(kick_lo, kick_hi);
        let wire_ratio = wire / (k_flux + 1e-6);
        let gate = if (wire > 0.012 || wire_energy > 0.015) && wire_ratio >= 0.2 { 1.0 } else { 0.0 };
        let sn = (0.38 * body + 0.62 * wire * 1.8 + 0.25 * (body * wire * 2.0).sqrt()) * gate;
        let dominance = if k_flux > wire * 1.35 { 1.0 } else { 0.45 };
        kick_flux[f] = (k_flux * dominance) as f32;
        snare_flux[f] = sn as f32;
        let cur_hat = log1p(hat_band[f], 28.0);
        let prv_hat = if f > 0 { log1p(hat_band[f - 1], 28.0) } else { cur_hat };
        hat_flux[f] = if cur_hat > prv_hat { (cur_hat - prv_hat) as f32 } else { 0.0 };
        let (mut b_harm, mut b_log) = (0f64, 0f64);
        for b in bass_lo..=bass_hi {
            b_harm += sh[off + b] as f64;
            if f > 0 {
                let (cur, prv) = (log1p(sh[off + b], 12.0), log1p(sh[prev_off + b], 12.0));
                if cur > prv {
                    b_log += cur - prv;
                }
            }
        }
        b_log /= span(bass_lo, bass_hi);
        let (mut g_harm, mut g_flux, mut g_log_h, mut g_log_p) = (0f64, 0f64, 0f64, 0f64);
        for b in guitar_lo..=guitar_hi {
            g_harm += sh[off + b] as f64;
            if f > 0 {
                let diff = sh[off + b] as f64 - sh[prev_off + b] as f64;
                if diff > 0.0 {
                    g_flux += diff;
                }
                let (ch, ph) = (log1p(sh[off + b], 10.0), log1p(sh[prev_off + b], 10.0));
                if ch > ph {
                    g_log_h += ch - ph;
                }
                let (cp, pp) = (log1p(sp[off + b], 10.0), log1p(sp[prev_off + b], 10.0));
                if cp > pp {
                    g_log_p += cp - pp;
                }
            }
        }
        let g_bins = span(guitar_lo, guitar_hi);
        g_log_h /= g_bins;
        g_log_p /= g_bins;
        let boost = (0.35 + g_log_p * 6.5).min(1.6);
        guitar_flux[f] = if g_harm / g_bins > 0.015 { (g_log_h * boost) as f32 } else { 0.0 };
        bass_flux[f] = if b_harm / span(bass_lo, bass_hi) > 0.02 { b_log as f32 } else { 0.0 };
        let mut l_harm = 0f64;
        for b in lead_lo..=lead_hi {
            l_harm += sh[off + b] as f64;
        }
        let (mut p_sum, mut h_sum) = (0f64, 0f64);
        for b in 1..HPSS_BINS {
            p_sum += sp[off + b] as f64;
            h_sum += sh[off + b] as f64;
            if pitch[b] >= 0 {
                let idx = f * 12 + pitch[b] as usize;
                chroma[idx] = (chroma[idx] as f64 + sh[off + b] as f64) as f32;
            }
        }
        perc_env[f] = (p_sum + hat_band[f] as f64 * 32.0) as f32;
        bass_env[f] = (b_harm / span(bass_lo, bass_hi)) as f32;
        guitar_env[f] = (g_harm / g_bins) as f32;
        lead_env[f] = (l_harm / span(lead_lo, lead_hi)) as f32;
        broad[f] = ((g_flux / g_bins) * 0.25) as f32;
        total_sub += k_energy;
        total_mid += g_harm;
        total_perc += perc_env[f] as f64;
        total_harm += h_sum;
        total_hat += hat_band[f] as f64 * 40.0;
    }
    let (mut max_k, mut max_s, mut max_h, mut max_g) = (0.02f64, 0.015f64, 0.02f64, 0.02f64);
    for f in 0..frames {
        max_k = max_k.max(kick_flux[f] as f64);
        max_s = max_s.max(snare_flux[f] as f64);
        max_h = max_h.max(hat_flux[f] as f64);
        max_g = max_g.max(broad[f] as f64);
    }
    for f in 0..frames {
        broad[f] = (kick_flux[f] as f64 / max_k * 1.15 + snare_flux[f] as f64 / max_s * 1.10 + hat_flux[f] as f64 / max_h * 0.35 + broad[f] as f64 / max_g * 0.25) as f32;
    }
    let opts = |k_mad, min_abs, min_max_val, min_raw_val, refractory_sec| PeakOptions { k_mad, min_abs, min_max_val, min_raw_val, refractory_sec };
    let kick_events = pick_onset_peaks(&kick_flux, frame_sec, opts(2.2, 0.12, 0.12, 0.075, 0.105));
    let snare_events = pick_onset_peaks(&snare_flux, frame_sec, opts(2.3, 0.12, 0.045, 0.03, 0.12));
    let hat_events = pick_onset_peaks(&hat_flux, frame_sec, opts(2.2, 0.12, 0.055, 0.035, 0.075));
    let guitar_events = pick_onset_peaks(&guitar_flux, frame_sec, opts(2.35, 0.15, 0.05, 0.028, 0.14));
    let bass_events = pick_onset_peaks(&bass_flux, frame_sec, opts(2.25, 0.14, 0.05, 0.028, 0.14));
    let mut crash: Vec<f64> = Vec::new();
    let sustain = (js_round(0.18 / frame_sec) as usize).max(2);
    for h in &hat_events {
        if h.strength < 0.52 {
            continue;
        }
        let (mut after, mut count) = (0f64, 0);
        let mut k = 1;
        while k <= sustain && h.frame + k < frames {
            after += hat_band[h.frame + k] as f64;
            count += 1;
            k += 1;
        }
        if count > 0 && after / count as f64 >= hat_band[h.frame] as f64 * 0.42 && crash.last().map(|l| h.time - l > 0.8).unwrap_or(true) {
            crash.push(h.time);
        }
    }
    let mut merged: Vec<f64> = snare_events.iter().chain(kick_events.iter()).map(|e| e.time).collect();
    merged.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut fills: Vec<(f64, f64)> = Vec::new();
    let mut idx = 0;
    while idx < merged.len() {
        let mut end = idx;
        while end + 1 < merged.len() && merged[end + 1] - merged[idx] <= 0.75 {
            end += 1;
        }
        if end - idx + 1 >= 5 {
            let (fs, fe) = (round2(merged[idx]), round2(merged[end] + 0.12));
            match fills.last_mut() {
                Some(last) if fs - last.1 < 0.35 => last.1 = fe,
                _ => fills.push((fs, fe)),
            }
            idx = end + 1;
        } else {
            idx += 1;
        }
    }
    let bpm = estimate_tempo_bpm(&broad, frame_sec);
    let beats = track_beats_dp(&broad, bpm, frame_sec, duration);
    let downbeats = detect_downbeats(&beats, &kick_flux, &chroma, frame_sec);
    let total_spec = total_perc + total_harm + 1e-8;
    let stats = GenreStats { bpm, perc_ratio: total_perc / total_spec, sub_bass_ratio: total_sub / (total_sub + total_mid + 1e-8), mid_harmonic_ratio: total_mid / total_spec, high_hat_ratio: total_hat / (total_perc + 1e-8) };
    let (genre, instruments) = infer_genre(&stats, meta);
    let sections = segment_sections(&rms, &perc_env, &lead_env, &chroma, frame_sec, duration, genre);
    const ACT_STEP: f64 = 0.5;
    let per_step = (js_round(ACT_STEP / frame_sec) as usize).max(1);
    let act_len = frames.div_ceil(per_step).max(1);
    let (mut drums_act, mut guitar_act, mut bass_act, mut dom) = (vec![0f64; act_len], vec![0f64; act_len], vec![0f64; act_len], vec![0i64; act_len]);
    let (mut max_d, mut max_g2, mut max_b) = (1e-8f64, 1e-8f64, 1e-8f64);
    for i in 0..act_len {
        let s = i * per_step;
        let e = frames.min(s + per_step);
        let len = e.saturating_sub(s).max(1) as f64;
        let (mut d, mut g, mut b) = (0f64, 0f64, 0f64);
        let mut sum = [0f32; 12];
        for f in s..e {
            d += perc_env[f] as f64;
            g += guitar_env[f] as f64;
            b += bass_env[f] as f64;
            for c in 0..12 {
                sum[c] = (sum[c] as f64 + chroma[f * 12 + c] as f64) as f32;
            }
        }
        drums_act[i] = d / len;
        guitar_act[i] = g / len;
        bass_act[i] = b / len;
        max_d = max_d.max(drums_act[i]);
        max_g2 = max_g2.max(guitar_act[i]);
        max_b = max_b.max(bass_act[i]);
        let mut best = 0;
        for c in 1..12 {
            if sum[c] > sum[best] {
                best = c;
            }
        }
        dom[i] = best as i64;
    }
    let times = |events: &[Event]| -> Vec<f64> { events.iter().map(|e| e.time).collect() };
    let (kick_t, snare_t, hat_t, guitar_t, bass_t) = (times(&kick_events), times(&snare_events), times(&hat_events), times(&guitar_events), times(&bass_events));
    let has = |list: &[f64], a: f64, b: f64| -> bool {
        for &t in list {
            if t >= a && t <= b {
                return true;
            }
            if t > b {
                break;
            }
        }
        false
    };
    let (norm_d, norm_g, norm_b) = (max_d.max(0.25), max_g2.max(0.08), max_b.max(0.08));
    for i in 0..act_len {
        let (t0, t1) = (i as f64 * ACT_STEP, (i + 1) as f64 * ACT_STEP);
        let drum_hit = has(&kick_t, t0 - 0.15, t1 + 0.15) || has(&snare_t, t0 - 0.15, t1 + 0.15) || has(&hat_t, t0 - 0.12, t1 + 0.12);
        let guitar_hit = has(&guitar_t, t0 - 0.22, t1 + 0.22);
        let bass_hit = has(&bass_t, t0 - 0.22, t1 + 0.22) || (bass_act[i] > norm_b * 0.25 && has(&kick_t, t0 - 0.15, t1 + 0.15));
        drums_act[i] = if drum_hit { round2((drums_act[i] / norm_d).min(1.0)) } else { 0.0 };
        guitar_act[i] = if guitar_hit { round2((guitar_act[i] / norm_g).min(1.0)) } else { 0.0 };
        bass_act[i] = if bass_hit { round2((bass_act[i] / norm_b).min(1.0)) } else { 0.0 };
    }
    json!({
        "version": ANALYZER_VERSION, "bpm": num(bpm), "duration": num(round2(duration)), "beats": nums(&beats), "downbeats": nums(&downbeats), "sections": sections,
        "guitarOnsets": nums(&guitar_t), "bassOnsets": nums(&bass_t),
        "drums": {"kick": nums(&kick_t), "snare": nums(&snare_t), "hat": nums(&hat_t), "crash": nums(&crash), "guitar": nums(&guitar_t), "bass": nums(&bass_t), "fills": fills.iter().map(|(s, e)| json!({"start": num(*s), "end": num(*e)})).collect::<Vec<_>>()},
        "activity": {"step": ACT_STEP, "drums": nums(&drums_act), "guitar": nums(&guitar_act), "bass": nums(&bass_act), "dominantPitch": dom},
        "genre": genre, "instruments": instruments, "aiClassified": false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kisa_ses_varsayilan_harita_verir() {
        let out = analyze_pcm(&[0.0; 100], 22050, &json!({}));
        assert_eq!(out["bpm"], 120);
        assert_eq!(out["genre"], "rock");
        assert_eq!(out["sections"][0]["label"], "verse");
    }

    #[test]
    fn fft_tek_frekansi_dogru_kovaya_koyar() {
        let (mut re, mut im) = (vec![0f32; FFT_SIZE], vec![0f32; FFT_SIZE]);
        for (i, r) in re.iter_mut().enumerate() {
            *r = (2.0 * std::f64::consts::PI * 10.0 * i as f64 / FFT_SIZE as f64).cos() as f32;
        }
        fft2048(&mut re, &mut im);
        let peak = (0..FFT_SIZE / 2).max_by(|a, b| hypot(re[*a], im[*a]).partial_cmp(&hypot(re[*b], im[*b])).unwrap()).unwrap();
        assert_eq!(peak, 10);
    }

    #[test]
    fn medyan() {
        assert_eq!(median_of_buf(&mut [3.0, 1.0, 2.0]), 2.0);
        assert_eq!(median_of_buf(&mut [4.0, 1.0, 2.0, 3.0]), 2.5);
    }

    #[test]
    fn tur_meta_veriden_cikarilir() {
        let s = GenreStats { bpm: 120.0, perc_ratio: 0.5, sub_bass_ratio: 0.3, mid_harmonic_ratio: 0.2, high_hat_ratio: 0.1 };
        assert_eq!(infer_genre(&s, &json!({"title": "Anadolu Rock Parça"})).0, "rock");
        assert_eq!(infer_genre(&s, &json!({"title": "Techno"})).0, "electronic");
        assert_eq!(infer_genre(&s, &json!({"title": "Türkçe Rap"})).0, "hiphop");
        assert_eq!(infer_genre(&s, &json!({"title": "Akustik"})).1[0], "acoustic_guitar");
    }
}
