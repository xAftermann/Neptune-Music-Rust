// Neptune Music - Sozleri Internetten Alma, AI Canli Yuzde (%) ve AMD/NVIDIA DirectML Destegi Test Paketi

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const ROOT_DIR = path.resolve(__dirname, '..');
const INDEX_HTML_FILE = path.join(ROOT_DIR, 'dist', 'renderer', 'index.html');
const STREAMING_LYRICS_FILE = path.join(ROOT_DIR, 'dist', 'renderer', 'assets', 'streaming-lyrics.js');
const MAIN_JS_FILE = path.join(ROOT_DIR, 'dist', 'renderer', 'assets', 'main-BO-Tg4de.js');

test('Lyrics Online Fetch UI: index.html icinde internetten soz alma butonlari ve canli AI yuzde barı bulunmalidir', () => {
  assert.ok(fs.existsSync(INDEX_HTML_FILE));
  const html = fs.readFileSync(INDEX_HTML_FILE, 'utf8');

  // Internetten soz alma butonlari
  assert.ok(html.includes('id="lyrics-fetch-online-btn"'), 'Sözler araç çubuğunda internetten söz getirme butonu bulunmalıdır');
  assert.ok(html.includes('id="lyrics-empty-online-btn"'), 'Boş söz durumunda internetten arama butonu bulunmalıdır');
  assert.ok(html.includes('data-i18n="lyrics.fetchOnlineBtn"'), 'i18n anahtarı atanmış olmalıdır');

  // AI Canli Yuzde ve Ilerleme cubugu
  assert.ok(html.includes('id="lyrics-ai-progress-wrap"'), 'Canlı ilerleme kapsayıcısı bulunmalıdır');
  assert.ok(html.includes('id="lyrics-ai-progress-pct"'), 'Canlı yüzde (%) gösterge alanı bulunmalıdır');
  assert.ok(html.includes('id="lyrics-ai-progress-fill"'), 'Dinamik ilerleme dolgu çubuğu bulunmalıdır');
});

test('Streaming Lyrics: streaming-lyrics.js hem transkripsiyon hem de ceviri yuzdelerini (%0-%100) ekrana yansitmali ve online getirmeyi baglamalidir', () => {
  assert.ok(fs.existsSync(STREAMING_LYRICS_FILE));
  const code = fs.readFileSync(STREAMING_LYRICS_FILE, 'utf8');

  assert.ok(code.includes('updateAiProgress'), 'Canlı ilerleme ve yüzde güncelleme fonksiyonu bulunmalıdır');
  assert.ok(code.includes('forceFetchLyrics'), 'İnternetten söz çekme API köprüsü bağlanmalıdır');
  assert.ok(code.includes('handleFetchOnlineLyrics'), 'İnternetten getirme tıklama işleyicisi tanımlı olmalıdır');
  assert.ok(code.includes('lyrics-fetch-online-btn'), 'Araç çubuğu butonu dinlenmelidir');
  assert.ok(code.includes('lyrics-empty-online-btn'), 'Boş kutu butonu dinlenmelidir');
});

test('Lyrics Karaoke Flow: harfi harfine / kelimesi kelimesine akis ve soylenen kelimede hafif mavimsi vurgu bulunmalidir', () => {
  const mainJs = fs.readFileSync(MAIN_JS_FILE, 'utf8');
  assert.ok(mainJs.includes('getLineWords'), 'Standart LRC ve zaman damgasiz sozlerde harf/kelime zamanlamasini tureten getLineWords bulunmalidir');
  assert.ok(mainJs.includes('current-word'), 'O anda soylenen kelimeyi isaretleyen current-word sinifi bulunmalidir');
  assert.ok(mainJs.includes('sung-word'), 'Soylenmesi biten kelimeleri isaretleyen sung-word sinifi bulunmalidir');

  const featuresCss = fs.readFileSync(path.join(ROOT_DIR, 'dist', 'renderer', 'assets', 'features.css'), 'utf8');
  assert.ok(featuresCss.includes('.lyrics-line.active .lyrics-line-text .w.current-word'), 'O an soylenen kelime icin CSS kurali tanimli olmalidir');
  assert.ok(featuresCss.includes('#56c8ff'), 'O an soylenen kelimede mavimsi/cyan gradyan tonu bulunmalidir');
  assert.ok(featuresCss.includes('.lyrics-line.active .lyrics-line-text .w.sung-word'), 'Soylenmesi bitmis kelime icin canli beyaz kural tanimli olmalidir');
});






