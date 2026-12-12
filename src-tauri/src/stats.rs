//! Kulak Süresi istatistikleri. Sık gelen kayıtlar bellekte toplanır, dakikada bir yazılır.
use crate::store::Store;
use crate::util::{js_round, num, text, J};
use chrono::{Duration, Local};
use parking_lot::Mutex;
use serde_json::json;
use std::collections::HashMap;
use std::sync::LazyLock;

/// `yearTrackSeconds` anahtarları `<yıl>|<şarkı kimliği>` biçimindedir; yıl özeti ve dışa aktarma bunu kullanır.
/// Bu kayıt eklenmeden önceki yıllar için şarkı bazlı döküm yoktur, yalnızca günlük süreler vardır.
const MAPS: [&str; 8] = ["perDay", "perFormat", "eightDStyleSeconds", "trackSeconds", "fxSeconds", "speedSeconds", "eqSeconds", "yearTrackSeconds"];
const COUNTERS: [&str; 4] = ["totalSeconds", "songStartCount", "speedWeightedSeconds", "speedTotalSeconds"];

fn defaults() -> J {
    json!({"totalSeconds":0,"perDay":{},"perFormat":{},"eightDStyleSeconds":{},"trackSeconds":{},"songStartCount":0,"fxSeconds":{},"speedSeconds":{},"eqSeconds":{},"speedWeightedSeconds":0,"speedTotalSeconds":0,"yearTrackSeconds":{}})
}

#[derive(Default)]
struct Pending {
    maps: HashMap<&'static str, Vec<(String, f64)>>,
    counters: HashMap<&'static str, f64>,
    timer: bool,
}

impl Pending {
    fn add(&mut self, map: &'static str, key: &str, value: f64) {
        if key.is_empty() {
            return;
        }
        let list = self.maps.entry(map).or_default();
        match list.iter_mut().find(|(k, _)| k == key) {
            Some(entry) => entry.1 += value,
            None => list.push((key.to_string(), value)),
        }
    }

    fn count(&mut self, key: &'static str, value: f64) {
        *self.counters.entry(key).or_default() += value;
    }
}

static STORE: LazyLock<Mutex<Store>> = LazyLock::new(|| Mutex::new(Store::open("stats", defaults())));
static PENDING: LazyLock<Mutex<Pending>> = LazyLock::new(|| Mutex::new(Pending::default()));

pub fn today_key() -> String {
    Local::now().format("%Y-%m-%d").to_string()
}

pub fn date_key_days_ago(days: i64) -> String {
    (Local::now() - Duration::days(days)).format("%Y-%m-%d").to_string()
}

fn sum_last_days(per_day: &J, days: i64) -> f64 {
    (0..days).map(|i| per_day.get(date_key_days_ago(i)).and_then(J::as_f64).unwrap_or(0.0)).sum()
}

pub fn flush() {
    let mut pending = PENDING.lock();
    if pending.counters.get("totalSeconds").copied().unwrap_or(0.0) == 0.0 && pending.counters.get("songStartCount").copied().unwrap_or(0.0) == 0.0 {
        return;
    }
    let mut store = STORE.lock();
    for key in COUNTERS {
        let current = store.get(key).and_then(J::as_f64).unwrap_or(0.0);
        store.put(key, num(current + pending.counters.get(key).copied().unwrap_or(0.0)));
    }
    for map in MAPS {
        let mut current = store.get_or_null(map);
        if !current.is_object() {
            current = json!({});
        }
        for (key, value) in pending.maps.get(map).into_iter().flatten() {
            let old = current.get(key).and_then(J::as_f64).unwrap_or(0.0);
            current[key.as_str()] = num(old + value);
        }
        store.put(map, current);
    }
    store.commit();
    pending.maps.clear();
    pending.counters.clear();
}

fn schedule_flush(pending: &mut Pending) {
    if pending.timer {
        return;
    }
    pending.timer = true;
    tauri::async_runtime::spawn(async {
        tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        PENDING.lock().timer = false;
        flush();
    });
}

pub fn record_chunk(payload: &J) {
    let seconds = payload.get("seconds").and_then(J::as_f64).unwrap_or(0.0);
    if seconds <= 0.0 || !seconds.is_finite() {
        return;
    }
    let mut p = PENDING.lock();
    add_chunk(&mut p, payload, seconds);
    schedule_flush(&mut p);
}

