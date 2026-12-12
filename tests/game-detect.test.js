'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const rootDir = path.join(__dirname, '..');
const read = (...parts) => fs.readFileSync(path.join(rootDir, ...parts), 'utf8');

function load({ gameModeEnabled = false } = {}) {
  const classes = new Set();
  const saved = [];
  const toasts = [];
  let onGame = null;
  const toggle = { checked: false, addEventListener() {} };
  const video = { paused: false, pause() { this.paused = true; }, play() { this.paused = false; return Promise.resolve(); } };
  const window = {
    showToast: (text) => toasts.push(text),
    dispatchEvent: () => {},
    neptune: {
      getSettings: async () => ({ gameModeEnabled }),
      setSettings: (patch) => saved.push(patch),
      onGameDetected: (cb) => { onGame = cb; }
    }
  };
  const document = {
    readyState: 'complete',
    body: { classList: { add: (c) => classes.add(c), remove: (c) => classes.delete(c) }, appendChild() {} },
    getElementById: (id) => (id === 'game-mode-toggle' ? toggle : id === 'bg-video' ? video : null)
  };
  vm.runInNewContext(read('dist', 'renderer', 'assets', 'game-mode.js'), {
    window, document, setTimeout, console,
    CustomEvent: class { constructor(type, init) { this.type = type; this.detail = init?.detail; } }
  });
  return { window, classes, saved, toasts, video, game: (data) => onGame(data) };
}

test('algılanan oyun Oyun Modunu ayarı değiştirmeden ve bildirim göstermeden açıp kapatır', async () => {
  const env = load();
  await new Promise((r) => setTimeout(r, 5));
  env.game({ active: true, reason: 'fullscreen', exe: 'cs2.exe' });
  assert.equal(env.classes.has('game-mode-active'), true);
  assert.equal(env.video.paused, true);
  env.game({ active: false });
  assert.equal(env.classes.has('game-mode-active'), false);
  assert.equal(env.video.paused, false);
  assert.deepEqual(env.saved, []);
  assert.deepEqual(env.toasts, []);
});

test('elle açılan Oyun Modu oyun bitince kapanmaz', async () => {
  const env = load({ gameModeEnabled: true });
  await new Promise((r) => setTimeout(r, 5));
  assert.equal(env.classes.has('game-mode-active'), true);
  env.game({ active: true });
  env.game({ active: false });
  assert.equal(env.classes.has('game-mode-active'), true);
  assert.deepEqual({ ...env.window.__neptuneGameModeState() }, { active: true, manual: true, auto: false });
});

test('oyun sürerken elle kapatmak modu kapatmaz, oyun bitince kalkar', async () => {
  const env = load();
  await new Promise((r) => setTimeout(r, 5));
  env.window.__neptuneToggleGameMode();
  env.game({ active: true });
  env.window.__neptuneToggleGameMode();
  assert.equal(env.classes.has('game-mode-active'), true);
  assert.equal(env.saved.at(-1).gameModeEnabled, false);
  env.game({ active: false });
  assert.equal(env.classes.has('game-mode-active'), false);
});

test('köprü oyun olayını dinletir ve algılama örtüşme zamanlayıcısında çalışır', () => {
  assert.match(read('src-tauri', 'bridge', 'neptune-api.js'), /onGameDetected: \(callback\) => \{[\s\S]{0,120}'app:game-detected'/);
  const windows = read('src-tauri', 'src', 'windows.rs');
  assert.match(windows, /from_millis\(1200\)\)\.await;\s+crate::game_detect::evaluate\(\);/);
});
