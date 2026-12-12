'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const read = (...parts) => fs.readFileSync(path.join(__dirname, '..', ...parts), 'utf8');

// WebView2'nin yerel sürükleme alanı desteği üst çubuğu yaklaşık 32 şeffaf alt pencereye bölüyordu; bunlar
// tarayıcı penceresini saniyede yüzlerce kez yeniden boyatıp küçült/büyüt komutlarını geciktiriyordu.
test('WebView2 yerel sürükleme alanları her pencerede kapatılır', () => {
  const windows = read('src-tauri', 'src', 'windows.rs');
  assert.match(windows, /SetIsNonClientRegionSupportEnabled\(false\)/);
  const guard = windows.slice(windows.indexOf('pub fn attach_crash_guard'), windows.indexOf('pub fn open_external'));
  assert.match(guard, /disable_native_drag_regions\(&core\);/);
});

function loadDragHandler() {
  const shim = read('src-tauri', 'bridge', 'ipc-shim.js');
  const start = shim.indexOf('function regionOf(target)');
  const end = shim.indexOf('// Yeni pencere isteklerini');
  const sent = [];
  let onMouseDown = null;
  let now = 1000;
  const window = { addEventListener: (type, fn) => { if (type === 'mousedown') onMouseDown = fn; } };
  const getComputedStyle = (el) => ({ webkitAppRegion: el.region || '', getPropertyValue: () => '' });
  new Function('window', 'getComputedStyle', 'performance', 'rawIpcRenderer', shim.slice(start, end))(
    window, getComputedStyle, { now: () => now }, { send: (channel) => sent.push(channel) }
  );
  const bar = { nodeType: 1, region: 'drag', parentElement: null, closest: () => null };
  const button = { nodeType: 1, region: '', parentElement: bar, closest: (sel) => (sel.includes('button') ? button : null) };
  const press = (target, { detail = 1, x = 100, y = 10, after = 0 } = {}) => {
    now += after;
    let prevented = false;
    onMouseDown({ button: 0, detail, screenX: x, screenY: y, target, preventDefault: () => { prevented = true; } });
    return prevented;
  };
  return { sent, press, bar, button };
}

test('sürükleme alanında tek tıklama sürüklemeyi başlatır, düğmeye dokunulmaz', () => {
  const env = loadDragHandler();
  assert.equal(env.press(env.bar), true);
  assert.deepEqual(env.sent, ['window:startDragging']);
  assert.equal(env.press(env.button, { after: 2000 }), false);
  assert.deepEqual(env.sent, ['window:startDragging']);
});

test('çift tıklama tıklama sayısı gelmese de zamandan ve konumdan anlaşılıp pencereyi büyütür', () => {
  const env = loadDragHandler();
  env.press(env.bar);
  env.press(env.bar, { after: 180, x: 102 });
  assert.deepEqual(env.sent, ['window:startDragging', 'window:maximizeToggle']);
  // Üçüncü tıklama yeni bir çift tıklama başlatmaz.
  env.press(env.bar, { after: 150 });
  assert.equal(env.sent.at(-1), 'window:startDragging');
});

test('geç gelen ya da uzaktaki ikinci tıklama çift tıklama sayılmaz; tarayıcının sayısı yine geçerlidir', () => {
  const env = loadDragHandler();
  env.press(env.bar);
  env.press(env.bar, { after: 700 });
  env.press(env.bar, { after: 100, x: 160 });
  assert.deepEqual(env.sent, ['window:startDragging', 'window:startDragging', 'window:startDragging']);
  env.press(env.bar, { after: 2000, detail: 2 });
  assert.equal(env.sent.at(-1), 'window:maximizeToggle');
});