fn add_chunk(p: &mut Pending, payload: &J, seconds: f64) {
    p.count("totalSeconds", seconds);
    p.add("perDay", &today_key(), seconds);
    p.add("perFormat", text(payload, "format"), seconds);
    if crate::util::flag(payload, "using8D") {
        p.add("eightDStyleSeconds", text(payload, "eightDStyle"), seconds);
    }
    p.add("trackSeconds", text(payload, "trackId"), seconds);
    if !text(payload, "trackId").is_empty() {
        p.add("yearTrackSeconds", &format!("{}|{}", &today_key()[..4], text(payload, "trackId")), seconds);
    }
    let fx = text(payload, "fxMode");
    p.add("fxSeconds", &if fx.is_empty() { "normal".to_string() } else { fx.to_lowercase() }, seconds);
    let rate = payload.get("playbackRate").and_then(J::as_f64).filter(|r| *r > 0.0).unwrap_or(1.0);
    let rounded = js_round(rate * 20.0) / 20.0;
    p.add("speedSeconds", &format!("{rounded:.2}×"), seconds);
    p.count("speedWeightedSeconds", rate * seconds);
    p.count("speedTotalSeconds", seconds);
    let eq = text(payload, "eqProfile");
    p.add("eqSeconds", &if eq.is_empty() { "flat".to_string() } else { eq.to_lowercase() }, seconds);
}

pub fn record_song_start() {
    let mut p = PENDING.lock();
    p.count("songStartCount", 1.0);
    schedule_flush(&mut p);
}

pub fn remove_track(track_id: &str) {
    flush();
    let mut store = STORE.lock();
    let mut seconds = store.get_or_null("trackSeconds");
    if let Some(map) = seconds.as_object_mut() {
        if map.remove(track_id).is_some() {
            store.set("trackSeconds", seconds);
        }
    }
    let mut yearly = store.get_or_null("yearTrackSeconds");
    if let Some(map) = yearly.as_object_mut() {
        let suffix = format!("|{track_id}");
        let before = map.len();
        map.retain(|key, _| !key.ends_with(&suffix));
        if map.len() != before {
            store.set("yearTrackSeconds", yearly);
        }
    }
}

pub fn track_seconds_map() -> J {
    flush();
    STORE.lock().get_or_null("trackSeconds")
}

fn sorted(map: &J) -> Vec<(String, f64)> {
    let mut items: Vec<(String, f64)> = map.as_object().map(|m| m.iter().map(|(k, v)| (k.clone(), v.as_f64().unwrap_or(0.0))).collect()).unwrap_or_default();
    items.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    items
}

fn percent(part: f64, total: f64) -> i64 {
    if total != 0.0 {
        js_round(part / total * 100.0) as i64
    } else {
        0
    }
}

fn name_fx(id: &str) -> String {
    match id {
        "normal" => "Normal (Orijinal)",
        "nightcore" => "Nightcore (1.25×)",
        "slowed" => "Slowed + Reverb (0.85×)",
        "bassboost" => "Bass Boost (+8dB)",
        "karaoke" => "Karaoke (Enstrümantal)",
        other => other,
    }
    .to_string()
}

fn name_eq(id: &str) -> String {
    match id {
        "flat" => "Düz (Flat)",
        "bass" => "Bas Vurgulu",
        "rock" => "Rock",
        "pop" => "Pop",
        "vocal" => "Vokal",
        "treble" => "Tiz Vurgulu",
        "classical" => "Klasik",
        "custom" => "Özel 10-Bant",
        other => other,
    }
    .to_string()
}

pub fn get_stats(find_track: &dyn Fn(&str) -> Option<J>) -> J {
    flush();
    let data = STORE.lock().all();
    compute(&data, find_track)
}

