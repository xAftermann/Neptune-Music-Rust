const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const css = fs.readFileSync(path.join(__dirname, '..', 'dist', 'renderer', 'assets', 'features.css'), 'utf8');

test('FX ve A-B düğmeleri 8D ile aynı yazı boyunu kullanır', () => {
  const rule = css.match(/\.player-bar \.audio-fx-btn,\s*\.player-bar #ab-loop-btn\s*\{([^}]*)\}/);
  assert.ok(rule, 'ortak kural bulunamadı');
  assert.match(rule[1], /font-size:\s*11px\s*!important/);
  assert.match(rule[1], /height:\s*27px/);
});

test('Dar pencerede A-B düğmesini gizleyen kural ortak kuraldan sonra gelir', () => {
  const shared = css.indexOf('.player-bar #ab-loop-btn {');
  const hide = css.search(/@media \(max-width: 1060px\)\s*\{\s*\.player-bar #ab-loop-btn/);
  assert.ok(shared > 0 && hide > shared);
});
