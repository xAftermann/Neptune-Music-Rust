# Neptune Music — Gelişmiş Yerel HTTP, WebSocket & Web RPC API Kılavuzu

Neptune Music, harici programların (Stream Deck, OBS Studio, Discord Web, Discord botları, telefon kumandaları, Python/Node.js betikleri, Home Assistant, otomasyon araçları vb.) müzik oynatıcısını kontrol edebilmesi ve kütüphane işlemlerini yönetebilmesi için kapsamlı bir **HTTP REST, WebSocket, Server-Sent Events (SSE) ve Web Tabanlı Discord RPC** arayüzü sunar.

---

## 1. Temel Bağlantı, Protokoller ve Güvenlik

* **Protokoller:** HTTP/1.1, WebSockets (`ws://`), Server-Sent Events (SSE)
* **Varsayılan Adres:** `http://127.0.0.1:1437` *(Port, Ayarlar > Yerel API menüsünden 1–65535 arasında değiştirilebilir)*
* **WebSocket Uç Noktası:** `ws://127.0.0.1:1437/api/ws`
* **Görsel API Dokümantasyonu (Swagger UI):** `http://127.0.0.1:1437/api/docs`
* **OpenAPI 3.0 Şeması:** `http://127.0.0.1:1437/api/openapi.json`
* **Dahili Web Kumandası:** `http://127.0.0.1:1437/` *(Tarayıcıdan kullanılabilen hazır web kontrol paneli)*
* **OBS Canlı Yayın Katmanı:** `http://127.0.0.1:1437/overlay` *(OBS Studio Browser Source için şeffaf widget)*
* **Discord Web RPC Eklentisi:** `http://127.0.0.1:1437/api/discord-rpc/userscript.js`

### Kimlik Doğrulama (Authentication)
Ayarlar menüsünden "Erişim anahtarı zorunlu" seçeneği etkinleştirildiğinde şu yöntemlerden biriyle erişim anahtarı iletilmelidir:
1. **HTTP Header:** `Authorization: Bearer <ANAHTAR>`
2. **HTTP Header:** `X-Api-Token: <ANAHTAR>`
3. **URL Parametresi:** `?token=<ANAHTAR>` (WebSocket ve SSE için idealdir)

*(Aşağıdaki genel uç noktalar anahtar gerektirmez: `GET /api/ping`, `GET /api/docs`, `GET /api/openapi.json`, `GET /api/playback/cover`, `GET /api/discord-rpc/activity`, `GET /api/discord-rpc/status`, `GET /api/discord-rpc/userscript.js`, `GET /overlay`)*.

---

## 2. Discord Web RPC (Masaüstü Uygulaması Olmadan Çalışma)

Discord masaüstü uygulaması bilgisayarda açık veya kurulu olmasa bile, tarayıcıda (`discord.com/app`) veya harici servislerde oynatılan müziğin zengin durum olarak gösterilmesi için Web RPC mimarisi entegre edilmiştir.

### 2.1. Discord Web Eklentisi (Tampermonkey / Violentmonkey)
Discord Web kullanan kullanıcılar tek bir tıkla zengin durumu Discord hesaplarıyla senkronize edebilir:
1. Tarayıcınıza **Tampermonkey** veya **Violentmonkey** kurun.
2. `http://127.0.0.1:1437/api/discord-rpc/userscript.js` adresini açarak betiği yükleyin.
3. Betik, Discord Web üzerinde (`discord.com/app`) çalışarak Neptune Music'ten çalan şarkıyı anlık çeker ve Discord özel durumunuzu (`🎵 Şarkı — Sanatçı`) otomatik günceller, duraklatıldığında temizler ve Discord arayüzünün sol altına şık bir Neptune rozeti yerleştirir.

