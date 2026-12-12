'use strict';

// Ana sayfa araması: sonuçlar dinleme geçmişinin altında kalıp görünmez olmamalı.
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const path = require('path');

const assets = path.join(__dirname, '..', 'dist', 'renderer', 'assets');
const main = fs.readFileSync(path.join(assets, 'main-BO-Tg4de.js'), 'utf8');
const css = fs.readFileSync(path.join(assets, 'main-DjtVsxBe.css'), 'utf8');

function body(name) {
  const start = main.indexOf(`async function ${name}(`);
  assert.ok(start >= 0, `${name} bulunamadı`);
  const next = main.indexOf('\nasync function ', start + 1);
  const nextFn = main.indexOf('\nfunction ', start + 1);
  const end = Math.min(...[next, nextFn].filter((i) => i > 0));
  return main.slice(start, end);
}

test('arama başlayınca ana sayfa arama durumuna geçer ve başlığa kaydırılır', () => {
  const search = body('na');
  assert.match(search, /se\.classList\.add\(`is-searching`\)/);
  assert.match(search, /St\.scrollIntoView\(/);
  assert.match(search, /window\.neptune\.discoverSounds\(/);
});

test('arama temizlenince öneriler ve geçmiş geri gelir', () => {
  const reset = body('ea');
  assert.match(reset, /se\.classList\.remove\(`is-searching`\)/);
  assert.match(reset, /window\.neptune\.getRecommendations\(/);
});

test('arama sürerken geçmiş bölümü gizlenir', () => {
  assert.match(css, /#view-home\.is-searching #history-section\{display:none!important\}/);
  assert.match(main, /se = document\.getElementById\(`view-home`\)/);
});
