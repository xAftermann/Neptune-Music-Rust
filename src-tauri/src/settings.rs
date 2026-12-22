//! Kullanıcı ayarları: doğrulama kuralları ve eski sürüm geçişleri settings.js ile aynıdır.
use crate::store::Store;
use crate::util::{flag, js_round, now_ms, num, truthy, J};
use parking_lot::Mutex;
use serde_json::{json, Map};
use std::sync::LazyLock;

pub const SUPPORTED_FORMATS: [&str; 4] = ["flac", "opus", "mp3", "m4a"];
pub const CHROMIUM_RESTRICTED_PORTS: [i64; 66] = [
    1, 7, 9, 11, 13, 15, 17, 19, 20, 21, 22, 23, 25, 37, 42, 43, 53, 77, 79, 87, 95, 101, 102, 103, 104, 109, 110, 111, 113, 115, 117, 119, 123, 135, 139, 143, 179, 389, 465, 512, 513, 514, 515,
    526, 530, 531, 532, 540, 556, 563, 587, 601, 636, 993, 995, 2049, 3659, 4045, 6000, 6665, 6666, 6667, 6668, 6669, 6697, 10080,
];
const EQ_PRESETS: [&str; 15] = ["flat", "bass", "vocal", "treble", "rock", "pop", "classical", "custom", "hyperx", "logitech", "steelseries", "razer", "fps", "basscannon", "spatial"];
const RADIUS: [&str; 3] = ["sharp", "normal", "round"];
const LANGUAGES: [&str; 4] = ["tr", "en", "hu", "ru"];
const BILINGUAL: [&str; 21] = ["auto", "tr", "en", "de", "fr", "es", "it", "pt", "ru", "ja", "ko", "ar", "nl", "pl", "uk", "zh", "hi", "id", "sv", "el", "hu"];
const BUILTIN_BG: [&str; 15] = ["default", "video2", "video3", "video4", "video5", "video6", "video7", "video8", "video9", "video10", "video11", "video12", "video13", "video14", "video15"];
const STYLES_8D: [&str; 5] = ["pure", "echo", "hall", "deep", "fast"];
const QUALITIES: [&str; 6] = ["best", "320k", "256k", "192k", "128k", "lossless"];
const SHORTCUT_ACTIONS: [&str; 13] = ["playPause", "next", "prev", "volumeUp", "volumeDown", "mute", "favorite", "sleepTimer", "shuffle", "repeat", "miniPlayer", "karaoke", "voiceCommand"];
const APPEARANCE_KEYS: [&str; 12] = ["accentColor", "toolkitIconColor", "titleBarColor", "sidebarColor", "sidebarOpacity", "sidebarWidth", "sidebarFontSize", "playerBarColor", "playerBarOpacity", "playerBarVisible", "lyricsPanelOpacity", "themePreset"];
/// Güncelleme bildiriminin tek geçerli adresi. Bu adres ve
/// `UPDATE_HOST` birlikte değiştirilir; bildirim ayrıca imza ile doğrulanır.
pub const DEFAULT_UPDATE_URL: &str = "https://updates.neptuneclient.pro/latest.json";
/// İndirme bağlantısı yalnızca bu sunucuda olabilir.
pub const UPDATE_HOST: &str = "updates.neptuneclient.pro";
/// Güncelleme imzalarını doğrulayan Ed25519 açık anahtarı (base64). Özel anahtar yalnızca yayıncıdadır.
pub const UPDATE_PUBLIC_KEY: &str = "7F0eKxJ5nqkMMljxQTz+C/Qg3KLHBHUDpVMIE4TsOl4=";

pub fn resolve_system_default_language(raw: Option<&str>) -> &'static str {
    let locale = raw.map(str::to_string).or_else(sys_locale::get_locale).unwrap_or_default().trim().to_lowercase();
    if locale.is_empty() {
        return "en";
    }
    match locale.split(['-', '_', '.', '@']).next().unwrap_or("") {
        "tr" | "az" => "tr",
        "hu" => "hu",
        "ru" => "ru",
        _ => "en",
    }
}

