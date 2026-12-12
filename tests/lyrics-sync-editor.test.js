const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');

const rootDir = path.join(__dirname, '..');



test('Arayüz: Dahili Şarkı Sözü Zamanlayıcı (LRC Stüdyo Editörü) DOM ve Butonları Tanımlıdır', () => {
  const html = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'index.html'), 'utf8');
  assert.ok(html.includes('id="lyrics-sync-editor-btn"'), 'lyrics-sync-editor-btn butonu view-lyrics başlığında bulunmalıdır');
  assert.ok(html.includes('id="lyrics-tools-editor-btn"'), 'lyrics-tools-editor-btn araç panelinde bulunmalıdır');

  const css = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'features.css'), 'utf8');
  assert.ok(css.includes('.lrc-editor-modal'), 'LRC editör modal sınıfı tanımlı olmalıdır');
  assert.ok(css.includes('.lrc-stamp-btn'), 'Canlı zamanlama damgalama butonu sınıfı tanımlı olmalıdır');
  assert.ok(css.includes('.lrc-tap-preview-stage'), 'Canlı sahne önizleme stili tanımlı olmalıdır');
  assert.ok(css.includes('.lrc-row-item'), 'Satır ince ayar tablo stili tanımlı olmalıdır');

  const js = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'lyrics-editor.js'), 'utf8');
  assert.ok(js.includes('lyrics-sync-editor-modal'), 'Modal id tanımlı olmalıdır');
  assert.ok(js.includes('stampCurrentLine'), 'Canlı damgalama fonksiyonu tanımlı olmalıdır');
  assert.ok(js.includes('window.__neptuneOpenLyricsEditor'), 'Global açma köprüsü tanımlı olmalıdır');
  assert.ok(js.includes('saveToLibrary'), 'Kütüphaneye kaydetme fonksiyonu tanımlı olmalıdır');
  assert.ok(js.includes('exportToLrcFile'), 'LRC dosyası olarak dışa aktarma fonksiyonu tanımlı olmalıdır');
  assert.ok(js.includes('document.addEventListener(\'click\''), 'Tekil olay delegasyonu tanımlı olmalıdır');
  assert.ok(!js.includes('setInterval(setupDomButtons'), 'Olay dinleyici sızıntısına yol açan setInterval kaldırılmış olmalıdır');
  assert.ok(js.includes('isOpening'), 'Açılış kilitlenme koruması (re-entrancy guard) bulunmalıdır');
});