### 2.2. Web RPC Uç Noktaları
| Uç Nokta | Metot | Açıklama |
| --- | --- | --- |
| `/api/discord-rpc/activity` | `GET` | Discord Rich Presence standart formatında (details, state, timestamps, assets, buttons) anlık aktivite JSON nesnesini döner. Yetki gerektirmez; Discord Web, PreMiD veya web servisleri doğrudan okuyabilir. |
| `/api/discord-rpc/activity` | `POST` | Özel bir Discord aktivite nesnesi göndererek durumu anlık günceller. |
| `/api/discord-rpc/status` | `GET` | Masaüstü RPC, Web RPC ve Discord Gateway bot bağlantı durumlarını bildirir. |
| `/api/discord-rpc/clear` | `POST` | Discord aktivitesini temizler. |
| `/api/discord-rpc/userscript.js` | `GET` | Hazır JavaScript Tampermonkey eklenti kodunu sunar. |

### 2.3. Discord Bot Gateway Desteği
Ayarlar bölümüne bir **Discord Bot Token** girildiğinde, masaüstü uygulaması kapalı olsa dahi Neptune Music doğrudan Discord Gateway'e (`wss://gateway.discord.gg`) bağlanarak bot üzerinden dinleme durumunu sunucularda anlık gösterir.

---

## 3. WebSocket API (`ws://127.0.0.1:1437/api/ws`)

Diğer programların yoklama (polling) yapmadan, tek bir soket bağlantısı üzerinden anlık durum değişikliklerini dinlemesi ve komut göndermesi için çift yönlü WebSocket desteği mevcuttur.

### Bağlantı Kurma
```javascript
const ws = new WebSocket('ws://127.0.0.1:1437/api/ws?token=ERISIM_ANAHTARINIZ');

ws.onmessage = (event) => {
  const { event: ev, data } = JSON.parse(event.data);
  console.log('Alınan olay:', ev, data);
};
```

### Olaylar (Sunucudan İstemciye)
* `connected`: Soket bağlandığında anlık oynatıcı durumunu gönderir.
* `track-changed`: Şarkı değiştiğinde yeni şarkı bilgilerini aktarır.
* `playback-changed`: Oynatma duraklatıldığında veya devam ettirildiğinde tetiklenir.
* `progress`: Şarkı ilerledikçe anlık saniye ve süreyi bildirir.
* `discord-rpc:activity`: Discord zengin durum aktivitesi değiştiğinde tetiklenir.

### Komut Gönderme (İstemciden Sunucuya)
```json
// Oynat/Duraklat
{ "action": "playPause" }

// Ses seviyesini ayarla (0-100)
{ "action": "volume", "volume": 65 }

// Belirli saniyeye sar
{ "action": "seek", "position": 120 }

// 8D ses efektini aç/kapat
{ "action": "8d", "enabled": true }

// Sonraki parçaya geç
{ "action": "next" }
```

---

## 4. OBS Studio Canlı Yayın Katmanı (`/overlay`)

Twitch, YouTube veya Kick yayıncıları için tasarlanmış şeffaf ve animasyonlu tarayıcı kaynağıdır:
* **OBS URL:** `http://127.0.0.1:1437/overlay`
* **Önerilen Boyut:** Genişlik 540px, Yükseklik 180px.
* **Özellikler:** Şeffaf arka plan, albüm kapağı, animasyonlu ses dalgası görselleştiricisi, çalan parça adı, sanatçı, süre çubuğu ve **canlı senkronize söz satırları**.

---

## 5. HTTP REST Uç Noktaları

### 5.1. Durum ve Görsel Medya
| Uç Nokta | Metot | Açıklama |
| --- | --- | --- |
| `/api/now-playing` | `GET` | Şarkı, süre, ses seviyesi, aktif Audio FX, ekolayzer ve canlı sözleri içeren birleşik zengin durum. |
| `/api/playback` | `GET` | Temel oynatıcı durumu. |
| `/api/playback/cover` | `GET` | Çalan şarkının albüm kapağını doğrudan görsel akışı (`image/jpeg`, `image/png` veya SVG) olarak sunar. Stream Deck ve web sayfalarında `<img src="..." />` şeklinde doğrudan kullanılabilir. |
| `/api/lyrics/live` | `GET` | Milisaniye hassasiyetinde o an çalan söz satırı, sonraki satır ve zaman damgaları. |