pub fn defaults() -> J {
    json!({
        "format": "opus", "downloadQuality": "best", "crossfade": false, "crossfadeSeconds": 4, "gaplessPlayback": true, "smartShuffle": true, "autoSaveLrc": false,
        "eqPreset": "flat", "customEqGains": [0,0,0,0,0,0,0,0,0,0], "discordRpc": true, "accentColor": "#42b8ff", "toolkitIconColor": "#ffffff", "cardSize": 170, "backgroundVideo": true,
        "trackVideoDownload": false, "trackVideoAutoDownload": false, "trackVideoAutoSwitch": true, "trackVideoQuality": "1080", "trackVideoDim": 55, "trackVideoBlur": 0, "trackVideoLowPower": true,
        "lyricsVideoBackground": true, "backgroundPath": null, "backgroundType": null, "backgroundDim": 68, "cornerRadius": "normal", "language": resolve_system_default_language(None), "languageChosenByUser": false,
        "systemLanguageDefaultV1Applied": false, "builtinBackground": "video2", "uiSounds": false, "lyricsView": true, "mediaKeys": false, "loudnessNormalization": false, "eightDStyle": "pure", "eightDActive": false,
        "chameleonThemeEnabled": true, "visualizerEnabled": true, "visualizerStyle": "bars", "aiStemSplitterEnabled": false, "libraryDoctorEnabled": false, "libraryDoctorLastScan": null, "audioFxMode": "normal",
        "audioFxCustom": {"reverb":0.42,"bassBoost":6,"speed":1.0,"pitch":1.0,"pitchSemitones":0,"karaokeCut":0.92,"stereoPan":0,"stereoWidth":0},
        "volume": 80, "isMuted": false, "shuffle": false, "repeatMode": "off", "lastActiveView": "home", "closeToTray": true, "preventMultipleInstances": true, "startOnBoot": true, "resumePlayback": true,
        "playbackRate": 1, "playbackRateMode": "perTrack", "smartPlaybackRate": false, "smartPlaybackRateAlways": false, "trackPlaybackRates": {},
        "titleBarColor": "#0e0b0b", "sidebarColor": "#7b6f6f", "sidebarOpacity": 20, "sidebarWidth": 190, "sidebarFontSize": 15, "playerBarColor": "#275586", "playerBarOpacity": 100, "playerBarVisible": true,
        "lyricsPanelOpacity": 70, "themePreset": "neptune", "aiLowPower": false, "aiConcurrency": 1, "aiModel": "base", "aiModelChosen": false, "setupWizardCompleted": false, "aiDevice": "gpu", "aiGpuDeviceId": 0,
        "aiGpuName": "", "aiGpuChosen": false, "discordShowLyrics": true, "discordShowAiLyrics": true, "discordShowApp": true, "discordShowElapsed": true, "discordShowCover": true, "discordShowServerButton": true,
        "discordShowPlaylist": false, "liveLyricsTranscription": false, "bilingualLyrics": true, "bilingualSourceLang": "auto", "bilingualTargetLang": "auto", "lyricsTranslationProvider": "local", "voiceCommands": false,
        "downloadsPanel": false, "betaCenter": false, "swissKnife": false, "gameModeEnabled": false, "backgroundGpuSaver": true, "autoUpdateCheck": true, "autoUpdateDownload": false, "ytDlpAutoUpdate": true, "updateChannelUrl": DEFAULT_UPDATE_URL,
        "silenceSkipEnabled": true, "smartTitleClean": true, "askLoginOnStartup": true, "legalDisclaimerAccepted": false, "discordAuth": null, "discordBotToken": "", "discordShowProfileCard": true, "discordShowBanner": true,
        "discordShowBio": true, "discordShowBadges": true, "discordCustomBio": "", "discordWebRpc": true, "discordAllowWebOrigins": true, "localApi": true, "localApiPort": 1437, "localApiToken": "", "localApiRequireToken": false,
        "apiDefaultsV2Applied": false, "apiDefaultsV3Applied": false, "apiDefaultsV4Applied": false, "exportedThemeV1Applied": false, "lyricsOverlayEnabled": false, "lyricsOverlayTranslate": true,
        "lyricsOverlayTranslationProvider": "local", "lyricsOverlayOpacity": 35, "backgroundVideoOptimized": false, "neptuneBlueThemeApplied": false, "beatStageEnabled": true, "beatStageStyle": "auto", "beatStageAi": false,
        "beatStageSensitivity": 1, "beatStageShowBpm": true, "windowBounds": {"width":1200,"height":800,"x":null,"y":null,"isMaximized":false},
        "shortcuts": {"playPause":"Space","next":"Shift+ArrowRight","prev":"Shift+ArrowLeft","volumeUp":"Shift+ArrowUp","volumeDown":"Shift+ArrowDown","mute":"KeyM","favorite":"KeyF","sleepTimer":"KeyS","shuffle":"KeyR","repeat":"KeyT","miniPlayer":"KeyN","karaoke":"KeyK","voiceCommand":"Alt+KeyD"}
    })
}

pub struct Settings {
    pub store: Store,
    cached: J,
    /// Önbelleğin kurulduğu andaki depo ve kart listesi sayaçları.
    cached_for: Option<(u64, u64)>,
}

static SETTINGS: LazyLock<Mutex<Settings>> = LazyLock::new(|| Mutex::new(Settings::new(Store::open_safe("settings", defaults()))));

fn hex_token() -> String {
    use rand::RngCore;
    let mut bytes = [0u8; 24];
    rand::rng().fill_bytes(&mut bytes);
    hex::encode(bytes)
}

fn is_hex_color(value: &J) -> bool {
    value.as_str().map(|s| s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())).unwrap_or(false)
}

fn finite(value: &J) -> Option<f64> {
    value.as_f64().filter(|f| f.is_finite())
}