fn compute(data: &J, find_track: &dyn Fn(&str) -> Option<J>) -> J {
    let empty = json!({});
    let m = |k: &str| data.get(k).filter(|v| v.is_object()).unwrap_or(&empty);
    let n = |k: &str| data.get(k).and_then(J::as_f64).unwrap_or(0.0);
    let total = n("totalSeconds");
    let starts = n("songStartCount");
    let per_day = m("perDay");
    let formats = sorted(m("perFormat"));
    let eight = sorted(m("eightDStyleSeconds"));
    let tracks = sorted(m("trackSeconds"));
    let fx = sorted(m("fxSeconds"));
    let speed = sorted(m("speedSeconds"));
    let eq = sorted(m("eqSeconds"));
    let top_track = tracks.first();
    let top_info = top_track.and_then(|(id, _)| find_track(id));
    let top_tracks: Vec<J> = tracks
        .iter()
        .take(10)
        .filter_map(|(id, seconds)| find_track(id).map(|info| json!({"trackId": id, "seconds": num(*seconds), "title": info.get("title"), "artist": info.get("artist"), "cover": info.get("cover")})))
        .collect();
    let fx_entry = |(id, secs): &(String, f64)| json!({"id": id, "name": name_fx(id), "seconds": num(*secs), "percentage": percent(*secs, total)});
    let fx_active: f64 = fx.iter().filter(|(id, _)| id != "normal").map(|(_, s)| s).sum();
    let weighted = n("speedWeightedSeconds");
    let speed_total = n("speedTotalSeconds");
    let eight_total: f64 = eight.iter().map(|(_, s)| s).sum();
    let mut artists: Vec<(String, f64)> = Vec::new();
    for (id, secs) in &tracks {
        if let Some(info) = find_track(id) {
            let artist = text(&info, "artist").trim().to_string();
            if artist.is_empty() {
                continue;
            }
            match artists.iter_mut().find(|(a, _)| *a == artist) {
                Some(entry) => entry.1 += secs,
                None => artists.push((artist, *secs)),
            }
        }
    }
    artists.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    json!({
        "topTracks": top_tracks,
        "todaySeconds": num(per_day.get(today_key()).and_then(J::as_f64).unwrap_or(0.0)),
        "weekSeconds": num(sum_last_days(per_day, 7)),
        "monthSeconds": num(sum_last_days(per_day, 30)),
        "totalSeconds": num(total),
        "songStartCount": num(starts),
        "averageSecondsPerSong": if starts != 0.0 { js_round(total / starts) as i64 } else { 0 },
        "topFormat": formats.first().map(|(k, _)| json!(k)).unwrap_or(J::Null),
        "topFormatSeconds": num(formats.first().map(|(_, s)| *s).unwrap_or(0.0)),
        "topEightDStyle": eight.first().map(|(k, _)| json!(k)).unwrap_or(J::Null),
        "topEightDSeconds": num(eight.first().map(|(_, s)| *s).unwrap_or(0.0)),
        "topTrackId": top_track.map(|(k, _)| json!(k)).unwrap_or(J::Null),
        "topTrackSeconds": num(top_track.map(|(_, s)| *s).unwrap_or(0.0)),
        "topTrackTitle": top_info.as_ref().and_then(|i| i.get("title").cloned()).unwrap_or(J::Null),
        "topFx": fx.first().map(fx_entry).unwrap_or(J::Null),
        "fxBreakdown": fx.iter().map(fx_entry).collect::<Vec<_>>(),
        "fxActiveSeconds": num(fx_active),
        "fxActivePercentage": percent(fx_active, total),
        "topSpeed": speed.first().map(|(k, _)| k.clone()).unwrap_or_else(|| "1.00×".to_string()),
        "averageSpeed": if speed_total > 0.0 { format!("{:.2}×", weighted / speed_total) } else { "1.00×".to_string() },
        "speedBreakdown": speed.iter().map(|(k, s)| json!({"speed": k, "seconds": num(*s), "percentage": percent(*s, total)})).collect::<Vec<_>>(),
        "topEq": eq.first().map(|(id, s)| json!({"id": id, "name": name_eq(id), "seconds": num(*s), "percentage": percent(*s, total)})).unwrap_or(J::Null),
        "eightDTotalSeconds": num(eight_total),
        "eightDPercentage": percent(eight_total, total),
        "topArtist": artists.first().map(|(a, s)| json!({"artist": a, "seconds": num(*s), "percentage": percent(*s, total)})).unwrap_or(J::Null),
    })
}