### 5.2. Audio FX ve Ekolayzer Kontrolleri
| Uç Nokta | Metot | Parametre / Gövde | Açıklama |
| --- | --- | --- | --- |
| `/api/playback/fx` | `GET` | - | Aktif FX modu (`normal`, `nightcore`, `slowed`, `bassboost`, `karaoke`), özel slider parametreleri ve 8D durumunu döner. |
| `/api/playback/fx` | `POST` | `{"mode": "bassboost", "custom": {"bassBoost": 12}}` | Efekt modunu ve özel kazanç kaydırıcılarını ayarlar. |
| `/api/playback/fx/reset` | `POST` | - | Efektleri varsayılan değerlere sıfırlar. |
| `/api/playback/eq` | `GET` | - | Aktif ekolayzer profili ve 10 bant kazanç değerlerini döner. |
| `/api/playback/eq` | `POST` | `{"preset": "bass", "gains": [4, 4, 3, ...]}` | Ekolayzer profilini veya kazançlarını günceller. |

### 5.3. Oynatma ve Arama Komutları
| Uç Nokta | Metot | Parametre / Gövde | Açıklama |
| --- | --- | --- | --- |
| `/api/playback/:command` | `POST` | - | `play`, `pause`, `playpause`, `next`, `prev`, `stop`, `mute`, `volumeup`, `volumedown` |
| `/api/playback/seek` | `POST` | `{"position": 90}` | Şarkıyı belirtilen saniyeye sarar. |
| `/api/playback/volume` | `POST` | `{"volume": 70}` | Ses düzeyini ayarlar (0–100). |
| `/api/playback/speed` | `POST` | `{"rate": 1.25}` | Oynatma hızını ayarlar (0.5–2.0). |
| `/api/playback/shuffle` | `POST` | `{"enabled": true}` | Karışık çalmayı açar/kapatır. |
| `/api/playback/repeat` | `POST` | `{"mode": "all"}` | Tekrar modunu ayarlar (`off`, `all`, `one`). |
| `/api/playback/8d` | `POST` | `{"enabled": true}` | 8D ses efektini açar/kapatır. |
| `/api/play` | `POST` | `{"trackId": "...", "playlistId": "..."}` | Belirli şarkıyı veya listeyi çalar. |
| `/api/play/search` | `POST` | `{"query": "Duman Haberin Yok"}` | Şarkıyı kütüphanede veya çevrimiçi arayıp doğrudan başlatır. |

### 5.4. Çalma Kuyruğu (Queue)
| Uç Nokta | Metot | Parametre / Gövde | Açıklama |
| --- | --- | --- | --- |
| `/api/queue` | `GET` | - | Mevcut çalma kuyruğunu getirir. |
| `/api/queue` | `POST` | `{"trackId": "...", "next": true}` | Şarkıyı kuyruğa veya "Sıradaki Çal" olarak ekler. |
| `/api/queue/clear` | `POST` | - | Çalma kuyruğunu temizler. |

### 5.5. Paylaşım Merkezi (Share Center)
| Uç Nokta | Metot | Parametre / Gövde | Açıklama |
| --- | --- | --- | --- |
| `/api/share/:code` | `GET` | - | Paylaşım kodunu çözümler ve çalma listesi önizlemesini getirir. |
| `/api/share/export/:playlistId` | `POST` | - | Belirtilen çalma listesi için şifrelenmiş güvenli paylaşım kodu üretir. |
| `/api/share/import` | `POST` | `{"code": "..."}` | Paylaşım kodundan kütüphaneye yeni çalma listesi oluşturur. |

---

