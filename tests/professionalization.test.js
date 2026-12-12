const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');





test('ana arayüz görünür klavye odağı ve azaltılmış hareket tercihlerini destekler', () => {
  const html = fs.readFileSync(path.join(__dirname, '..', 'dist', 'renderer', 'index.html'), 'utf8');
  const css = fs.readFileSync(path.join(__dirname, '..', 'dist', 'renderer', 'assets', 'accessibility.css'), 'utf8');
  assert.match(html, /assets\/accessibility\.css/);
  assert.match(html, /aria-label="Pencereyi küçült"/);
  assert.match(css, /:focus-visible/);
  assert.match(css, /prefers-reduced-motion: reduce/);
});
