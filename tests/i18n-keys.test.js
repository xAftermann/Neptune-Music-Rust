const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const renderer = path.join(__dirname, '..', 'dist', 'renderer');
const assets = path.join(renderer, 'assets');
const main = fs.readFileSync(path.join(assets, 'main-BO-Tg4de.js'), 'utf8');
const html = fs.readFileSync(path.join(renderer, 'index.html'), 'utf8');
const modules = fs.readdirSync(assets).filter((f) => f.endsWith('.js') && f !== 'main-BO-Tg4de.js').map((f) => fs.readFileSync(path.join(assets, f), 'utf8'));

function dictionaries() {
  const start = main.indexOf('var e = {');
  const end = main.indexOf('\n  detectSystemDefaultLang = ');
  assert.ok(start >= 0 && end > start, 'sözlük bloğu bulunamadı');
  const literal = main.slice(start + 'var e = '.length, end).trim().replace(/,$/, '');
  return vm.runInNewContext(`(${literal})`);
}

const keysIn = (src) => [
  ...[...src.matchAll(/\bn\(`([a-zA-Z][\w.]*)`/g)].map((m) => m[1]),
  ...[...src.matchAll(/__neptuneT\??\.?\(\s*[`'"]([a-zA-Z]\w*\.[\w.]+)[`'"]/g)].map((m) => m[1]),
  ...[...src.matchAll(/data-i18n(?:-placeholder|-title|-aria)?=\\?["']([a-zA-Z]\w*\.[\w.]+)/g)].map((m) => m[1]),
  ...[...src.matchAll(/setAttribute\(\s*'data-i18n(?:-placeholder|-title|-aria)?',\s*'([a-zA-Z]\w*\.[\w.]+)'/g)].map((m) => m[1]),
  // Modüllerdeki kısa çevirmenler: tShare('share.x'), tUp('update.x') gibi.
  ...[...src.matchAll(/\bt[A-Z]\w*\(\s*'([a-zA-Z]\w*\.[\w.]+)'/g)].map((m) => m[1]),
];

// Sözlükte olmayan anahtar arayüzde "lyrics.noLyrics" gibi ham metin olarak görünür.
test('Arayüzün kullandığı her çeviri anahtarı dört dilde de vardır', () => {
  const dict = dictionaries();
  assert.deepEqual(Object.keys(dict).sort(), ['en', 'hu', 'ru', 'tr']);
  const used = new Set([
    ...[...main.matchAll(/\bn\(`([a-zA-Z][\w.]*)`/g)].map((m) => m[1]),
    ...[...html.matchAll(/data-i18n(?:-placeholder|-title|-aria)?="([^"]+)"/g)].map((m) => m[1]),
    ...keysIn(main),
    ...modules.flatMap(keysIn),
  ]);
  assert.ok(used.size > 300);
  const missing = [];
  for (const lang of Object.keys(dict)) {
    for (const key of used) if (!(key in dict[lang])) missing.push(`${lang}:${key}`);
  }
  assert.deepEqual(missing.sort(), []);
});

test('Ekran okuyucu etiketleri de dil değişince çevrilir', () => {
  assert.match(main, /querySelectorAll\(`\[data-i18n-aria\]`\)/);
  assert.match(html, /id="titlebar-close"[^>]*data-i18n-aria="ui\.closeAppAria"/);
});

test('Kurulum sihirbazı her dilde aynı metin anahtarlarına sahiptir ve Türkçe karakterleri doğru yazar', () => {
  const src = fs.readFileSync(path.join(assets, 'onboarding-wizard.js'), 'utf8');
  const start = src.indexOf('const TEXTS = ');
  const end = src.indexOf('\n  };\n', start);
  const texts = vm.runInNewContext(`(${src.slice(start + 'const TEXTS = '.length, end + 4)})`);
  const base = Object.keys(texts.tr).sort();
  for (const lang of ['en', 'hu', 'ru']) assert.deepEqual(Object.keys(texts[lang]).sort(), base, lang);
  // Eski sürümdeki gibi "Secimi", "sarki", "Studyov" yazımları geri gelmesin.
  assert.doesNotMatch(Object.values(texts.tr).join(' '), /\b(Secimi|sarki|Studyov|Kutuphane|Islemci|Onerilen)\b/);
});

test('Beta Merkezi her dilde aynı metinlere sahiptir ve tablo dışında Türkçe metin kalmaz', () => {
  const src = fs.readFileSync(path.join(assets, 'beta-center.js'), 'utf8');
  const start = src.indexOf('const BETA_TEXTS = ');
  const end = src.indexOf('\n  };\n', start);
  const texts = vm.runInNewContext(`(${src.slice(start + 'const BETA_TEXTS = '.length, end + 4)})`);
  const base = Object.keys(texts.tr).sort();
  for (const lang of ['en', 'hu', 'ru']) assert.deepEqual(Object.keys(texts[lang]).sort(), base, lang);
  const used = [...src.matchAll(/\bB\('([\w.]*\w)'/g), ...src.matchAll(/data-beta="([\w.]+)"/g)].map((m) => m[1]);
  assert.ok(used.length > 20);
  for (const key of used) assert.ok(key in texts.tr, key);
  const outside = src.slice(0, start) + src.slice(src.indexOf('const LOCALES'));
  const turkish = outside.split('\n').filter((line) => /[ğüşıöçĞÜŞİÖÇ]/.test(line.replace(/\/\/.*$/, '')) && !/console\.error|'Beta Merkezi'/.test(line));
  assert.deepEqual(turkish, []);
});

test('LRC Stüdyo her dilde aynı metinlere sahiptir ve tablo dışında Türkçe metin kalmaz', () => {
  const src = fs.readFileSync(path.join(assets, 'lyrics-editor.js'), 'utf8');
  const start = src.indexOf('const LRC_TEXTS = ');
  const end = src.indexOf('\n  };\n', start);
  const texts = vm.runInNewContext(`(${src.slice(start + 'const LRC_TEXTS = '.length, end + 4)})`);
  const base = Object.keys(texts.tr).sort();
  for (const lang of ['en', 'hu', 'ru']) assert.deepEqual(Object.keys(texts[lang]).sort(), base, lang);
  const used = [...src.matchAll(/\bL\('(\w+)'/g), ...src.matchAll(/data-lrc(?:-html|-title|-ph)?="(\w+)"/g)].map((m) => m[1]);
  assert.ok(used.length > 50);
  for (const key of used) assert.ok(key in texts.tr, key);
  const outside = src.slice(0, start) + src.slice(src.indexOf('const lrcLang'));
  const turkish = outside.split('\n').filter((line) => /[ğüşıöçĞÜŞİÖÇ]/.test(line.replace(/\/\/.*$/, '')) && !/console\./.test(line));
  assert.deepEqual(turkish, []);
});