### 5.6. Spotify Uyumlu Oynatıcı Arayüzü (`/v1`)
Spotify Web API'nin oynatıcı uç noktalarıyla aynı yol ve yanıt biçimini sunar. Spotify'a göre yazılmış botlar, widget'lar ve araçlar, taban adresi `http://127.0.0.1:1437/v1` (veya `/api/v1`) yaparak şu an çalan şarkıyı Neptune'dan okuyabilir. Kimlik doğrulama diğer uç noktalarla aynıdır: anahtar zorunluysa `Authorization: Bearer <Neptune API anahtarı>` gönderin. Başarılı komutlar Spotify gibi `204` ve boş gövde döndürür; hatalar `{"error": {"status": 400, "message": "..."}}` biçimindedir.

| Uç Nokta | Metot | Açıklama |
| --- | --- | --- |
| `/v1/me` | `GET` | Kullanıcı profili (`Neptune Music`). |
| `/v1/me/player` | `GET` | Çalan şarkı, `device`, `shuffle_state` ve `repeat_state`. Çalan şarkı yoksa `204`. |
| `/v1/me/player/currently-playing` | `GET` | `item` (track), `progress_ms`, `is_playing`, `timestamp`, `context`. Çalan şarkı yoksa `204`. |
| `/v1/me/player/devices` | `GET` | Tek cihaz: Neptune Music. |
| `/v1/me/player/recently-played?limit=20` | `GET` | Dinleme geçmişi (1-50 kayıt). |
| `/v1/me/player/play` | `PUT` | Gövdesiz çağrı çalmayı devam ettirir. `{"uris": ["neptune:track:<kimlik>", ...]}` ilk şarkıyı çalar, kalanları kuyruğa ekler. `{"context_uri": "neptune:playlist:<kimlik veya ad>", "offset": {"uri": ...}}` listeyi başlatır (`offset.position` da kabul edilir). `position_ms` önce oraya sarar. |
| `/v1/me/player/queue` | `GET` | `currently_playing` ve sıradaki şarkılar (`queue`). |
| `/v1/me/player/queue?uri=neptune:track:<kimlik>` | `POST` | Şarkıyı kuyruğun sonuna ekler. |
| `/v1/search?q=ceza&type=track&limit=20&offset=0` | `GET` | Kütüphanede başlık ve sanatçıya göre arar. Yalnızca `track` sonuç verir; `album`, `artist`, `playlist` gibi türler boş sayfa döner. |
| `/v1/tracks/{kimlik}` | `GET` | Tek şarkı. |
| `/v1/tracks?ids=a,b` | `GET` | En fazla 50 şarkı; bulunamayan kimlik için `null`. |
| `/v1/me/player/pause` | `PUT` | Duraklatır. |
| `/v1/me/player/next`, `/v1/me/player/previous` | `POST` | Sonraki ve önceki şarkı. |
| `/v1/me/player/seek?position_ms=30000` | `PUT` | Konuma sarar. |
| `/v1/me/player/volume?volume_percent=40` | `PUT` | Ses düzeyi (0-100). |
| `/v1/me/player/shuffle?state=true` | `PUT` | Karışık çalmayı açar veya kapatır. |
| `/v1/me/player/repeat?state=track` | `PUT` | `track`, `context` veya `off`. `context` yalnızca çalma listesinden çalarken geçerlidir; kütüphaneden çalarken `track` olur. |

