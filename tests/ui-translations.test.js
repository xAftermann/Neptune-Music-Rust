'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const { loadDict, translator } = require('./helpers/i18n-dict');

const assets = path.join(__dirname, '..', 'dist', 'renderer', 'assets');
const read = (name) => fs.readFileSync(path.join(assets, name), 'utf8');

// Bu modüllerin kullanıcıya görünen metinleri ana sözlükten gelir.
const TRANSLATED_MODULES = [
  'neptune-wrapped.js',
  'share-center.js',
  'discord-auth.js',
  'streaming-lyrics.js',
  'lyrics-translation-toolbar.js',
  'plugin-engine.js',
  'game-mode.js',
  'local-audio-open.js',
  'ytdlp-settings.js'
];

const TURKISH = /[çğıöşüÇĞİÖŞÜ]/;

/** Yorum ve konsol satırları dışında Türkçe harf taşıyan kod satırları. */
function turkishCodeLines(source) {
  let inBlock = false;
  const hits = [];
  source.split('\n').forEach((raw, index) => {
    let line = raw.trim();
    if (inBlock) {
      if (line.includes('*/')) inBlock = false;
      return;
    }
    if (line.startsWith('/*')) {
      if (!line.includes('*/')) inBlock = true;
      return;
    }
    if (line.startsWith('//') || line.startsWith('*')) return;
    line = line.replace(/([;,{)(])\s*\/\/ .*$/, '$1');
    if (/console\.(warn|error|log|debug|info)\(/.test(line)) return;
    if (/^[`'"]\[[\w-]+\] /.test(line)) return; // birden çok satıra bölünmüş konsol iletisinin etiketi
    if (TURKISH.test(line)) hits.push(`${index + 1}: ${line}`);
  });
  return hits;
}

test('Çevrilen modüllerde koda gömülü Türkçe arayüz metni kalmaz', () => {
  for (const name of TRANSLATED_MODULES) {
    assert.deepEqual(turkishCodeLines(read(name)), [], name);
  }
});

test('Ana dosyadaki her çeviri anahtarı sözlükte bulunur ve kodda Türkçe arayüz metni kalmaz', () => {
  const dict = loadDict();
  const main = read('main-BO-Tg4de.js');
  const code = main.slice(main.indexOf('\n  detectSystemDefaultLang = '));
  const keys = new Set([...code.matchAll(/\bn\(\s*[`'"]([a-zA-Z][\w.]*)[`'"]/g)].map((m) => m[1]));
  assert.ok(keys.size > 100, 'ana dosyadaki n() çağrıları bulunur');
  assert.deepEqual([...keys].filter((key) => !(key in dict.tr)), [], 'sözlükte olmayan anahtar ekranda adıyla görünür');
  assert.deepEqual(turkishCodeLines(code), []);
});

test('İngilizce, Macarca ve Rusça sözlükte Türkçe metin kalmaz', () => {
  const dict = loadDict();
  for (const lang of ['en', 'hu', 'ru']) {
    const leftovers = Object.keys(dict.tr).filter((key) => key !== 'language.tr' && (
      /[ğışĞŞİ]/.test(dict[lang][key]) || (dict[lang][key] === dict.tr[key] && TURKISH.test(dict.tr[key]))
    ));
    assert.deepEqual(leftovers, [], lang);
  }
});

test('Paylaşım Merkezi simgeli düğmelerin yazı alanını değiştirir, simgeyi silmez', () => {
  const source = read('share-center.js');
  assert.doesNotMatch(source, /validateBtn\.textContent\s*=/, 'doğrulama düğmesinin simgesi ve çeviri etiketi korunur');
  assert.doesNotMatch(source, /confirmImportBtn\.textContent\s*=/, 'içe aktarma düğmesindeki sayaç etiketi kopmaz');
  assert.match(source, /setButtonLabel\(validateBtn, tShare\('share\.validateBtn'\)\)/);

  // setButtonLabel yalnızca içteki etiketi değiştirir.
  const start = source.indexOf('  function setButtonLabel(');
  const end = source.indexOf('\n  }\n', start) + 4;
  const setButtonLabel = vm.runInNewContext(`(${source.slice(start, end).trim()})`);
  const span = { textContent: 'eski' };
  const button = { textContent: 'simge+eski', querySelector: (sel) => (sel === 'span' ? span : null) };
  setButtonLabel(button, 'Checking...');
  assert.equal(span.textContent, 'Checking...');
  assert.equal(button.textContent, 'simge+eski');
  const plain = { textContent: 'eski', querySelector: () => null };
  setButtonLabel(plain, 'Generating code...');
  assert.equal(plain.textContent, 'Generating code...');
});

test('Şu an çalan düğmesi her dilde boş oynatıcıyı tanır', () => {
  const source = read('share-center.js');
  assert.match(source, /isNoTrackTitle\(playerTitleEl, title\)/);
  assert.doesNotMatch(source, /'Çalan şarkı yok'/);
  const discord = read('discord-auth.js');
  assert.doesNotMatch(discord, /getLivePlayback|updateLiveActivityElements|setInterval/, 'kullanılmayan canlı etkinlik izleyicileri kaldırıldı');
});

test('Yerel dosya açma seçilen dilde uyarır ve düğmeyi geri yükler', async () => {
  const alerts = [];
  const listeners = {};
  const button = {
    disabled: false,
    textContent: 'Open Audio File',
    addEventListener: (type, fn) => { listeners[type] = fn; }
  };
  const window = {
    __neptuneT: translator('en'),
    dispatchEvent() {},
    neptune: {
      chooseLocalFiles: async () => {
        assert.equal(button.textContent, 'Opening files...');
        return [{ ok: true }, { ok: false, error: '' }];
      }
    }
  };
  const document = {
    readyState: 'complete',
    getElementById: (id) => (id === 'open-local-files-btn' ? button : null),
    addEventListener() {}
  };
  vm.runInNewContext(read('local-audio-open.js'), { window, document, alert: (m) => alerts.push(m), CustomEvent: class {}, console });
  await listeners.click();
  assert.deepEqual(alerts, ['1 audio files added, 1 files rejected:\nUnsupported file type.']);
  assert.equal(button.textContent, 'Open Audio File');
  assert.equal(button.disabled, false);
});

test('Oyun modu bildirimi seçilen dilde gösterilir', () => {
  const source = read('game-mode.js');
  assert.match(source, /showNotification\(tG\('gameMode\.onToast'\)\)/);
  assert.match(source, /showNotification\(tG\('gameMode\.offToast'\)\)/);
  const ru = translator('ru');
  assert.match(ru('gameMode.onToast'), /^Игровой режим включён/);
});

test('Eklenti güvenlik uyarısı ve ayar penceresi çeviri etiketleri taşır', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'dist', 'renderer', 'index.html'), 'utf8');
  const dict = loadDict();
  for (const key of ['plugins.alert.title', 'plugins.alert.subtitle', 'plugins.alert.pluginLabel', 'plugins.alert.intro', 'plugins.alert.warning', 'plugins.alert.reject', 'plugins.settingsHeader', 'plugins.settingsDescDefault', 'plugins.cancel', 'plugins.saveSettings']) {
    assert.ok(html.includes(`data-i18n="${key}"`), key);
    for (const lang of ['tr', 'en', 'hu', 'ru']) assert.ok(dict[lang][key], `${lang}:${key}`);
  }
  assert.ok(html.includes('<strong id="plugin-alert-name"'), 'eklenti adı alanı korunur');
  const hu = translator('hu');
  assert.equal(hu('plugins.alert.approveIn', { s: 15 }), 'Jóváhagyás (15 mp)');
  assert.equal(translator('en')('plugins.deleteConfirm', { name: 'Visualizer' }), 'Delete the "Visualizer" plugin?');
});