fn in_list(value: &J, list: &[&str]) -> bool {
    value.as_str().map(|s| list.contains(&s)).unwrap_or(false)
}

pub fn normalize_playback_rate(value: f64) -> f64 {
    let rate = js_round(value * 20.0) / 20.0;
    if rate.is_finite() && (0.5..=2.0).contains(&rate) {
        rate
    } else {
        1.0
    }
}

impl Settings {
    fn new(store: Store) -> Self {
        Self { store, cached: J::Null, cached_for: None }
    }

    /// Güncel ayarlar. Yaklaşık 120 alanlık liste yalnızca depo ya da kart listesi değişince yeniden
    /// kurulur; tek bir ayarı okumak (saniyede defalarca olur) artık listeyi baştan üretmez.
    fn current(&mut self) -> &J {
        let key = |s: &Self| Some((s.store.revision(), crate::gpu::generation()));
        if self.cached_for.is_none() || self.cached_for != key(self) {
            self.migrate();
            self.cached = self.snapshot();
            // Anahtar sonra alınır: taşıma ve ilk kart algılaması sayaçları ilerletir.
            self.cached_for = key(self);
        }
        &self.cached
    }

    fn g(&self, key: &str) -> J {
        self.store.get_or_null(key)
    }

    fn set_flag_if_missing(&mut self, key: &str) -> bool {
        !self.store.get(key).map(truthy).unwrap_or(false) && {
            self.store.put(key, json!(true));
            true
        }
    }

    fn migrate(&mut self) {
        let mut dirty = false;
        if self.set_flag_if_missing("liveLyricsDefaultOffV1Applied") {
            self.store.put("liveLyricsTranscription", json!(false));
            dirty = true;
        }
        if self.set_flag_if_missing("baseWhisperDefaultV2Applied") {
            if !truthy(&self.g("aiModelChosen")) {
                self.store.put("aiModel", json!("base"));
            }
            dirty = true;
        }
        if self.set_flag_if_missing("neptuneBlueThemeApplied") {
            for key in ["accentColor", "toolkitIconColor"] {
                if self.g(key).as_str().map(str::to_lowercase).as_deref() == Some("#1db954") {
                    self.store.put(key, json!("#42b8ff"));
                }
            }
            dirty = true;
        }
        if self.set_flag_if_missing("apiDefaultsV2Applied") {
            self.store.put("localApi", json!(true));
            self.store.put("localApiPort", json!(753));
            self.store.put("localApiRequireToken", json!(false));
            dirty = true;
        }
        if self.set_flag_if_missing("apiDefaultsV3Applied") {
            if matches!(self.g("localApiPort").as_i64(), Some(753 | 8787)) {
                self.store.put("localApiPort", json!(143));
            }
            dirty = true;
        }
        if self.set_flag_if_missing("apiDefaultsV4Applied") {
            let port = self.g("localApiPort").as_i64().unwrap_or(0);
            if [143, 753, 8787].contains(&port) || CHROMIUM_RESTRICTED_PORTS.contains(&port) {
                self.store.put("localApiPort", json!(1437));
            }
            dirty = true;
        }
        if self.set_flag_if_missing("exportedThemeV1Applied") {
            let previous = json!({"accentColor":"#42b8ff","toolkitIconColor":"#42b8ff","titleBarColor":"#000000","sidebarColor":"#121212","sidebarOpacity":100,"sidebarWidth":260,"sidebarFontSize":14,"playerBarColor":"#121212","playerBarOpacity":100,"playerBarVisible":true,"lyricsPanelOpacity":100,"themePreset":"neptune"});
            let uses_previous = previous.as_object().unwrap().iter().all(|(k, v)| &self.g(k) == v);
            if uses_previous {
                for key in APPEARANCE_KEYS {
                    let v = self.store.default_of(key);
                    self.store.put(key, v);
                }
            }
            dirty = true;
        }
        if self.set_flag_if_missing("systemLanguageDefaultV1Applied") {
            if !truthy(&self.g("languageChosenByUser")) {
                self.store.put("language", json!(resolve_system_default_language(None)));
            }
            dirty = true;
        }
        // Eski sürüm kart numarasını WMI sırasıyla kaydediyordu; DirectML ise DXGI sırasını kullanır.
        // Kayıtlı kart adına göre doğru numara bulunur ve seçim ilk açılışta bir kez daha sorulur.
        if self.set_flag_if_missing("gpuIndexDxgiV1Applied") {
            if truthy(&self.g("aiGpuChosen")) && self.g("aiDevice") != json!("cpu") {
                let best = crate::gpu::default_gpu();
                let name = self.g("aiGpuName").as_str().unwrap_or("").to_string();
                let resolved = crate::gpu::resolve_device_id(&name, -1);
                if resolved >= 0 {
                    self.store.put("aiGpuDeviceId", json!(resolved));
                } else {
                    self.store.put("aiGpuDeviceId", json!(best.0));
                    self.store.put("aiGpuName", json!(best.1));
                }
                self.store.put("aiGpuChosen", json!(false));
            }
            dirty = true;
        }
        if !in_list(&self.g("format"), &SUPPORTED_FORMATS) {
            self.store.put("format", json!("opus"));
            dirty = true;
        }
        let token = self.g("localApiToken");
        if token.as_str().map(|t| t.len() < 16).unwrap_or(true) {
            self.store.put("localApiToken", json!(hex_token()));
            dirty = true;
        }
        if dirty {
            self.store.commit();
        }
    }

