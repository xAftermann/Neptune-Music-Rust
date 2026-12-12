'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');
const vm = require('node:vm');





test('Mini Medya Sandbox: preload.js ve index.html istemci entegrasyonu mevcuttur', () => {
  const preloadPath = path.join(__dirname, '../src-tauri/bridge/neptune-api.js');
  const preloadSrc = fs.readFileSync(preloadPath, 'utf8');

  assert.ok(preloadSrc.includes("mediaSandboxValidate:"), 'preload mediaSandboxValidate köprüsü olmalı');
  assert.ok(preloadSrc.includes("mediaSandboxGetMetrics:"), 'preload mediaSandboxGetMetrics köprüsü olmalı');

  const htmlPath = path.join(__dirname, '../dist/renderer/index.html');
  const htmlSrc = fs.readFileSync(htmlPath, 'utf8');

  assert.ok(htmlSrc.includes('mini-media-sandbox.js'), 'index.html mini-media-sandbox.js scriptini yüklemeli');
  assert.ok(htmlSrc.includes('id="media-sandbox-status-card"'), 'index.html durum kartını içermeli');
  assert.ok(htmlSrc.includes('id="sandbox-badge-status"'), 'index.html sandbox rozetini içermeli');
});

test('Mini Medya Sandbox: client-side mini-media-sandbox.js tampon havuzu ve doğrulama mantığı çalışır', () => {
  const clientPath = path.join(__dirname, '../dist/renderer/assets/mini-media-sandbox.js');
  assert.ok(fs.existsSync(clientPath), 'mini-media-sandbox.js dosyası mevcut olmalı');

  const clientSrc = fs.readFileSync(clientPath, 'utf8');

  // VM bağlamında istemci sandbox motorunu test et
  const fakeWindow = {
    addEventListener: () => {},
    dispatchEvent: () => {},
    document: {
      readyState: 'complete',
      addEventListener: () => {},
      getElementById: () => null,
      querySelectorAll: () => [],
      body: { classList: { contains: () => false } }
    },
    URL: {
      createObjectURL: () => 'blob:mock',
      revokeObjectURL: () => {}
    },
    MutationObserver: class {
      observe() {}
    },
    setInterval: () => 1
  };
  fakeWindow.window = fakeWindow;

  const sandboxContext = vm.createContext({
    window: fakeWindow,
    document: fakeWindow.document,
    URL: fakeWindow.URL,
    MutationObserver: fakeWindow.MutationObserver,
    Node: { ELEMENT_NODE: 1 },
    Float32Array,
    Uint8Array,
    CustomEvent: class {},
    console,
    setInterval: () => 1
  });

  vm.runInContext(clientSrc, sandboxContext);

  const api = fakeWindow.__neptuneMiniMediaSandbox;
  assert.ok(api, '__neptuneMiniMediaSandbox pencereye tanımlanmalı');
  assert.equal(api.enabled, true);

  // Buffer pool testi (sıfır GC)
  const buf1 = api.acquireBuffer(64, 'Uint8Array');
  assert.equal(buf1.length, 64);
  api.releaseBuffer(buf1, 'Uint8Array');
  const buf2 = api.acquireBuffer(64, 'Uint8Array');
  assert.equal(buf2, buf1, 'Tampon yeniden kullanılmalı, yeni tahsisat yapılmamalı');

  // İstemci doğrulama testi
  const safeRes = api.validateUrl('assets/background.mp4');
  assert.equal(safeRes.valid, true);

  const badRes = api.validateUrl('javascript:alert(1)');
  assert.equal(badRes.valid, false);

  const metrics = api.getMetrics();
  assert.ok(metrics.validations.total >= 2);
  assert.ok(metrics.validations.allowed >= 1);
  assert.ok(metrics.validations.blocked >= 1);
  assert.ok(metrics.poolStats.buffersReused >= 1);
});

test('Renderer: Pencere başlık çubuğu ve kontrol butonları (kapat/boyutlandır) tüm kategorilerde daima görünür kalır', () => {
  const mainBundlePath = path.join(__dirname, '../dist/renderer/assets/main-BO-Tg4de.js');
  const mainBundleSrc = fs.readFileSync(mainBundlePath, 'utf8');

  // oe.hidden kontrolü: eski bozuk kodda settings/lyrics/identify/toolkit/share için oe.hidden true yapılıyordu
  assert.ok(!mainBundleSrc.includes('oe.hidden = t === `settings`'), 'oe.hidden hiçbir kategoride gizlenmemeli');
  assert.ok(mainBundleSrc.includes('(oe.hidden = false)'), 'oe.hidden her görünümde false olarak sabitlenmeli');

  // index.html kontrolleri
  const htmlPath = path.join(__dirname, '../dist/renderer/index.html');
  const htmlSrc = fs.readFileSync(htmlPath, 'utf8');
  assert.ok(htmlSrc.includes('id="titlebar-min"'), 'Küçültme butonu bulunmalı');
  assert.ok(htmlSrc.includes('id="titlebar-max"'), 'Büyütme/boyutlandırma butonu bulunmalı');
  assert.ok(htmlSrc.includes('id="titlebar-close"'), 'Kapatma butonu bulunmalı');
  assert.ok(htmlSrc.includes('class="topbar-drag"'), 'Pencere taşıma/sürükleme alanı bulunmalı');
});