/// Neptune Wrapped özeti (listeningStats.js).
pub fn generate_wrapped(tracks: &[J], favorite_fx: Option<&str>) -> J {
    let mut total_plays = 0.0;
    let mut total_duration = 0.0;
    let mut artists: Vec<(String, f64)> = Vec::new();
    for t in tracks {
        let plays = t.get("playCount").and_then(J::as_f64).unwrap_or(0.0);
        total_plays += plays;
        let duration = t.get("duration").and_then(J::as_f64).filter(|d| *d != 0.0).unwrap_or(180.0);
        total_duration += plays * duration;
        let artist = crate::util::opt_text(t, "artist").unwrap_or_else(|| "Bilinmeyen Sanatçı".into()).trim().to_string();
        match artists.iter_mut().find(|(a, _)| *a == artist) {
            Some(e) => e.1 += plays,
            None => artists.push((artist, plays)),
        }
    }
    let mut by_plays: Vec<&J> = tracks.iter().collect();
    by_plays.sort_by(|a, b| {
        let f = |t: &J| t.get("playCount").and_then(J::as_f64).unwrap_or(0.0);
        f(b).partial_cmp(&f(a)).unwrap_or(std::cmp::Ordering::Equal)
    });
    artists.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    json!({
        "totalTracks": tracks.len(),
        "totalPlayCount": num(total_plays),
        "totalHours": (total_duration / 3600.0).floor() as i64,
        "totalMinutes": ((total_duration % 3600.0) / 60.0).floor() as i64,
        "totalDurationSec": num(total_duration),
        "topTracks": by_plays.iter().take(5).map(|t| json!({
            "id": t.get("id"),
            "title": crate::util::opt_text(t, "title").unwrap_or_else(|| "Adsız Parça".into()),
            "artist": crate::util::opt_text(t, "artist").unwrap_or_else(|| "Bilinmeyen Sanatçı".into()),
            "cover": t.get("cover").filter(|c| crate::util::truthy(c)).cloned().unwrap_or(J::Null),
            "playCount": num(t.get("playCount").and_then(J::as_f64).unwrap_or(0.0)),
        })).collect::<Vec<_>>(),
        "topArtists": artists.iter().take(5).map(|(a, c)| json!({"artist": a, "count": num(*c)})).collect::<Vec<_>>(),
        "timeOfDayDistribution": {"morning": 20, "afternoon": 35, "evening": 30, "night": 15},
        "favoriteFx": favorite_fx.filter(|f| !f.is_empty()).unwrap_or("normal"),
        "generatedAt": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    })
}

// ---- Yıl özeti ve dışa aktarma ------------------------------------------------------------------

fn parse_day(key: &str) -> Option<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(key, "%Y-%m-%d").ok()
}

/// Bir yılın günlük süreleri: (gün, saniye), tarihe göre sıralı; boş günler yoktur.
fn days_of(data: &J, year: Option<i32>) -> Vec<(chrono::NaiveDate, f64)> {
    let mut days: Vec<(chrono::NaiveDate, f64)> = data
        .get("perDay")
        .and_then(J::as_object)
        .map(|m| m.iter().filter_map(|(k, v)| Some((parse_day(k)?, v.as_f64().unwrap_or(0.0)))).filter(|(_, s)| *s > 0.0).collect())
        .unwrap_or_default();
    if let Some(y) = year {
        use chrono::Datelike;
        days.retain(|(d, _)| d.year() == y);
    }
    days.sort_by_key(|(d, _)| *d);
    days
}

/// Şarkı süreleri: yıl verilirse `yearTrackSeconds` içinden o yıl, verilmezse tüm zamanlar.
fn tracks_of(data: &J, year: Option<i32>) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = match year {
        Some(y) => {
            let prefix = format!("{y}|");
            data.get("yearTrackSeconds")
                .and_then(J::as_object)
                .map(|m| m.iter().filter_map(|(k, v)| Some((k.strip_prefix(&prefix)?.to_string(), v.as_f64().unwrap_or(0.0)))).filter(|(_, s)| *s > 0.0).collect())
                .unwrap_or_default()
        }
        None => sorted(data.get("trackSeconds").unwrap_or(&J::Null)),
    };
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&b.0)));
    out
}

fn available_years(data: &J) -> Vec<i32> {
    use chrono::Datelike;
    let mut years: Vec<i32> = days_of(data, None).iter().map(|(d, _)| d.year()).collect();
    if let Some(m) = data.get("yearTrackSeconds").and_then(J::as_object) {
        years.extend(m.keys().filter_map(|k| k.split('|').next()?.parse::<i32>().ok()));
    }
    years.sort_unstable();
    years.dedup();
    years
}

