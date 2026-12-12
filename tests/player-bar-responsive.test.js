'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const css = fs.readFileSync(path.join(__dirname, '..', 'dist', 'renderer', 'assets', 'features.css'), 'utf8');
const block = css.slice(css.indexOf('Oynatıcı çubuğu dar pencerede taşmasın'));

test('oynatıcı çubuğu dar pencerelerde süsleri sırayla gizler ve düğmeleri ezmez', () => {
  assert.ok(block.length > 0, 'Duyarlı oynatıcı çubuğu kuralları bulunmalıdır');
  assert.match(block, /\.control-buttons > \*,[\s\S]*flex-shrink: 0/);
  const steps = [...block.matchAll(/@media \(max-width: (\d+)px\)/g)].map((m) => Number(m[1]));
  assert.ok(steps.length >= 3, 'En az üç genişlik eşiği olmalıdır');
  assert.deepEqual(steps, [...steps].sort((a, b) => b - a), 'Eşikler büyükten küçüğe sıralı olmalıdır');
  assert.ok(Math.min(...steps) >= 900, 'En küçük eşik pencerenin en küçük genişliğinin (900 px) altına inmemelidir');
});

test('pencerenin en küçük genişliği duyarlı kurallarla uyumludur', () => {
  const windows = fs.readFileSync(path.join(__dirname, '..', 'src-tauri', 'src', 'windows.rs'), 'utf8');
  assert.match(windows, /min_inner_size\(900\.0, 600\.0\)/);
});