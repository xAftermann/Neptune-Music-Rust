const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const root = path.join(__dirname, '..');
const read = (...p) => fs.readFileSync(path.join(root, ...p), 'utf8');
const windows = read('src-tauri', 'src', 'windows.rs');
const lib = read('src-tauri', 'src', 'lib.rs');
const ipc = read('src-tauri', 'src', 'ipc.rs');
const api = read('src-tauri', 'bridge', 'neptune-api.js');
const indexHtml = read('dist', 'renderer', 'index.html');
const readyScript = read('dist', 'renderer', 'assets', 'window-ready.js');

function body(source, signature) {
  const start = source.indexOf(signature);
  assert.ok(start >= 0, `${signature} bulunamadı`);
  const open = source.indexOf('{', start);
  let depth = 0;
  for (let i = open; i < source.length; i += 1) {
    if (source[i] === '{') depth += 1;
    if (source[i] === '}') {
      depth -= 1;
      if (depth === 0) return source.slice(open, i + 1);
    }
  }
  throw new Error(`${signature} kapanmıyor`);
}

// Bilgisayar açılışında boş (çizilmemiş) bir pencere görünmesin: ana pencere gizli doğar ve yalnızca
// arayüz hazır olunca gösterilir.
test('Ana pencere gizli oluşturulur ve sayfa yüklenince doğrudan gösterilmez', () => {
  const create = body(windows, 'pub fn create_main_window');
  assert.match(create, /\.visible\(false\)/);
  const pageLoad = create.slice(create.indexOf('.on_page_load'), create.indexOf('if let (Some(x)'));
  assert.doesNotMatch(pageLoad, /\.show\(\)/);
  assert.match(pageLoad, /main_ready\(\)/);
});

test('Ana pencereyi yalnızca main_ready ve show_main gösterir', () => {
  const shows = [...windows.matchAll(/(\w+)\.show\(\)/g)].length;
  const ready = body(windows, 'pub fn main_ready');
  const show = body(windows, 'pub fn show_main');
  const mini = body(windows, 'pub fn create_mini_player');
  const counted = [ready, show, mini].reduce((sum, b) => sum + [...b.matchAll(/\.show\(\)/g)].length, 0);
  assert.equal(shows, counted, 'başka bir yerde pencere gösteriliyor');
});

test('Arayüz hazır olmadan gelen göster istekleri bekletilir', () => {
  const show = body(windows, 'pub fn show_main');
  assert.match(show.slice(0, 200), /MAIN_READY\.load/);
  assert.match(show, /SHOW_AFTER_READY\.store\(true/);
});

test('--hidden ile açılan pencere istek yoksa gösterilmez', () => {
  const ready = body(windows, 'pub fn main_ready');
  assert.match(ready, /START_HIDDEN\.load[\s\S]*&&\s*!requested[\s\S]*return;/);
  assert.match(lib, /"--hidden"/);
  assert.match(lib, /if !hidden_launch \{\s*windows::show_main\(\);/);
});

test('Arayüz sinyali yalnızca ana pencereden kabul edilir ve köprüde tanımlıdır', () => {
  assert.match(ipc, /"window:ready" => \{\s*if label == events::MAIN \{\s*windows::main_ready\(\);/);
  assert.match(api, /windowReady: \(\) => ipcRenderer\.send\('window:ready'\)/);
});

test('Sinyali gönderen betik index.html içinde yüklenir ve yedek zamanlayıcısı vardır', () => {
  assert.match(indexHtml, /<script defer src="\.\/assets\/window-ready\.js"><\/script>/);
  assert.match(readyScript, /window\.neptune\.windowReady\(\)/);
  assert.match(readyScript, /requestAnimationFrame/);
  assert.match(readyScript, /setTimeout\(send, \d+\)/);
});

test('Pencere ve arka plan WebView2 rengi uygulama temasıyla aynı siyahtır', () => {
  assert.match(windows, /\.visible\(false\)\.background_color\(tauri::webview::Color\(0, 0, 0, 255\)\)/);
  assert.match(windows, /SetDefaultBackgroundColor\(COREWEBVIEW2_COLOR \{ A: 255, R: 0, G: 0, B: 0 \}\)/);
});