/// Bir yılın dinleme özeti: toplam süre, etkin gün, en yoğun gün, en uzun art arda gün, aylık dağılım ve
/// (kayıt varsa) en çok dinlenen şarkı ve sanatçılar.
pub fn year_summary_from(data: &J, year: i32, find_track: &dyn Fn(&str) -> Option<J>) -> J {
    use chrono::Datelike;
    let days = days_of(data, Some(year));
    let total: f64 = days.iter().map(|(_, s)| s).sum();
    let busiest = days.iter().max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| b.0.cmp(&a.0)));
    let mut longest = 0i64;
    let mut run = 0i64;
    let mut previous: Option<chrono::NaiveDate> = None;
    for (day, _) in &days {
        run = if previous.map(|p| (*day - p).num_days() == 1).unwrap_or(false) { run + 1 } else { 1 };
        longest = longest.max(run);
        previous = Some(*day);
    }
    let mut months = [0.0f64; 12];
    for (day, secs) in &days {
        months[(day.month0()) as usize] += secs;
    }
    let tracks = tracks_of(data, Some(year));
    let resolved: Vec<(String, f64, J)> = tracks.iter().filter_map(|(id, s)| find_track(id).map(|info| (id.clone(), *s, info))).collect();
    let mut artists: Vec<(String, f64)> = Vec::new();
    for (_, secs, info) in &resolved {
        let artist = text(info, "artist").trim().to_string();
        if artist.is_empty() {
            continue;
        }
        match artists.iter_mut().find(|(a, _)| *a == artist) {
            Some(entry) => entry.1 += secs,
            None => artists.push((artist, *secs)),
        }
    }
    artists.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.0.cmp(&b.0)));
    json!({
        "year": year,
        "availableYears": available_years(data),
        "totalSeconds": num(total),
        "totalHours": num((total / 360.0).round() / 10.0),
        "activeDays": days.len(),
        "averageSecondsPerActiveDay": if days.is_empty() { 0 } else { js_round(total / days.len() as f64) as i64 },
        "busiestDay": busiest.map(|(d, s)| json!({"date": d.format("%Y-%m-%d").to_string(), "seconds": num(*s)})).unwrap_or(J::Null),
        "longestStreakDays": longest,
        "months": months.iter().enumerate().map(|(i, s)| json!({"month": i + 1, "seconds": num(*s)})).collect::<Vec<_>>(),
        "trackDataAvailable": !tracks.is_empty(),
        "topTracks": resolved.iter().take(10).map(|(id, s, info)| json!({"trackId": id, "seconds": num(*s), "title": info.get("title"), "artist": info.get("artist")})).collect::<Vec<_>>(),
        "topArtists": artists.iter().take(10).map(|(a, s)| json!({"artist": a, "seconds": num(*s)})).collect::<Vec<_>>(),
    })
}

/// CSV alanı: virgül, tırnak ve satır sonu varsa tırnaklanır; Excel'in formül sayacağı `=`, `+`, `-`, `@`
/// ile başlayan metinlerin önüne `'` konur.
fn csv_field(value: &str) -> String {
    let guarded = if value.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{value}") } else { value.to_string() };
    if guarded.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", guarded.replace('"', "\"\""))
    } else {
        guarded
    }
}

fn minutes(seconds: f64) -> String {
    format!("{:.2}", seconds / 60.0)
}

/// `kind`: `days` (gün gün süre) veya `tracks` (şarkı başına süre). Çıktı UTF-8'dir ve Excel'in doğru
/// okuması için BOM ile başlar.
pub fn export_csv_from(data: &J, kind: &str, year: Option<i32>, find_track: &dyn Fn(&str) -> Option<J>) -> anyhow::Result<String> {
    let mut out = String::from("\u{FEFF}");
    match kind {
        "days" => {
            out.push_str("date,seconds,minutes\r\n");
            for (day, secs) in days_of(data, year) {
                out.push_str(&format!("{},{},{}\r\n", day.format("%Y-%m-%d"), js_round(secs) as i64, minutes(secs)));
            }
        }
        "tracks" => {
            out.push_str("trackId,title,artist,seconds,minutes\r\n");
            for (id, secs) in tracks_of(data, year) {
                let info = find_track(&id).unwrap_or(J::Null);
                out.push_str(&format!("{},{},{},{},{}\r\n", csv_field(&id), csv_field(text(&info, "title")), csv_field(text(&info, "artist")), js_round(secs) as i64, minutes(secs)));
            }
        }
        _ => anyhow::bail!("Dışa aktarma türü `days` veya `tracks` olmalı."),
    }
    Ok(out)
}