    fn snapshot(&self) -> J {
        let mut out = Map::new();
        for key in [
            "format", "downloadQuality", "crossfade", "crossfadeSeconds", "gaplessPlayback", "smartShuffle", "autoSaveLrc", "eqPreset", "customEqGains", "discordRpc", "accentColor", "toolkitIconColor", "cardSize", "backgroundVideo",
            "trackVideoQuality", "trackVideoDim", "trackVideoBlur", "trackVideoLowPower", "backgroundPath", "backgroundType", "backgroundDim", "cornerRadius", "language", "uiSounds", "lyricsView", "mediaKeys", "loudnessNormalization",
            "eightDStyle", "closeToTray", "preventMultipleInstances", "startOnBoot", "resumePlayback", "playbackRate", "playbackRateMode", "smartPlaybackRate", "smartPlaybackRateAlways", "titleBarColor", "sidebarColor", "sidebarOpacity",
            "sidebarWidth", "sidebarFontSize", "playerBarColor", "playerBarOpacity", "playerBarVisible", "lyricsPanelOpacity", "themePreset", "aiLowPower", "aiConcurrency", "aiModel", "aiModelChosen", "lyricsVideoBackground",
            "discordShowLyrics", "discordShowAiLyrics", "discordShowApp", "discordShowElapsed", "discordShowCover", "discordShowServerButton", "discordShowPlaylist", "liveLyricsTranscription", "bilingualLyrics", "bilingualSourceLang",
            "bilingualTargetLang", "lyricsTranslationProvider", "voiceCommands", "downloadsPanel", "betaCenter", "swissKnife", "localApi", "localApiPort", "localApiToken", "localApiRequireToken", "lyricsOverlayEnabled", "lyricsOverlayTranslate",
            "lyricsOverlayTranslationProvider", "lyricsOverlayOpacity", "backgroundVideoOptimized", "discordAuth", "discordBotToken", "discordCustomBio", "audioFxMode", "visualizerStyle", "libraryDoctorLastScan", "repeatMode", "lastActiveView",
        ] {
            out.insert(key.to_string(), self.g(key));
        }
        let bool_with = |store: &Self, key: &str, default: bool| -> J {
            let value = store.g(key);
            json!(if value.is_null() { default } else { truthy(&value) })
        };
        for (key, default) in [
            ("beatStageEnabled", true), ("beatStageAi", false), ("beatStageShowBpm", true), ("gameModeEnabled", false), ("backgroundGpuSaver", true), ("autoUpdateCheck", true), ("autoUpdateDownload", false), ("ytDlpAutoUpdate", true), ("silenceSkipEnabled", true),
            ("smartTitleClean", true), ("askLoginOnStartup", true), ("legalDisclaimerAccepted", false), ("discordShowProfileCard", true), ("discordShowBanner", true), ("discordShowBio", true), ("discordShowBadges", true), ("discordWebRpc", true),
            ("discordAllowWebOrigins", true), ("chameleonThemeEnabled", true), ("visualizerEnabled", true), ("aiStemSplitterEnabled", false), ("libraryDoctorEnabled", false), ("isMuted", false), ("shuffle", false), ("eightDActive", false),
            ("setupWizardCompleted", false), ("aiGpuChosen", false),
        ] {
            out.insert(key.to_string(), bool_with(self, key, default));
        }
        let download = self.g("trackVideoDownload");
        let auto = self.g("trackVideoAutoDownload");
        out.insert("trackVideoDownload".into(), json!(download == json!(true) && auto != json!(false)));
        out.insert("trackVideoAutoDownload".into(), json!(auto == json!(true) && download != json!(false)));
        out.insert("trackVideoAutoSwitch".into(), json!(self.g("trackVideoAutoSwitch") != json!(false)));
        let builtin = self.g("builtinBackground");
        out.insert("builtinBackground".into(), if truthy(&builtin) { builtin } else { json!("video2") });
        let device = self.g("aiDevice");
        out.insert("aiDevice".into(), if in_list(&device, &["cpu", "gpu"]) { device } else { json!("gpu") });
        let gpu = crate::gpu::default_gpu();
        let device_id = self.g("aiGpuDeviceId");
        out.insert("aiGpuDeviceId".into(), if device_id.is_number() { device_id } else { gpu.0.into() });
        let gpu_name = self.g("aiGpuName");
        out.insert("aiGpuName".into(), if truthy(&gpu_name) { gpu_name } else { json!(gpu.1) });
        let style = self.g("beatStageStyle");
        out.insert("beatStageStyle".into(), if in_list(&style, &["auto", "rock", "electronic", "hiphop", "acoustic"]) { style } else { json!("auto") });
        out.insert("beatStageSensitivity".into(), self.g("beatStageSensitivity").as_f64().map(num).unwrap_or(json!(1)));
        let url = self.g("updateChannelUrl");
        out.insert("updateChannelUrl".into(), if truthy(&url) { url } else { json!(DEFAULT_UPDATE_URL) });
        let mut fx = json!({"reverb":0.42,"bassBoost":6,"speed":1.0,"pitch":1.0,"pitchSemitones":0,"karaokeCut":0.92,"stereoPan":0,"stereoWidth":0});
        crate::util::assign(&mut fx, &self.g("audioFxCustom"));
        out.insert("audioFxCustom".into(), fx);
        out.insert("volume".into(), self.g("volume").as_f64().map(num).unwrap_or(json!(80)));
        let bounds = self.g("windowBounds");
        out.insert("windowBounds".into(), if truthy(&bounds) { bounds } else { self.store.default_of("windowBounds") });
        let mut shortcuts = self.store.default_of("shortcuts");
        crate::util::assign(&mut shortcuts, &self.g("shortcuts"));
        out.insert("shortcuts".into(), shortcuts);
        J::Object(out)
    }

