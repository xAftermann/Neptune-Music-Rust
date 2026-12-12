const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('node:path');
const fs = require('node:fs');

const rootDir = path.join(__dirname, '..');

test('Updater & Backup UI: index.html ve main-BO-Tg4de.js icinde tam yedekleme ve guncelleme tanimlidir', () => {
  const html = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'index.html'), 'utf8');
  assert.ok(html.includes('id="backup-export-btn"'), 'Tam yedek alma butonu mevcuttur');
  assert.ok(html.includes('id="backup-import-btn"'), 'Tek tikla geri yukleme butonu mevcuttur');
  assert.ok(html.includes('id="check-update-btn"'), 'Guncelleme kontrol butonu mevcuttur');
  assert.ok(html.includes('id="auto-update-check-toggle"'), 'Otomatik kontrol secenegi mevcuttur');
  assert.ok(html.includes('id="auto-update-download-toggle"'), 'Otomatik indirme secenegi mevcuttur');
  assert.ok(html.includes('auto-updater-ui.js'), 'auto-updater-ui.js script etiketi mevcuttur');

  const mainJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'main-BO-Tg4de.js'), 'utf8');
  assert.ok(mainJs.includes('settings.update.title'), 'Guncelleme basligi 4 dilde tanimlidir');
  assert.ok(mainJs.includes('settings.update.checkButton'), 'Guncelleme kontrol butonu tanimlidir');
});
