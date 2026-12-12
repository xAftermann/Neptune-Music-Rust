const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const assets = path.join(__dirname, '..', 'dist', 'renderer', 'assets');
const source = fs.readFileSync(path.join(assets, 'auto-updater-ui.js'), 'utf8');

// Arayüz metinleri ana sözlükten gelir; testte gerçek Türkçe sözlükle çeviri yapılır.
const tr = (() => {
  const main = fs.readFileSync(path.join(assets, 'main-BO-Tg4de.js'), 'utf8');
  const start = main.indexOf('var e = {');
  const end = main.indexOf('\n  detectSystemDefaultLang = ');
  return vm.runInNewContext('(' + main.slice(start + 'var e = '.length, end).trim().replace(/,$/, '') + ')').tr;
})();
const translate = (key, vars) => Object.entries(vars || {}).reduce((text, [k, v]) => text.split('{' + k + '}').join(v), tr[key] ?? key);

function element() {
  const listeners = {};
  return {
    checked: false, hidden: true, disabled: false, textContent: '', style: {},
    addEventListener: (type, fn) => { listeners[type] = fn; },
    fire: (type) => listeners[type]?.()
  };
}

function load(neptune) {
  const elements = {
    'auto-update-check-toggle': element(),
    'auto-update-download-toggle': element(),
    'check-update-btn': element(),
    'install-update-btn': element(),
    'update-status-box': element()
  };
  const window = { neptune, console, __neptuneT: translate };
  const document = { readyState: 'complete', getElementById: (id) => elements[id] || null, addEventListener() {} };
  vm.runInNewContext(source, { window, document, console, Promise });
  return { window, elements };
}

const flush = () => new Promise((resolve) => setImmediate(resolve));

test('Güncelleme anahtarları setSettings ile kaydedilir', async () => {
  const saved = [];
  const { elements } = load({
    checkForUpdates: async () => ({}),
    getSettings: async () => ({ autoUpdateCheck: false, autoUpdateDownload: true }),
    setSettings: async (patch) => { saved.push(patch); }
  });
  await flush();
  assert.equal(elements['auto-update-check-toggle'].checked, false);
  assert.equal(elements['auto-update-download-toggle'].checked, true);
  elements['auto-update-check-toggle'].checked = true;
  elements['auto-update-check-toggle'].fire('change');
  elements['auto-update-download-toggle'].checked = false;
  elements['auto-update-download-toggle'].fire('change');
  await flush();
  assert.deepEqual(saved.map((p) => ({ ...p })), [{ autoUpdateCheck: true }, { autoUpdateDownload: false }]);
});

test('Sürüm etiketi kenar çubuğuyla aynı R biçimindedir', () => {
  const { window } = load({ checkForUpdates: async () => ({}) });
  const label = window.__neptuneUpdaterVersionLabel;
  assert.equal(label('9.0.0'), 'R9');
  assert.equal(label('v9.1.0'), 'R9.1');
  assert.equal(label('10.0.2'), 'R10');
  assert.equal(label(''), '');
});

test('Güncelleme durum metinleri Türkçe karakterlidir', async () => {
  const { elements } = load({ checkForUpdates: async () => ({ hasUpdate: false, currentVersion: '9.0.0' }) });
  elements['check-update-btn'].fire('click');
  await flush();
  assert.equal(elements['update-status-box'].textContent, 'Neptune Music güncel (R9).');
});

test('Hata durumunda çeviri anahtarı değil okunur metin görünür', async () => {
  const { elements } = load({ checkForUpdates: async () => { throw new Error('ağ yok'); } });
  elements['check-update-btn'].fire('click');
  await flush();
  assert.equal(elements['update-status-box'].textContent, 'Güncelleme hatası: ağ yok');
});