pub fn export_json_from(data: &J, year: Option<i32>, find_track: &dyn Fn(&str) -> Option<J>) -> J {
    let days: Vec<J> = days_of(data, year).iter().map(|(d, s)| json!({"date": d.format("%Y-%m-%d").to_string(), "seconds": num(*s)})).collect();
    let tracks: Vec<J> = tracks_of(data, year)
        .iter()
        .map(|(id, s)| {
            let info = find_track(id).unwrap_or(J::Null);
            json!({"trackId": id, "title": info.get("title"), "artist": info.get("artist"), "seconds": num(*s)})
        })
        .collect();
    let mut out = json!({
        "app": "neptune-music",
        "exportedAt": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true),
        "year": year,
        "totalSeconds": num(days.iter().filter_map(|d| d["seconds"].as_f64()).sum()),
        "days": days,
        "tracks": tracks,
    });
    if year.is_none() {
        out["songStartCount"] = num(data.get("songStartCount").and_then(J::as_f64).unwrap_or(0.0));
    }
    if let Some(y) = year {
        out["summary"] = year_summary_from(data, y, find_track);
    }
    out
}

/// `yearTrackSeconds` eklenmeden önce biriken şarkı süreleri (`trackSeconds` - yıllık kayıtların toplamı).
/// Günlük kayıtların hepsi tek bir yıldaysa bu süreler kesin olarak o yıla aittir; günler birden çok yıla
/// yayılıyorsa hangi yıla düştükleri bilinemez ve None döner.
fn legacy_year_tracks(data: &J) -> Option<(i32, Vec<(String, f64)>)> {
    use chrono::Datelike;
    let mut years: Vec<i32> = days_of(data, None).iter().map(|(d, _)| d.year()).collect();
    years.dedup();
    let [year] = years[..] else { return None };
    let yearly = data.get("yearTrackSeconds").and_then(J::as_object);
    let mut out: Vec<(String, f64)> = Vec::new();
    for (id, secs) in sorted(data.get("trackSeconds").unwrap_or(&J::Null)) {
        let suffix = format!("|{id}");
        let covered: f64 = yearly.map(|m| m.iter().filter(|(k, _)| k.ends_with(&suffix)).filter_map(|(_, v)| v.as_f64()).sum()).unwrap_or(0.0);
        let legacy = secs - covered;
        if legacy >= 1.0 {
            out.push((id, legacy));
        }
    }
    out.sort_by(|a, b| a.0.cmp(&b.0));
    if out.is_empty() { None } else { Some((year, out)) }
}

const YEAR_BACKFILL_MARKER: &str = "yearTrackBackfilled";

/// Eski sürümlerden gelen şarkı sürelerini bir kez yıl özetine taşır; aksi halde yıl özetinin "en çok
/// dinlenenler" listesi yalnızca son günleri gösterir. Taşınan şarkı sayısını döndürür.
pub fn backfill_year_tracks_once() -> usize {
    flush();
    let mut store = STORE.lock();
    if store.get(YEAR_BACKFILL_MARKER).and_then(J::as_bool).unwrap_or(false) {
        return 0;
    }
    let mut moved = 0;
    if let Some((year, legacy)) = legacy_year_tracks(&store.all()) {
        let mut yearly = store.get_or_null("yearTrackSeconds");
        if !yearly.is_object() {
            yearly = json!({});
        }
        for (id, secs) in &legacy {
            let key = format!("{year}|{id}");
            let old = yearly.get(&key).and_then(J::as_f64).unwrap_or(0.0);
            yearly[key.as_str()] = num(old + secs);
        }
        store.put("yearTrackSeconds", yearly);
        moved = legacy.len();
    }
    store.put(YEAR_BACKFILL_MARKER, J::Bool(true));
    store.commit();
    moved
}

pub fn year_summary(year: i32, find_track: &dyn Fn(&str) -> Option<J>) -> J {
    flush();
    let data = STORE.lock().all();
    year_summary_from(&data, year, find_track)
}

