'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const rootDir = path.join(__dirname, '..');
const read = (...parts) => fs.readFileSync(path.join(rootDir, ...parts), 'utf8');

test('köprü uyku bayrağını olay dinleyicilerinden önce kurar', () => {
  const shim = read('src-tauri', 'bridge', 'ipc-shim.js');
  const flag = shim.indexOf('window.__neptuneWindowDormant = data.dormant');
  const loop = shim.indexOf('for (const listener of [...set])');
  assert.ok(flag > 0 && loop > flag, 'Bayrak dinleyiciler çağrılmadan önce ayarlanmalıdır');
});

test('simge durumunda animasyonlar GPU tasarrufu ayarı kapalı olsa da durur', () => {
  const stage = read('dist', 'renderer', 'assets', 'beat-stage.js');
  const dormant = stage.indexOf("if (window.__neptuneWindowDormant === true) return true;");
  const saver = stage.indexOf('if (window.__neptuneBackgroundGpuSaver === false) {');
  assert.ok(dormant > 0 && dormant < saver, 'Ritim sahnesi uyku denetimini ayardan önce yapmalıdır');

  const visualizer = read('dist', 'renderer', 'assets', 'audio-visualizer.js');
  assert.match(visualizer, /function startLoop\(\) \{\s+if \(!visualizerEnabled\) return;\s+if \(window\.__neptuneWindowDormant === true\) return;/);

  const ambient = read('dist', 'renderer', 'assets', 'ambient-animations.js');
  assert.ok(ambient.indexOf('__neptuneWindowDormant === true') < ambient.indexOf('__neptuneBackgroundGpuSaver === false'));
});

test('uyku WebView2 görünürlüğüne ve bellek seviyesine dokunmaz (tepside başlarken arayüzü donduruyordu)', () => {
  const windows = read('src-tauri', 'src', 'windows.rs');
  assert.doesNotMatch(windows, /SetIsVisible|SetMemoryUsageTargetLevel/);
  assert.match(windows, /fn trim_process_tree/);
});

test('seçili arka plan açılışta ve uyanınca yeniden uygulanır, şarkı videosuna dokunulmaz', () => {
  const main = read('dist', 'renderer', 'assets', 'main-BO-Tg4de.js');
  assert.match(main, /window\.__neptuneReapplyBackground = __reapplyBackground/);
  assert.match(main, /neptune:dormant[\s\S]{0,120}dormant === !1\) __reapplyBackground\(\)/);
  assert.match(main, /setTimeout\(__reapplyBackground, 1500\)/);
  assert.match(main, /c\.dataset\.trackVideo === `1`/);
  const track = read('dist', 'renderer', 'assets', 'track-video-background.js');
  assert.match(track, /backgroundVideo\.dataset\.trackVideo = on \? '1' : ''/);
  assert.equal((track.match(/markTrackVideo\(true\)/g) || []).length, 1);
  assert.equal((track.match(/markTrackVideo\(false\)/g) || []).length, 2);
});

test('uykuda sessiz dekor videoları durur, sesli videolara dokunulmaz ve uyanınca devam eder', () => {
  const source = read('dist', 'renderer', 'assets', 'gpu-saver.js');
  const listeners = {};
  class FakeVideo {
    constructor(muted) { this.muted = muted; this.paused = false; this.isConnected = true; }
    pause() { this.paused = true; }
    play() { this.paused = false; return Promise.resolve(); }
  }
  const decor = new FakeVideo(true);
  const loud = new FakeVideo(false);
  const classes = new Set();
  let onVisibility;
  const window = {
    neptune: { onVisibilityChanged: (cb) => { onVisibility = cb; }, onOcclusionChanged: () => {} },
    dispatchEvent: () => {}
  };
  const document = {
    readyState: 'loading',
    addEventListener: (type, fn) => { listeners[type] = fn; },
    querySelectorAll: () => [decor, loud],
    getElementById: () => null,
    body: { classList: { add: (c) => classes.add(c), remove: (c) => classes.delete(c) } }
  };
  vm.runInNewContext(source, { window, document, HTMLVideoElement: FakeVideo, CustomEvent: class { constructor(t, o) { this.type = t; this.detail = o?.detail; } } });

  onVisibility({ dormant: true });
  assert.equal(window.__neptuneWindowDormant, true);
  assert.equal(decor.paused, true, 'Dekor videosu durmalıdır');
  assert.equal(loud.paused, false, 'Sesli video durmamalıdır');
  assert.ok(classes.has('app-background-idle'));

  const late = new FakeVideo(true);
  listeners.play({ target: late });
  assert.equal(late.paused, true, 'Uykuda başlatılan dekor videosu hemen durmalıdır');

  onVisibility({ dormant: false });
  assert.equal(window.__neptuneWindowDormant, false);
  assert.equal(decor.paused, false, 'Uyanınca dekor videosu devam etmelidir');
  assert.equal(late.paused, false);
});