Spotify'dan farklar:
* **Kimlikler ve bağlantılar:** şarkı, sanatçı ve albüm kimlikleri Neptune kimlikleridir (`uri` değerleri `neptune:track:...`). `external_urls` boştur, Spotify'a ait değildir. Spotify bağlantısına ihtiyaç duyan araçlar bu alanı bulamaz.
* **Albüm:** Neptune'da albüm kavramı yoktur. `album.name` çalma listesi adı, yoksa şarkı adıdır; `album.images` çalan şarkının kapağını (`/api/playback/cover`) gösterir. Sanatçı metni "A, B & C" biçiminden ayrı sanatçılara bölünür.
* **Kimlik doğrulama:** Spotify'ın OAuth akışı (`accounts.spotify.com`) yoktur. Yalnızca taban adresi değiştirilebilen ve doğrudan bir erişim anahtarı kabul eden araçlar çalışır.
* **Adresler:** `uris` ve `context_uri` yalnızca Neptune adreslerini kabul eder; `spotify:track:...` gibi adresler `400` döner (Neptune bu şarkılara sahip değildir). Arama Spotify kataloğunu değil Neptune kütüphanesini tarar.
* **Desteklenmeyenler:** albüm, sanatçı ve çalma listesi araması, kitaplık (`/me/tracks`), çalma listesi yönetimi ve OAuth. Bilinmeyen yollar `404` döner.
* **Konum ve gecikme:** arayüz durumu birkaç saniyede bir bildirir; `progress_ms` son bildirimden bu yana geçen süre kadar ilerletilerek verilir. Karıştırma, tekrar, ses düzeyi ve şarkı değişikliği bir komuttan sonra en geç sonraki bildirimde (birkaç saniye içinde) yansır.

### 5.7. Dinleme İstatistikleri

| Uç nokta | Yöntem | Açıklama |
| --- | --- | --- |
| `/api/stats` | `GET` | Toplam, bugün, hafta, ay ve en çok dinlenenler özeti. |
| `/api/stats/year?year=2026` | `GET` | Yıl özeti: toplam süre, etkin gün, en yoğun gün, en uzun art arda gün, aylık dağılım, en çok dinlenen şarkı ve sanatçılar. `year` verilmezse içinde bulunulan yıl kullanılır. |
| `/api/stats/export?year=2026` | `GET` | Gün gün süreler ve şarkı dökümüyle tam dışa aktarma (JSON). `year` verilmezse tüm zamanlar. CSV için Ayarlar > Sistem > Dinleme İstatistikleri Dışa Aktarma kullanılır. |

Şarkı bazlı döküm yıllara göre ancak bu özellikten sonra tutulmaya başlandı; daha eski yıllar için yalnızca günlük süreler vardır (`trackDataAvailable: false`). Silinmiş şarkılar dökümde görünmez.

## 6. Kod Örnekleri

### Python (Gelişmiş Denetim & WebSocket)
```python
import requests
import json
import websocket

API = "http://127.0.0.1:1437"
TOKEN = "ERISIM_ANAHTARINIZ"
headers = {"Authorization": f"Bearer {TOKEN}"}

# Anlık durumu ve canlı sözleri al
info = requests.get(f"{API}/api/now-playing", headers=headers).json()
print("Çalan:", info.get("track", {}).get("title"))

# Bass Boost efektini etkinleştir
requests.post(f"{API}/api/playback/fx", json={"mode": "bassboost", "custom": {"bassBoost": 10}}, headers=headers)

# Şarkı arat ve çal
requests.post(f"{API}/api/play/search", json={"query": "Metallica Nothing Else Matters"}, headers=headers)
```

### Node.js (WebSocket Dinleyicisi)
```javascript
const WebSocket = require('ws');
const ws = new WebSocket('ws://127.0.0.1:1437/api/ws?token=ERISIM_ANAHTARINIZ');

ws.on('open', () => console.log('Neptune Music API bağlandı.'));
ws.on('message', (data) => {
  const { event, data: payload } = JSON.parse(data);
  if (event === 'track-changed') {
    console.log('Yeni şarkı başladı:', payload.track.title, '—', payload.track.artist);
  }
});
```

### cURL
```bash
# Canlı senkronize söz satırını öğren
curl http://127.0.0.1:1437/api/lyrics/live -H "Authorization: Bearer ANAHTAR"

# Albüm kapağını kaydet
curl -o kapak.jpg http://127.0.0.1:143/api/playback/cover
```