    fn apply(&mut self, patch: &J) {
        let p = |k: &str| patch.get(k).cloned().unwrap_or(J::Null);
        let s = &mut self.store;
        // Doğrulanmadan yalnızca tür denetimiyle kabul edilen açık/kapalı ayarlar.
        for key in [
            "lyricsOverlayEnabled", "backgroundVideoOptimized", "lyricsOverlayTranslate", "playerBarVisible", "aiLowPower", "gameModeEnabled", "backgroundGpuSaver", "autoUpdateCheck", "autoUpdateDownload", "ytDlpAutoUpdate", "silenceSkipEnabled", "smartTitleClean",
            "askLoginOnStartup", "discordShowProfileCard", "discordShowBanner", "discordShowBio", "discordShowBadges", "aiModelChosen", "setupWizardCompleted", "aiGpuChosen", "trackVideoAutoSwitch", "trackVideoLowPower", "gaplessPlayback", "smartShuffle",
            "autoSaveLrc", "crossfade", "discordRpc", "backgroundVideo", "lyricsVideoBackground", "uiSounds", "lyricsView", "mediaKeys", "loudnessNormalization", "chameleonThemeEnabled", "visualizerEnabled", "aiStemSplitterEnabled", "libraryDoctorEnabled",
            "isMuted", "shuffle", "eightDActive", "closeToTray", "preventMultipleInstances", "startOnBoot", "resumePlayback", "smartPlaybackRate", "smartPlaybackRateAlways", "discordShowLyrics", "discordShowAiLyrics", "discordShowApp", "discordShowElapsed",
            "discordShowCover", "discordShowServerButton", "discordShowPlaylist", "discordWebRpc", "discordAllowWebOrigins", "liveLyricsTranscription", "bilingualLyrics", "voiceCommands", "downloadsPanel", "betaCenter", "swissKnife", "beatStageEnabled", "beatStageAi",
            "beatStageShowBpm", "legalDisclaimerAccepted", "localApi", "localApiRequireToken",
        ] {
            let v = p(key);
            if v.is_boolean() {
                s.put(key, v);
            }
        }
        for key in ["sidebarColor", "playerBarColor", "toolkitIconColor", "accentColor", "titleBarColor"] {
            let v = p(key);
            if is_hex_color(&v) {
                s.put(key, v);
            }
        }
        // Sayısal aralıklar: (anahtar, en az, en çok)
        for (key, min, max) in [
            ("sidebarOpacity", 20.0, 100.0), ("lyricsPanelOpacity", 20.0, 100.0), ("playerBarOpacity", 0.0, 100.0), ("lyricsOverlayOpacity", 20.0, 100.0), ("sidebarWidth", 190.0, 420.0), ("sidebarFontSize", 11.0, 20.0), ("trackVideoDim", 0.0, 90.0),
            ("trackVideoBlur", 0.0, 20.0), ("crossfadeSeconds", 0.0, 12.0), ("cardSize", 120.0, 260.0), ("backgroundDim", 0.0, 90.0),
        ] {
            let v = p(key);
            if finite(&v).map(|n| n >= min && n <= max).unwrap_or(false) {
                s.put(key, v);
            }
        }
        // Liste içinden seçilen değerler
        let choices: [(&str, &[&str]); 19] = [
            ("lyricsOverlayTranslationProvider", &["local", "google"]), ("themePreset", &["neptune", "midnight", "ocean", "custom"]), ("aiModel", &["base", "large-v3-turbo", "large-v3"]), ("trackVideoQuality", &["1080", "720", "480", "360"]),
            ("format", &SUPPORTED_FORMATS), ("downloadQuality", &QUALITIES), ("eqPreset", &EQ_PRESETS), ("cornerRadius", &RADIUS), ("builtinBackground", &BUILTIN_BG), ("eightDStyle", &STYLES_8D), ("audioFxMode", &["normal", "nightcore", "slowed", "karaoke", "bassboost"]),
            ("visualizerStyle", &["bars", "circular", "wave"]), ("repeatMode", &["off", "all", "one"]), ("playbackRateMode", &["perTrack", "global"]), ("bilingualSourceLang", &BILINGUAL), ("bilingualTargetLang", &BILINGUAL), ("lyricsTranslationProvider", &["local", "google"]),
            ("beatStageStyle", &["auto", "rock", "electronic", "hiphop", "acoustic"]), ("language", &LANGUAGES),
        ];
        for (key, list) in choices {
            let v = p(key);
            if in_list(&v, list) {
                if key == "language" {
                    s.put("languageChosenByUser", json!(true));
                    s.put("systemLanguageDefaultV1Applied", json!(true));
                }
                s.put(key, v);
            }
        }
        if let Some(url) = p("updateChannelUrl").as_str().filter(|u| u.starts_with("http")) {
            s.put("updateChannelUrl", json!(url.trim()));
        }
        if let Some(bio) = p("discordCustomBio").as_str() {
            let cut: String = String::from_utf16_lossy(&bio.encode_utf16().take(300).collect::<Vec<_>>());
            s.put("discordCustomBio", json!(cut));
        }
        if let Some(token) = p("discordBotToken").as_str() {
            s.put("discordBotToken", json!(token.trim().chars().take(200).collect::<String>()));
        }
        if let Some(auth) = patch.get("discordAuth") {
            if auth.is_null() || auth.is_object() || auth.is_array() {
                s.put("discordAuth", auth.clone());
            }
        }
        if let Some(n) = p("aiConcurrency").as_i64().filter(|n| (1..=2).contains(n)) {
            s.put("aiConcurrency", json!(n));
        }
        if in_list(&p("aiDevice"), &["auto", "cpu", "gpu"]) {
            s.put("aiDevice", json!(if p("aiDevice") == json!("cpu") { "cpu" } else { "gpu" }));
        }
        if p("aiGpuDeviceId").is_number() {
            s.put("aiGpuDeviceId", p("aiGpuDeviceId"));
        }
        if let Some(name) = p("aiGpuName").as_str() {
            s.put("aiGpuName", json!(name.trim()));
        }
        for (a, b) in [("trackVideoDownload", "trackVideoAutoDownload"), ("trackVideoAutoDownload", "trackVideoDownload")] {
            let v = p(a);
            if v.is_boolean() {
                s.put(a, v.clone());
                s.put(b, v);
            }
        }
        if let Some(gains) = p("customEqGains").as_array() {
            if gains.len() == 10 && gains.iter().all(|g| g.as_f64().map(|n| (-12.0..=12.0).contains(&n)).unwrap_or(false)) {
                s.put("customEqGains", json!(gains));
            }
        }
        if let Some(custom) = p("audioFxCustom").as_object() {
            let mut sanitized = J::Object(custom.clone());
            if let Some(v) = number_of(&sanitized, "stereoPan") {
                sanitized["stereoPan"] = json!(v.clamp(-1.0, 1.0));
            }
            if let Some(v) = number_of(&sanitized, "stereoWidth") {
                sanitized["stereoWidth"] = json!(v.clamp(0.0, 100.0));
            }
            let mut existing = s.get_or_null("audioFxCustom");
            if !existing.is_object() {
                existing = json!({});
            }
            crate::util::assign(&mut existing, &sanitized);
            s.put("audioFxCustom", existing);
        }
        if let Some(last) = patch.get("libraryDoctorLastScan") {
            s.put("libraryDoctorLastScan", last.clone());
        }
        if let Some(v) = finite(&p("volume")).filter(|n| (0.0..=100.0).contains(n)) {
            s.put("volume", num(js_round(v)));
        }
        if let Some(view) = p("lastActiveView").as_str() {
            s.put("lastActiveView", json!(view));
        }
        if let Some(rate) = finite(&p("playbackRate")).filter(|n| (0.5..=2.0).contains(n)) {
            s.put("playbackRate", json!(normalize_playback_rate(rate)));
        }
        if let Some(v) = finite(&p("beatStageSensitivity")) {
            s.put("beatStageSensitivity", json!((js_round(v * 20.0) / 20.0).clamp(0.5, 1.5)));
        }
        if let Some(port) = p("localApiPort").as_i64().filter(|n| (1..=65535).contains(n) && !CHROMIUM_RESTRICTED_PORTS.contains(n)) {
            s.put("localApiPort", json!(port));
        }
        if let Some(shortcuts) = p("shortcuts").as_object() {
            let mut current = s.default_of("shortcuts");
            crate::util::assign(&mut current, &s.get_or_null("shortcuts"));
            for (action, value) in shortcuts {
                if SHORTCUT_ACTIONS.contains(&action.as_str()) && (value.is_null() || value.is_string()) {
                    current[action.as_str()] = value.clone();
                }
            }
            s.put("shortcuts", current);
        }
        if let Some(bounds) = p("windowBounds").as_object() {
            let current = s.get("windowBounds").cloned().filter(truthy).unwrap_or_else(|| s.default_of("windowBounds"));
            let width = bounds.get("width").and_then(J::as_f64).filter(|n| *n >= 900.0);
            let height = bounds.get("height").and_then(J::as_f64).filter(|n| *n >= 600.0);
            let coord = |k: &str| bounds.get(k).and_then(J::as_f64).map(|v| json!(js_round(v) as i64)).unwrap_or_else(|| current.get(k).cloned().unwrap_or(J::Null));
            s.put(
                "windowBounds",
                json!({
                    "width": width.map(|v| json!(js_round(v) as i64)).unwrap_or_else(|| current.get("width").cloned().unwrap_or(json!(1200))),
                    "height": height.map(|v| json!(js_round(v) as i64)).unwrap_or_else(|| current.get("height").cloned().unwrap_or(json!(800))),
                    "x": coord("x"), "y": coord("y"),
                    "isMaximized": bounds.get("isMaximized").map(truthy).unwrap_or(false),
                }),
            );
        }
        s.commit();
    }
}

