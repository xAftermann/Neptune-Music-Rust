# Neptune Music (Rust)

<p align="center">
  <img src="assets/screenshot.png" alt="Neptune Music Interface" width="100%" />
</p>

<p align="center">
  <a href="https://discord.gg/6dAdB9UCun"><img src="https://img.shields.io/badge/Discord-Join%20Community-5865F2?logo=discord&logoColor=white" alt="Discord Community" /></a>
  <img src="https://img.shields.io/badge/Rust-Tauri%202-orange" alt="Rust + Tauri 2" />
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-ISC-brightgreen" alt="License" /></a>
</p>

> Rust + Tauri 2 rewrite of [Neptune Music](https://github.com/xAftermann/Neptune-Music). Version R10 (10.0.0).

Neptune Music is a modern, open-source, local-first desktop music player and audio powerhouse for Windows. Designed as a free, privacy-respecting alternative to Spotify and YouTube Music, it unites local audio management, YouTube streaming and downloads, Spotify playlist metadata import, real-time DSP audio effects, on-device AI lyrics generation, a zero-trust media sandbox, and a local REST/WebSocket API into a single desktop application.

---

## Why Neptune Music? (Spotify and YouTube Music Comparison)

For users looking for an open-source Spotify or YouTube Music alternative on Windows that runs without subscriptions, ads, tracking, or mandatory internet connections, Neptune Music provides a fully featured desktop client:

| Feature | Spotify | YouTube Music | Neptune Music |
|---|---|---|---|
| Open Source & Free | No | No | Yes (100% Free & Open Source) |
| Privacy & Local-First Storage | No (Cloud only) | No (Cloud only) | Yes (All data stored on your PC) |
| Ads & Subscriptions Required | Yes | Yes | No (Zero Ads, No Paywalls) |
| Offline Local Audio (.mp3, .flac, .ogg, .wav, .opus) | Partial / Clunky | Very Limited | Native First-Class Support |
| YouTube Audio Playback & Offline Archive | No | Yes | Yes (Built-in Search, Stream & Download) |
| Spotify Playlist & Metadata Import | Yes | No | Yes (Import playlists without Spotify Premium) |
| Real-Time DSP Audio Effects (Nightcore, Slowed) | No | No | Yes (Nightcore, Slowed+Reverb, Bass Boost, Karaoke) |
| 10-Band Graphic Equalizer & 8D Spatial Audio | Limited | Basic | Yes (15+ Presets, Custom Bands, 360-degree 8D) |
| On-Device AI Synced Lyrics (Whisper + NLLB) | No | No | Yes (Local Neural Speech Recognition & Translation) |
| Zero-Trust Media Sandbox & Hardware Buffering | No | No | Yes (Hardware acceleration, protocol isolation) |
| Tamper-Proof Cryptographic Sharing | Proprietary | Proprietary | Yes (SHA-256 Checksums, Gzip, Vector QR) |
| Local REST & WebSocket API (OBS / Streamers) | No (Cloud only) | No | Yes (Localhost HTTP & WS API v2) |
| Discord Rich Presence & Web-Based RPC | Basic | Limited | Full Support (Desktop & Browser-compatible RPC) |

---

## Comprehensive Feature Breakdown

### 1. Real-Time DSP Audio Engine & Sound Effects
Neptune Music features an audio processing pipeline built on the Web Audio API with zero latency:
- **Nightcore Mode:** 1.25x speed boost paired with a high-shelf sparkle filter (6500Hz) and elevated pitch for upbeat playback.
- **Slowed + Reverb Mode:** 0.85x slowed tempo, deep low-pass warmth, and an algorithmic impulse response hall reverb for deep atmospheric soundscapes.
- **Bass Boost Mode:** Sub-bass peaking filter delivering +8dB of low-end punch between 60Hz and 120Hz without audio clipping.
- **Karaoke Mode:** Center-channel phase cancellation that isolates the backing instruments while suppressing center-panned vocals.
- **Precision Speed & Tempo Control:** Stepper buttons with step increments from 0.5x to 2.0x, optional pitch preservation, and a real-time animated tempo waveform visualizer.
- **10-Band Graphic Equalizer:** 15 pre-tuned acoustic profiles (Flat, Bass, Rock, Pop, Vocal, Treble, Classical, HyperX, Logitech, SteelSeries, Razer, FPS, Bass Cannon, Spatial) plus a custom 10-band slider array (-12dB to +12dB).
- **8D Spatial Audio Engine:** 360-degree binaural spatial panning with configurable modulation styles (Pure, Echo, Hall, Deep, and Fast).

### 2. Privacy-Preserving Mini Media Sandbox
To protect users against malicious payloads when opening external or shared media:
- **Protocol Isolation:** Restricts media streaming to file:, http:, https:, blob:, and data: schemes. Destructive protocols like javascript:, vbscript:, and data:text/html are immediately blocked.
- **File Whitelist:** Strict verification accepting only authentic media extensions (.mp3, .ogg, .wav, .flac, .m4a, .aac, .opus, .wma, .webm, .mp4, .mkv).
- **Executable & Shell Blocker:** Rejects executable extensions (.exe, .bat, .cmd, .ps1, .vbs, .dll, .scr) and terminates commands targeted at system tools (powershell.exe, cmd.exe, rundll32.exe).
- **Hardware Acceleration & Zero-Copy Memory Pool:** Buffer reuse pool ensures high performance and prevents CPU spikes during media decoding.

### 3. Cryptographic Share Center (Zero-Trust Sharing)
Share playlists and tracks securely without cloud tracking or centralized server dependencies:
- **SHA-256 Tamper Evident Signature:** Share codes follow the `NEPTUNE-PL-v1.<Checksum>.<Payload>` format. If a single bit is modified, the signature validation fails and rejects the code.
- **XSS & Injection Sanitization:** Song titles, artist names, and notes are sanitized against script tags, HTML injection, and shell sequences.
- **Directory Traversal Defense:** Rejects path traversal attempts (../, ..\, C:\, /etc/, system32).
- **Decompression Bomb Protection:** Imposes a strict 64 KB raw input ceiling and a 256 KB uncompressed payload limit.
- **Prototype Pollution Shield:** Inspects object trees before parsing to reject dangerous keys (`__proto__`, `constructor`, `prototype`).
- **Offline Vector SVG QR Code:** Generates zero-dependency vector QR codes for instant optical sharing.
- **Portable .neptuneplay Files & Social Templates:** Export lists as standalone files or format ready-to-paste Markdown snippets for Discord and social platforms.

### 4. On-Device AI Intelligence (100% Offline & Private)
- **Local Whisper Synchronized Lyrics:** Automatically listens to untagged audio and generates synchronized time-stamped lyrics (.lrc) locally on your device without sending audio to the cloud.
- **NLLB-200 Offline Translation:** Translates lyrics line-by-line into Turkish and 20+ languages using an on-device neural translation model.
- **RNNoise Filtering:** Neural noise suppression for voice input commands.
- **Process Isolation:** AI neural network inference runs in a separate helper process, so the user interface never drops frames and model memory is fully released when it exits.

### 5. Detailed Listening Analytics (Ear Time)
Track your personal listening habits without third-party tracking:
- **Time Periods:** Metrics across daily, weekly, monthly, and lifetime listening.
- **Top FX & Effect Distribution:** Identifies your most used sound effect (Nightcore, Slowed, Bass Boost, Karaoke, Normal), tracks exact active durations, and visualizes breakdown progress bars.
- **FX Active Percentage:** Calculates the ratio of processed audio versus unmodified original audio.
- **Weighted Speed & Tempo Metrics:** Calculates weighted average playback rate and identifies your most frequent speed preference.
- **Favorite Equalizer:** Ranks equalizer preset usage percentages.
- **8D Spatial Audio Ratio:** Tracks listening time and percentage in 8D audio mode.
- **Top Artists & Top Tracks:** Aggregates playtime across all tracks to calculate your most listened artist and favorite songs.

### 6. Local REST & WebSocket API v2
Built for streamers, bot creators, and developers to automate the player:
- **WebSocket Gateway (`ws://127.0.0.1:port/api/ws`):** Real-time bidirectional player control and event streaming.
- **REST Endpoints:** `/api/now-playing`, `/api/player/play`, `/api/player/pause`, `/api/player/seek`, `/api/fx`, `/api/eq`, `/api/lyrics/live`, `/api/library`, `/api/smart-playlists`.
- **OBS Studio Broadcast Overlay:** Clean transparent browser overlay for streaming setups displaying animated vinyl covers, artist, title, and synced lyrics.
- **Discord Integrations:** Full support for Discord Rich Presence as well as web-based Discord RPC fallback.
- **Interactive Documentation:** Live Swagger/OpenAPI docs served locally at `http://127.0.0.1:port/api/docs`.

### 7. Intuitive Desktop Interface & User Experience
- **Isolated Context Menu:** Right-click context menu features isolated scrolling for long playlist lists, preventing accidental menu dismissals.
- **Similar Song Recommendations:** Right-click any track and select "Benzer Şarkı Önerileri" to discover matching music without forced downloads. Add any recommended song with a single click.
- **Smart Title Cleaner:** Cleans YouTube clutter, redundant tags ("Official Video", "[HD]", "Clip Officiel"), and extracts clean Artist and Track names.
- **Watched Folders & Offline Archive:** Automatically indexes local music folders, detects duplicates, and repairs moved media files.
- **Discrete Community Watermark:** Minimalist translucent Discord invite link (`discord.gg/6dAdB9UCun`) at the bottom-right corner with 1-click clipboard copy.

---

## Getting Started

### System Requirements
- Windows 10 (version 1809 or higher) or Windows 11 (64-bit)
- 2 GB RAM (4 GB recommended)
- 600 MB free disk space

### Run from Source
Requires [Rust](https://rustup.rs), Node.js and the WebView2 runtime (included in Windows 11).
```bash
git clone https://github.com/xAftermann/Neptune-Music-Rust.git
cd Neptune-Music-Rust
npm install
npm start
```

### Running Tests
The backend is written in Rust and the interface in JavaScript, so each has its own test suite:
```bash
npm run test:rust
npm test
```

### Building Windows Installer (.exe)
```bash
node build/dist.js
```
The compiled installer will be output to the `release` directory and copied to your Desktop.

---

## Documentation Links
- [REST & WebSocket API Guide](API.md)
- [AI / Vibe Coder Integration Guide](NEPTUNE_API_VIBE_CODER_GUIDE.txt)
- [Bluetooth Remote Protocol](BLUETOOTH-REMOTE.md)
- [Legal Disclaimer & Terms](DISCLAIMER.md)
- [Changelog & Release Notes](CHANGELOG.md)

---

## Community & Support

Join our official Discord community for discussion, playlist sharing, feature requests, and support:
- **Discord Server:** [https://discord.gg/6dAdB9UCun](https://discord.gg/6dAdB9UCun)

---

## License & Legal Disclaimer

This project is licensed under the [ISC License](LICENSE).

**Important Legal Notice & Absolute Limitation of Liability:**
Neptune Music is an independent, open-source software application created purely for educational, research, and personal experimentation in client-side digital signal processing (DSP) and multimedia architecture.

- **Strict Non-Affiliation:** Neptune Music is **NOT** affiliated with, authorized by, endorsed by, sponsored by, or in any way officially connected with **Spotify AB**, **YouTube LLC**, **Google LLC**, **Alphabet Inc.**, or **Discord Inc.** All product names, logos, and registered trademarks belong to their respective owners. Their mention is strictly nominative for compatibility and interoperability under Fair Use doctrine.
- **Zero Content Hosting:** The developers and authors do **NOT** host, store, cache, upload, stream, or distribute any copyrighted music, audio, or video files. The application operates entirely client-side on the user's local hardware.
- **Sole User Liability & Hold Harmless:** The end-user assumes **100% full, exclusive, and sole civil and criminal liability** for any content searched, streamed, downloaded, or reproduced through this software. By downloading, compiling, or executing this tool, the user explicitly agrees to defend, indemnify, and hold harmless the authors and contributors from any copyright infringement claims, platform Terms of Service (ToS) violations, or legal disputes. The software is provided strictly **"AS IS"** without warranties of any kind. Complete legal terms are codified in [DISCLAIMER.md](DISCLAIMER.md).

---

## Türkçe Detaylı Özellik Kılavuzu

Neptune Music, Windows için geliştirilmiş açık kaynaklı, yerel öncelikli bir masaüstü müzik çalar ve medya kütüphanesidir. Spotify ve YouTube Music'e ücretsiz, reklamsız ve gizlilik odaklı bir alternatif sunar:

### Neden Neptune Music?
- **Reklamsız ve Ücretsiz:** Abonelik veya hesap zorunluluğu yoktur; tüm özellikler sınırsız ve açıktır.
- **Yerel Öncelikli (Local-First):** Tüm kütüphaneniz, şarkı sözleriniz ve ayarlarınız kendi bilgisayarınızda saklanır.
- **Gerçek Zamanlı DSP Ses Efektleri:** Nightcore (1.25x hız & tiz), Slowed + Reverb (0.85x & salon yankısı), Bass Boost (+8dB sub-bas), Karaoke (vokal kısma), 10-Bant Ekolayzer ve 360 derece 8D ses motoru.
- **Cihaz Üzerinde Çalışan Yapay Zeka:** Whisper ile internetsiz canlı senkronize şarkı sözü çıkarma, NLLB-200 ile 20'den fazla dilde çevrimdışı söz çevirisi.
- **Mini Medya Sandbox:** Güvenli protokol ve uzantı filtrelemesi ile zararlı dosyaları ve komutları engelleyen sıfır kopyalı donanım tampon koruması.
- **Kriptografik Paylaşım Merkezi:** SHA-256 imzalı kurcalanamaz kodlar, vektör SVG QR kodlar ve tek tıkla liste aktarımı.
- **Gelişmiş Kulak Süresi (İstatistikler):** En çok kullanılan efektler, ağırlıklı ortalama oynatma hızı, favori ekolayzer profilleri, 8D dinleme yüzdesi ve en çok dinlenen sanatçı sıralaması.
- **Yerel API v2 & Discord Entegrasyonu:** WebSocket ve REST API ile OBS Studio yayın katmanı, canlı şarkı sözü yayını ve Discord Rich Presence.
- **Benzer Şarkı Önerileri:** Bir şarkıya sağ tıklayarak benzer parçaları keşfetme ve tek tıkla kütüphaneye ekleme imkanı.
- **Topluluk ve Discord Sunucusu:** Sorularınız, önerileriniz, çalma listesi paylaşımları ve güncellemeler için resmi Discord sunucumuz: [https://discord.gg/6dAdB9UCun](https://discord.gg/6dAdB9UCun)
- **Yasal Sorumluluk Reddi, Kesin Bağımsızlık ve Kullanıcı Muafiyeti:** Neptune Music'in **Spotify AB**, **YouTube LLC**, **Google LLC** veya **Discord Inc.** ile hiçbir resmi veya ticari bağı yoktur. Proje sunucularında hiçbir telifli ses/video içeriği barındırılmaz. Yazılım yalnızca eğitim ve açık kaynak sinyal işleme araştırması amacıyla "OLDUĞU GİBİ" sağlanır. Bu yazılımın kullanımıyla dinlenen, indirilen veya işlenen tüm içeriklere ve platform hizmet şartlarına ilişkin **tüm hukuki, mali ve cezai sorumluluk münhasıran ve tamamen son kullanıcıya aittir; geliştiriciler her türlü hak talebinden ve sorumluluktan tamamen muaftır**. Ayrıntılı yasal metin için [DISCLAIMER.md](DISCLAIMER.md) dosyasını inceleyin.
