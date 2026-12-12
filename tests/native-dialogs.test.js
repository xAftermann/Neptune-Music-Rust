const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const assets = path.join(__dirname, '..', 'dist', 'renderer', 'assets');
const scripts = fs.readdirSync(assets).filter((f) => f.endsWith('.js'));

// Yerel prompt/confirm, Windows'un "tauri.localhost diyor ki" başlıklı kutusunu açar ve
// uygulamanın temasıyla uyuşmaz. Hepsi uygulamanın kendi penceresinden geçmelidir.
test('Arayüz betikleri yerel prompt veya confirm kutusu açmaz', () => {
  const offenders = [];
  for (const file of scripts) {
    const lines = fs.readFileSync(path.join(assets, file), 'utf8').split('\n');
    lines.forEach((line, i) => {
      const code = line.replace(/window\.confirm\)/g, '');
      if (/(^|[^.\w])(prompt|confirm)\(/.test(code)) offenders.push(`${file}:${i + 1}`);
    });
  }
  assert.deepEqual(offenders, []);
});

test('Uygulamanın onay penceresi küresel olarak sunulur', () => {
  const main = fs.readFileSync(path.join(assets, 'main-BO-Tg4de.js'), 'utf8');
  assert.match(main, /window\.__neptuneConfirm = \(e\) => Ur\(/);
});