fn number_of(value: &J, key: &str) -> Option<f64> {
    value.get(key).and_then(J::as_f64).filter(|n| n.is_finite())
}

pub fn get_all() -> J {
    let mut guard = SETTINGS.lock();
    guard.current().clone()
}

pub fn get(key: &str) -> J {
    SETTINGS.lock().current().get(key).cloned().unwrap_or(J::Null)
}

pub fn get_flag(key: &str) -> bool {
    flag(SETTINGS.lock().current(), key)
}

/// Şifreli olmayan ham anahtar okuma (ör. yalnızca dosyada duran eski alanlar).
pub fn raw_get(key: &str) -> J {
    SETTINGS.lock().store.get_or_null(key)
}

pub fn update(patch: &J) -> J {
    let mut guard = SETTINGS.lock();
    guard.apply(patch);
    guard.current().clone()
}

pub fn set_background(path: J, kind: J) -> J {
    let mut guard = SETTINGS.lock();
    guard.store.put("backgroundPath", path);
    guard.store.put("backgroundType", kind);
    guard.store.commit();
    guard.current().clone()
}

pub fn reset_background() -> J {
    let mut guard = SETTINGS.lock();
    guard.store.put("backgroundPath", J::Null);
    guard.store.put("backgroundType", J::Null);
    let builtin = guard.store.default_of("builtinBackground");
    guard.store.put("builtinBackground", builtin);
    guard.store.commit();
    guard.current().clone()
}