pub fn export_csv(kind: &str, year: Option<i32>, find_track: &dyn Fn(&str) -> Option<J>) -> anyhow::Result<String> {
    flush();
    let data = STORE.lock().all();
    export_csv_from(&data, kind, year, find_track)
}

pub fn export_json(year: Option<i32>, find_track: &dyn Fn(&str) -> Option<J>) -> J {
    flush();
    let data = STORE.lock().all();
    export_json_from(&data, year, find_track)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> J {
        json!({
            "totalSeconds": 5400, "songStartCount": 9,
            "perDay": {"2025-12-31": 600, "2026-01-01": 1200, "2026-01-02": 600, "2026-01-03": 300, "2026-01-10": 900, "2026-03-05": 1800},
            "trackSeconds": {"a": 3000, "b": 2400},
            "yearTrackSeconds": {"2026|a": 2400, "2026|b": 900, "2025|a": 600, "2026|gone": 100}
        })
    }

    fn find(id: &str) -> Option<J> {
        match id {
            "a" => Some(json!({"title": "=Şarkı, \"A\"", "artist": "Sanatçı X"})),
            "b" => Some(json!({"title": "B", "artist": "Sanatçı X"})),
            _ => None,
        }
    }

    #[test]
    fn yil_ozeti_gun_ay_ve_seri_hesaplar() {
        let s = year_summary_from(&sample(), 2026, &find);
        assert_eq!(s["totalSeconds"], 4800);
        assert_eq!(s["activeDays"], 5);
        assert_eq!(s["longestStreakDays"], 3, "1-3 Ocak art arda");
        assert_eq!(s["busiestDay"]["date"], "2026-03-05");
        assert_eq!(s["months"][0]["seconds"], 3000);
        assert_eq!(s["months"][2]["seconds"], 1800);
        assert_eq!(s["months"][11]["seconds"], 0);
        assert_eq!(s["availableYears"], json!([2025, 2026]));
        // Silinmiş şarkı ("gone") listede görünmez; aynı sanatçının süreleri toplanır.
        assert_eq!(s["topTracks"].as_array().unwrap().len(), 2);
        assert_eq!(s["topTracks"][0]["trackId"], "a");
        assert_eq!(s["topArtists"][0]["seconds"], 3300);
    }

    #[test]
    fn sarki_kaydi_olmayan_yil_bos_dokum_verir() {
        let s = year_summary_from(&json!({"perDay": {"2024-05-01": 100}}), 2024, &find);
        assert_eq!(s["trackDataAvailable"], false);
        assert_eq!(s["topTracks"], json!([]));
        assert_eq!(s["activeDays"], 1);
        let empty = year_summary_from(&json!({}), 2030, &find);
        assert_eq!(empty["totalSeconds"], 0);
        assert_eq!(empty["busiestDay"], J::Null);
    }

    #[test]
    fn csv_gun_ve_sarki_dokumu() {
        let days = export_csv_from(&sample(), "days", Some(2026), &find).unwrap();
        assert!(days.starts_with("\u{FEFF}date,seconds,minutes\r\n2026-01-01,1200,20.00\r\n"));
        assert!(!days.contains("2025-12-31"));
        let tracks = export_csv_from(&sample(), "tracks", Some(2026), &find).unwrap();
        // Formül gibi başlayan başlık korunur, virgül ve tırnak kaçırılır.
        assert!(tracks.contains("a,\"'=Şarkı, \"\"A\"\"\",Sanatçı X,2400,40.00\r\n"), "{tracks}");
        // Silinmiş şarkı boş başlıkla yine de görünür.
        assert!(tracks.contains("gone,,,100,1.67"));
        let all = export_csv_from(&sample(), "tracks", None, &find).unwrap();
        assert!(all.contains("a,") && all.contains(",3000,50.00"));
        assert!(export_csv_from(&sample(), "x", None, &find).is_err());
    }

    #[test]
    fn json_disa_aktarma_yil_ozetini_icerir() {
        let out = export_json_from(&sample(), Some(2026), &find);
        assert_eq!(out["year"], 2026);
        assert_eq!(out["days"].as_array().unwrap().len(), 5);
        assert_eq!(out["summary"]["activeDays"], 5);
        assert_eq!(out["totalSeconds"], 4800);
        let all = export_json_from(&sample(), None, &find);
        assert_eq!(all["songStartCount"], 9);
        assert!(all.get("summary").is_none());
    }

    #[test]
    fn eski_sarki_sureleri_tek_yila_tasinir() {
        let data = json!({"perDay": {"2026-10-01": 500, "2026-11-01": 400},
            "trackSeconds": {"a": 600, "b": 300, "c": 0.4}, "yearTrackSeconds": {"2026|a": 100}});
        let (year, legacy) = legacy_year_tracks(&data).unwrap();
        assert_eq!(year, 2026);
        assert_eq!(legacy, vec![("a".to_string(), 500.0), ("b".to_string(), 300.0)]);
        // Günler iki yıla yayılıyorsa hangi yıla ait olduğu bilinemez.
        let spread = json!({"perDay": {"2025-12-31": 5, "2026-01-01": 5}, "trackSeconds": {"a": 10}});
        assert!(legacy_year_tracks(&spread).is_none());
        // Her şey zaten yıllık kayıttaysa taşınacak bir şey yoktur.
        let done = json!({"perDay": {"2026-01-01": 5}, "trackSeconds": {"a": 10}, "yearTrackSeconds": {"2026|a": 10}});
        assert!(legacy_year_tracks(&done).is_none());
    }

    #[test]
    fn sarki_kaydi_yila_gore_ayrilir() {
        let mut p = Pending::default();
        add_chunk(&mut p, &json!({"trackId": "t1", "format": "opus"}), 5.0);
        let key = &p.maps["yearTrackSeconds"][0].0;
        assert_eq!(key, &format!("{}|t1", &today_key()[..4]));
    }

    #[test]
    fn parca_kaydi_tum_kirilimlara_islenir() {
        let mut p = Pending::default();
        add_chunk(&mut p, &json!({"trackId": "t", "format": "opus", "using8D": true, "eightDStyle": "pure", "fxMode": "Nightcore", "playbackRate": 1.26, "eqProfile": "Rock"}), 10.0);
        assert_eq!(p.counters["totalSeconds"], 10.0);
        assert_eq!(p.maps["fxSeconds"][0].0, "nightcore");
        assert_eq!(p.maps["speedSeconds"][0].0, "1.25×");
        assert_eq!(p.maps["eqSeconds"][0].0, "rock");
        assert_eq!(p.maps["eightDStyleSeconds"][0].0, "pure");
        assert!((p.counters["speedWeightedSeconds"] - 12.6).abs() < 1e-9);
    }

    #[test]
    fn ozet_hesaplari() {
        let data = json!({"totalSeconds": 100, "songStartCount": 4, "perDay": {}, "perFormat": {"opus": 60, "mp3": 40}, "eightDStyleSeconds": {"pure": 25}, "trackSeconds": {"a": 70, "b": 30},
            "fxSeconds": {"normal": 80, "slowed": 20}, "speedSeconds": {"1.00×": 100}, "eqSeconds": {"flat": 100}, "speedWeightedSeconds": 125, "speedTotalSeconds": 100});
        let find = |id: &str| Some(json!({"title": id, "artist": if id == "a" { "X" } else { "Y" }, "cover": null}));
        let out = compute(&data, &find);
        assert_eq!(out["topFormat"], "opus");
        assert_eq!(out["averageSecondsPerSong"], 25);
        assert_eq!(out["fxActivePercentage"], 20);
        assert_eq!(out["averageSpeed"], "1.25×");
        assert_eq!(out["topArtist"]["artist"], "X");
        assert_eq!(out["eightDPercentage"], 25);
        assert_eq!(out["topFx"]["name"], "Normal (Orijinal)");
    }

    #[test]
    fn wrapped_ozeti() {
        let tracks = vec![json!({"id": "1", "title": "A", "artist": "X", "playCount": 3, "duration": 100}), json!({"id": "2", "title": "B", "artist": "Y", "playCount": 5})];
        let out = generate_wrapped(&tracks, None);
        assert_eq!(out["totalPlayCount"], 8);
        assert_eq!(out["totalDurationSec"], 1200);
        assert_eq!(out["topTracks"][0]["id"], "2");
        assert_eq!(out["topArtists"][0]["artist"], "Y");
        assert_eq!(out["favoriteFx"], "normal");
    }
}
