const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

test('arayuz dil seceneklerinde Macarca (hu) ve Rusca (ru) desteklenir', () => {
  const html = fs.readFileSync(path.join(__dirname, '../dist/renderer/index.html'), 'utf8');
  assert.ok(html.includes('value="hu"'), 'Arayuz ayarlarinda hu dili secenegi bulunmalidir');
  assert.ok(html.includes('value="ru"'), 'Arayuz ayarlarinda ru dili secenegi bulunmalidir');

  const mainJs = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/main-BO-Tg4de.js'), 'utf8');
  assert.ok(mainJs.includes('hu: {'), 'main script icinde hu dil sozlugu tanimli olmalidir');
  assert.ok(mainJs.includes('ru: {'), 'main script icinde ru dil sozlugu tanimli olmalidir');
});

test('sozler kisminda dogrudan ceviri dili secici ve tekrar cevir ozelligi tanimlidir', () => {
  const html = fs.readFileSync(path.join(__dirname, '../dist/renderer/index.html'), 'utf8');
  assert.ok(html.includes('id="lyrics-quick-target-lang"'), 'lyrics-quick-target-lang secim kutusu bulunmalidir');
  assert.ok(html.includes('id="lyrics-retranslate-btn"'), 'lyrics-retranslate-btn tekrar cevir butonu bulunmalidir');
  assert.ok(html.includes('id="lyrics-tools-target-lang-select"'), 'lyrics-tools-target-lang-select secim kutusu bulunmalidir');
  assert.ok(html.includes('id="lyrics-tools-retranslate-btn"'), 'lyrics-tools-retranslate-btn tekrar cevir butonu bulunmalidir');

  const bridge = fs.readFileSync(path.join(__dirname, '../src-tauri/bridge/neptune-api.js'), 'utf8');
  assert.ok(bridge.includes('forceRetranslate'), 'kopru forceRetranslate parametresini aktarmalidir');

  const toolbarJs = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/lyrics-translation-toolbar.js'), 'utf8');
  assert.ok(toolbarJs.includes('triggerRetranslate'), 'lyrics-translation-toolbar icinde triggerRetranslate tanimli olmalidir');
});

test('dil secenekleri kendi ana dilinde (endonym) yazilir ve 4 dil sozlugu %100 anahtar esitligine sahiptir', () => {
  const html = fs.readFileSync(path.join(__dirname, '../dist/renderer/index.html'), 'utf8');
  assert.ok(html.includes('<strong data-i18n="language.tr">Türkçe</strong>'));
  assert.ok(html.includes('<strong data-i18n="language.en">English</strong>'));
  assert.ok(html.includes('<strong data-i18n="language.hu">Magyar</strong>'));
  assert.ok(html.includes('<strong data-i18n="language.ru">Русский</strong>'));

  const mainJs = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/main-BO-Tg4de.js'), 'utf8');
  const startIdx = mainJs.indexOf('var e = {');
  const endIdx = mainJs.indexOf('  detectSystemDefaultLang =');
  assert.ok(startIdx !== -1 && endIdx !== -1, 'main-BO-Tg4de.js icinde ceviri sozlugu bulunmalidir');

  const dictCode = mainJs.slice(startIdx + 'var e = '.length, endIdx).trim().replace(/,$/, '');
  const dict = vm.runInNewContext('(' + dictCode + ')');

  const trKeys = Object.keys(dict.tr).sort();
  for (const lang of ['tr', 'en', 'hu', 'ru']) {
    assert.equal(dict[lang]['language.tr'], 'Türkçe', `${lang} sozlugunde language.tr kendi ana dilinde Türkçe olmalidir`);
    assert.equal(dict[lang]['language.en'], 'English', `${lang} sozlugunde language.en kendi ana dilinde English olmalidir`);
    assert.equal(dict[lang]['language.hu'], 'Magyar', `${lang} sozlugunde language.hu kendi ana dilinde Magyar olmalidir`);
    assert.equal(dict[lang]['language.ru'], 'Русский', `${lang} sozlugunde language.ru kendi ana dilinde Русский olmalidir`);

    const langKeys = Object.keys(dict[lang]).sort();
    assert.deepEqual(langKeys, trKeys, `${lang} sozlugu tr sozlugu ile birebir ayni anahtarlara sahip olmalidir`);
  }

  // index.html icindeki tum data-i18n anahtarlari sozlukte bulunmali
  const i18nMatches = [...html.matchAll(/data-i18n(?:-[a-z]+)?="([^"]+)"/g)].map((m) => m[1]);
  for (const key of i18nMatches) {
    assert.ok(dict.tr[key] !== undefined, `index.html icindeki "${key}" anahtari sozlukte tanimli olmalidir`);
  }
});

test('sozler ses cikis gecikmesini (outputLatency + baseLatency) ve intro sure farkini telafi eder, senkron kaydirma kontrollerine sahiptir', () => {
  const html = fs.readFileSync(path.join(__dirname, '../dist/renderer/index.html'), 'utf8');
  assert.ok(html.includes('id="lyrics-offset-minus1s-btn"'));
  assert.ok(html.includes('id="lyrics-offset-minus-btn"'));
  assert.ok(html.includes('id="lyrics-offset-value"'));
  assert.ok(html.includes('id="lyrics-offset-plus-btn"'));
  assert.ok(html.includes('id="lyrics-offset-plus1s-btn"'));
  assert.ok(html.includes('id="lyrics-offset-reset-btn"'));

  const mainJs = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/main-BO-Tg4de.js'), 'utf8');
  assert.ok(mainJs.includes('function getEffectiveLyricsTimeMs()'));
  assert.ok(mainJs.includes('function computeAutoIntroOffsetMs('));
  assert.ok(mainJs.includes('outputLatency'));
  assert.ok(mainJs.includes('baseLatency'));
  assert.ok(mainJs.includes('setLyricsOffset'));
  assert.ok(mainJs.includes('getLyricsOffset'));
  assert.ok(mainJs.includes('__neptuneGetEffectiveLyricsTimeMs'));

  const karaokeJs = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/karaoke-words.js'), 'utf8');
  assert.ok(karaokeJs.includes('__neptuneGetEffectiveLyricsTimeMs'));

  const overlayJs = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/lyrics-overlay.js'), 'utf8');
  assert.ok(overlayJs.includes('getLyricsOffset'));

  const waveformJs = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/waveform-enhancer.js'), 'utf8');
  assert.ok(waveformJs.includes('ab-loop-btn'));
  assert.ok(waveformJs.includes('neptune:beatmap'));

  const libAdvJs = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/library-advanced.js'), 'utf8');
  assert.ok(libAdvJs.includes('library-duplicates-btn'));
  assert.ok(libAdvJs.includes('smart-rule-toggle-btn'));
});