pub fn reset_appearance() -> J {
    let mut guard = SETTINGS.lock();
    for key in APPEARANCE_KEYS.iter().chain(["cardSize", "backgroundVideo", "backgroundDim", "cornerRadius", "builtinBackground"].iter()) {
        let value = guard.store.default_of(key);
        guard.store.put(key, value);
    }
    guard.store.put("backgroundPath", J::Null);
    guard.store.put("backgroundType", J::Null);
    guard.store.commit();
    guard.current().clone()
}

pub fn regenerate_api_token() -> String {
    let token = hex_token();
    SETTINGS.lock().store.set("localApiToken", json!(token));
    token
}

pub fn get_track_playback_rate(track_id: &str) -> J {
    if track_id.is_empty() {
        return J::Null;
    }
    let guard = SETTINGS.lock();
    guard.store.get("trackPlaybackRates").and_then(|all| all.get(track_id)).and_then(|e| number_of(e, "rate")).map(|r| json!(normalize_playback_rate(r))).unwrap_or(J::Null)
}

pub fn set_track_playback_rate(track_id: &str, value: f64) -> J {
    if track_id.is_empty() {
        return J::Null;
    }
    let rate = normalize_playback_rate(value);
    let mut guard = SETTINGS.lock();
    let mut all = guard.store.get_or_null("trackPlaybackRates");
    if !all.is_object() {
        all = json!({});
    }
    all[track_id] = json!({"rate": rate, "updatedAt": now_ms()});
    guard.store.set("trackPlaybackRates", all);
    json!(rate)
}

fn rate_signal(title: &str) -> f64 {
    use regex::Regex;
    static SLOW: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"slowed|slower|yavaşlatılmış|yavaslatilmis").unwrap());
    static FAST: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"sped\s*up|speed\s*up|nightcore|hızlandırılmış|hizlandirilmis").unwrap());
    static LIVE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"acoustic|akustik|live|canlı|canli|unplugged").unwrap());
    if SLOW.is_match(title) {
        1.1
    } else if FAST.is_match(title) {
        0.9
    } else if LIVE.is_match(title) {
        0.95
    } else {
        1.0
    }
}

