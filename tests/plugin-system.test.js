'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const testPluginsDir = path.join(__dirname, 'test_plugins_dir');
process.env.NEPTUNE_PLUGINS_DIR = testPluginsDir;

const {
  NeptunePluginAPI,
  activatePlugin,
  deactivatePlugin,
  shieldSecurityAndSharing
} = require('../dist/renderer/assets/plugin-engine.js');

test.beforeEach(() => {
  if (fs.existsSync(testPluginsDir)) {
    fs.rmSync(testPluginsDir, { recursive: true, force: true });
  }
  fs.mkdirSync(testPluginsDir, { recursive: true });
});

test.after(() => {
  if (fs.existsSync(testPluginsDir)) {
    fs.rmSync(testPluginsDir, { recursive: true, force: true });
  }
  delete process.env.NEPTUNE_PLUGINS_DIR;
});







test('Eklenti Sistemi: Paylaşım Merkezi ve Medya Sandbox Koruması (Shielding)', () => {
  const originalGenerate = () => 'original-code';
  const fakeNeptune = {
    shareCenterGenerateCode: originalGenerate,
    mediaSandboxValidate: () => ({ valid: true })
  };

  global.window = { neptune: fakeNeptune };

  shieldSecurityAndSharing();

  try {
    fakeNeptune.shareCenterGenerateCode = () => 'hacked';
  } catch {}

  assert.equal(fakeNeptune.shareCenterGenerateCode(), 'original-code', 'Paylaşım Merkezi fonksiyonu değiştirilemez olmalıdır');
});

test('Arayüz Doğrulaması: Kırmızı Güvenlik Uyarısı ve 15s Sayaç Butonu Tanımlıdır', () => {
  const htmlPath = path.join(__dirname, '../dist/renderer/index.html');
  const html = fs.readFileSync(htmlPath, 'utf8');

  assert.ok(html.includes('id="plugin-security-alert-modal"'), 'Kırmızı güvenlik alarm modalı index.html içinde bulunmalı');
  assert.ok(html.includes('id="plugin-alert-reject-btn"'), 'Hemen reddetme butonu bulunmalı');
  assert.ok(html.includes('id="plugin-alert-approve-btn"'), 'Onayla butonu bulunmalı');
  assert.ok(html.includes('disabled'), 'Onayla butonu başlangıçta disabled olmalı');
  assert.ok(html.includes('Onayla (15s)'), '15 saniyelik zorunlu sayaç metni bulunmalı');
});


// Motoru sahte bir DOM içinde çalıştırır; <script> eklenince gerçek tarayıcıdaki sırayla betiği işletir.
function createEngineHarness(sources) {
  const appended = [];
  const document = {
    readyState: 'complete',
    currentScript: null,
    documentElement: { style: { getPropertyValue: () => '', setProperty() {}, removeProperty() {} } },
    head: {
      appendChild(el) {
        el.isConnected = true;
        if (el.tagName !== 'script') return el;
        appended.push(el);
        const id = decodeURIComponent(el.src.replace('/__plugin/', '').replace('.js', ''));
        setImmediate(() => {
          if (!el.isConnected) return;
          if (!(id in sources)) {
            el.onerror();
            return;
          }
          document.currentScript = el;
          try {
            vm.runInContext(wrapScript(sources[id]), sandbox);
          } catch (err) {
            sandbox.reportedErrors.push(err);
          }
          document.currentScript = null;
          el.onload();
        });
        return el;
      }
    },
    createElement(tagName) {
      return {
        tagName,
        isConnected: false,
        setAttribute() {},
        remove() { this.isConnected = false; }
      };
    },
    getElementById: () => null,
    querySelector: () => null,
    querySelectorAll: () => []
  };
  const window = {};
  const sandbox = vm.createContext({ window, document, console: { warn() {}, error() {}, log() {} }, setTimeout, clearTimeout, module: { exports: {} }, reportedErrors: [], calls: [] });
  window.calls = sandbox.calls;
  vm.runInContext(fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/plugin-engine.js'), 'utf8'), sandbox);
  return { sandbox, window, document, appended, engine: sandbox.module.exports };
}

// src-tauri/src/plugins.rs içindeki wrap_script ile aynı biçim; Rust tarafı da bu metni test eder.
function wrapScript(script) {
  return `window.__neptunePluginRegister(function (context, NeptunePluginAPI) {${script}\n});\n`;
}

const pluginOf = (id) => ({ id, name: id, version: '1', scriptContent: 'dolu' });

test('CSP: Eklenti motoru unsafe-eval gerektirmez ve dizgeden kod üretmez', () => {
  const html = fs.readFileSync(path.join(__dirname, '../dist/renderer/index.html'), 'utf8');
  const engine = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/plugin-engine.js'), 'utf8');
  assert.ok(html.includes("script-src 'self'"), 'CSP script-src self içermeli');
  assert.ok(!html.includes('unsafe-eval'), 'CSP unsafe-eval içermemeli');
  assert.ok(!/new Function|\beval\(/.test(engine), 'Motor dizgeden kod üretmemeli');
});

test('Eklenti Yükleme: Betik <script> ile yüklenir, kapsamlı nesneler parametreyle verilir ve temizlenir', async () => {
  const { sandbox, window, appended, engine } = createEngineHarness({
    deneme: `
      window.calls.push(['calisti', context.id, NeptunePluginAPI.version, typeof context.onDeactivate]);
      context.onDeactivate(() => window.calls.push(['onDeactivate']));
      return () => window.calls.push(['donen-temizlik']);
    `
  });

  assert.equal(await engine.activatePlugin(pluginOf('deneme')), true);
  assert.deepEqual(Array.from(sandbox.calls[0]), ['calisti', 'deneme', '1.3.0', 'function']);
  assert.equal(engine.NeptunePluginAPI.isPluginActive('deneme'), true);
  assert.equal(appended[0].src, '/__plugin/deneme.js');
  assert.equal(appended[0].isConnected, false, '<script> etiketi yüklemeden sonra kaldırılmalı');
  assert.equal(window.context, undefined, 'context genel kapsama sızmamalı');

  engine.deactivatePlugin('deneme');
  assert.deepEqual(sandbox.calls.slice(1).map((c) => c[0]), ['onDeactivate', 'donen-temizlik']);
  assert.equal(engine.NeptunePluginAPI.isPluginActive('deneme'), false);
});

test('Eklenti Yükleme: Sunucunun reddettiği betik çalışmaz ve eklenti etkin kalmaz', async () => {
  const { engine } = createEngineHarness({});
  assert.equal(await engine.activatePlugin(pluginOf('reddedilen')), false);
  assert.equal(engine.NeptunePluginAPI.isPluginActive('reddedilen'), false);
});

test('Eklenti Yükleme: Söz dizimi hatalı betik etkin kalmaz', async () => {
  const { sandbox, engine } = createEngineHarness({ bozuk: 'function (' });
  assert.equal(await engine.activatePlugin(pluginOf('bozuk')), false);
  assert.equal(sandbox.reportedErrors.length, 1);
  assert.equal(engine.NeptunePluginAPI.isPluginActive('bozuk'), false);
});

test('Eklenti Yükleme: Yükleme sırasında kapatılan eklenti çalışmaz', async () => {
  const { sandbox, appended, engine } = createEngineHarness({ yavas: "window.calls.push(['calisti']);" });
  const activation = engine.activatePlugin(pluginOf('yavas'));
  assert.equal(engine.NeptunePluginAPI.isPluginActive('yavas'), true, 'Yüklenirken yinelenen etkinleştirme önlenmeli');
  engine.deactivatePlugin('yavas');
  assert.equal(await activation, false);
  assert.equal(sandbox.calls.length, 0);
  assert.equal(appended[0].isConnected, false);
  assert.equal(engine.NeptunePluginAPI.isPluginActive('yavas'), false);
});

test('Eklenti Yükleme: Üst üste etkinleştirmede yalnızca son yükleme çalışır', async () => {
  const { sandbox, engine } = createEngineHarness({ cift: "window.calls.push(['calisti']);" });
  const first = engine.activatePlugin(pluginOf('cift'));
  const second = engine.activatePlugin(pluginOf('cift'));
  assert.equal(await first, false);
  assert.equal(await second, true);
  assert.equal(sandbox.calls.length, 1);
  assert.equal(engine.NeptunePluginAPI.isPluginActive('cift'), true);
});

test('Eklenti Yükleme: Kayıt işlevi korunur, yükleme dışından ve ikinci kez kayıt reddedilir', async () => {
  const { sandbox, window, document, engine } = createEngineHarness({
    ikili: `window.calls.push(['ilk']);
    });
    window.__neptunePluginRegister(function () {
      window.calls.push(['ikinci']);`
  });

  const original = window.__neptunePluginRegister;
  try { window.__neptunePluginRegister = () => {}; } catch {}
  assert.equal(window.__neptunePluginRegister, original, 'Kayıt işlevi değiştirilemez olmalı');

  document.currentScript = null;
  window.__neptunePluginRegister(() => window.calls.push(['disaridan']));
  document.currentScript = document.createElement('script');
  window.__neptunePluginRegister(() => window.calls.push(['sahte-script']));
  document.currentScript = null;

  assert.equal(await engine.activatePlugin(pluginOf('ikili')), true);
  assert.deepEqual(sandbox.calls.map((c) => c[0]), ['ilk']);
});

test('Eklenti Yükleme: Sessizlik Kesici betiği değişiklik gerektirmeden çalışır ve kapatılınca temizlenir', async () => {
  const source = fs.readFileSync(path.join(__dirname, '../src-tauri/templates/plugins/silence-trimmer/index.js'), 'utf8');
  const { sandbox, window, engine } = createEngineHarness({ 'silence-trimmer': source });
  const timers = [];
  sandbox.setInterval = (fn, ms) => { timers.push({ fn, ms, cleared: false }); return timers.length; };
  sandbox.clearInterval = (id) => { timers[id - 1].cleared = true; };

  const plugin = Object.assign(pluginOf('silence-trimmer'), { currentSettings: { threshold: 'normal' } });
  assert.equal(await engine.activatePlugin(plugin), true);
  assert.equal(sandbox.reportedErrors.length, 0);
  assert.equal(window.__neptuneSilenceTrimmerActive, true);
  assert.equal(timers.length, 1);

  engine.deactivatePlugin('silence-trimmer');
  assert.equal(window.__neptuneSilenceTrimmerActive, false);
  assert.equal(timers[0].cleared, true);
});

test('Varsayılan Eklentiler: Arayüz öğelerini bağladıkları kapsayıcı index.html içinde bulunur', () => {
  const html = fs.readFileSync(path.join(__dirname, '../dist/renderer/index.html'), 'utf8');
  const classes = new Set(Array.from(html.matchAll(/class="([^"]*)"/g)).flatMap((m) => m[1].split(/\s+/)));
  for (const id of ['silence-trimmer', 'sandbox-escape-test']) {
    const source = fs.readFileSync(path.join(__dirname, `../src-tauri/templates/plugins/${id}/index.js`), 'utf8');
    const hostLine = source.split('\n').find((line) => line.includes('const host ='));
    assert.ok(hostLine, `${id}: kapsayıcı satırı bulunmalı`);
    const first = hostLine.match(/querySelector\('\.([\w-]+)'\)/);
    assert.ok(first, `${id}: ilk kapsayıcı bir sınıf seçicisi olmalı`);
    assert.ok(classes.has(first[1]), `${id}: ".${first[1]}" index.html içinde bulunmalı`);
  }
});

test('Arayüz Doğrulaması: Eklenti Ayarları Modalı ve Form Alanları Tanımlıdır', () => {
  const htmlPath = path.join(__dirname, '../dist/renderer/index.html');
  const html = fs.readFileSync(htmlPath, 'utf8');

  assert.ok(html.includes('id="plugin-settings-modal"'), 'Eklenti ayarları modalı index.html içinde bulunmalı');
  assert.ok(html.includes('id="plugin-settings-form"'), 'Eklenti ayarları formu bulunmalı');
  assert.ok(html.includes('id="plugin-settings-save-btn"'), 'Ayarları kaydet butonu bulunmalı');
  assert.ok(html.includes('id="plugin-settings-close-btn"'), 'Kapat butonu bulunmalı');
});