pub fn recommend_track_playback_rate(track: &J, library: &[J]) -> f64 {
    let all = SETTINGS.lock().store.get_or_null("trackPlaybackRates");
    let title = format!("{} {}", crate::util::text(track, "title"), crate::util::text(track, "artist")).to_lowercase();
    let signal = rate_signal(&title);
    let artist = crate::util::text(track, "artist").to_lowercase();
    let same: Vec<f64> = library
        .iter()
        .filter(|item| !artist.is_empty() && crate::util::text(item, "artist").to_lowercase() == artist)
        .filter_map(|item| all.get(crate::util::text(item, "id")).and_then(|e| number_of(e, "rate")))
        .collect();
    let recommendation = if same.is_empty() { signal } else { same.iter().sum::<f64>() / same.len() as f64 * 0.7 + signal * 0.3 };
    (js_round(recommendation * 20.0) / 20.0).clamp(0.75, 1.25)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sistem_dili_kurali() {
        assert_eq!(resolve_system_default_language(Some("tr-TR")), "tr");
        assert_eq!(resolve_system_default_language(Some("az_AZ")), "tr");
        assert_eq!(resolve_system_default_language(Some("hu-HU")), "hu");
        assert_eq!(resolve_system_default_language(Some("ru")), "ru");
        assert_eq!(resolve_system_default_language(Some("de-DE")), "en");
        assert_eq!(resolve_system_default_language(Some("en-US")), "en");
    }

    #[test]
    fn hiz_normallestirme() {
        assert_eq!(normalize_playback_rate(1.26), 1.25);
        assert_eq!(normalize_playback_rate(3.0), 1.0);
    }

    #[test]
    fn hiz_sinyali() {
        assert_eq!(rate_signal("song slowed reverb"), 1.1);
        assert_eq!(rate_signal("song nightcore"), 0.9);
        assert_eq!(rate_signal("song live"), 0.95);
        assert_eq!(rate_signal("song"), 1.0);
    }

    fn fresh() -> Settings {
        let dir = std::env::temp_dir().join(format!("neptune-settings-{}", uuid::Uuid::new_v4()));
        Settings::new(Store::open_in(&dir, "settings", defaults(), true))
    }

    #[test]
    fn gecersiz_yamalar_yok_sayilir() {
        let mut s = fresh();
        s.apply(&json!({"accentColor": "kırmızı", "volume": 500, "format": "wav", "localApiPort": 143, "cardSize": 10}));
        assert_eq!(s.g("accentColor"), json!("#42b8ff"));
        assert_eq!(s.g("volume"), json!(80));
        assert_eq!(s.g("format"), json!("opus"));
        assert_eq!(s.g("localApiPort"), json!(1437));
        assert_eq!(s.g("cardSize"), json!(170));
    }

    #[test]
    fn dil_secimi_kullanici_tercihi_olur() {
        let mut s = fresh();
        s.apply(&json!({"language": "hu"}));
        assert_eq!(s.g("language"), json!("hu"));
        assert_eq!(s.g("languageChosenByUser"), json!(true));
    }

    #[test]
    fn eski_api_portu_tasinir() {
        let mut s = fresh();
        s.store.put("localApiPort", json!(143));
        s.store.put("apiDefaultsV2Applied", json!(true));
        s.store.put("apiDefaultsV3Applied", json!(true));
        s.migrate();
        assert_eq!(s.g("localApiPort"), json!(1437));
    }

    #[test]
    fn video_indirme_iki_ayari_birlikte_tasir() {
        let mut s = fresh();
        s.apply(&json!({"trackVideoDownload": true}));
        assert_eq!(s.g("trackVideoAutoDownload"), json!(true));
    }

    #[test]
    fn onbellek_degisiklikten_sonra_yenilenir() {
        let mut s = fresh();
        let first = s.current().clone();
        assert_eq!(first, s.snapshot());
        let key = s.cached_for;
        s.current();
        assert_eq!(s.cached_for, key);
        s.apply(&json!({"backgroundGpuSaver": false}));
        assert_eq!(s.current()["backgroundGpuSaver"], json!(false));
        s.store.put("backgroundPath", json!("C:/a.png"));
        assert_eq!(s.current()["backgroundPath"], json!("C:/a.png"));
        let cached = s.current().clone();
        assert_eq!(cached, s.snapshot());
    }

    #[test]
    fn pencere_siniri_kucuk_degerleri_kabul_etmez() {
        let mut s = fresh();
        s.apply(&json!({"windowBounds": {"width": 100, "height": 700, "x": 5.4, "y": null, "isMaximized": true}}));
        let b = s.g("windowBounds");
        assert_eq!(b["width"], json!(1200));
        assert_eq!(b["height"], json!(700));
        assert_eq!(b["x"], json!(5));
        assert_eq!(b["isMaximized"], json!(true));
    }
}
