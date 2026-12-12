const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const root = path.join(__dirname, '..');
const assets = path.join(root, 'dist', 'renderer', 'assets');
const source = fs.readFileSync(path.join(assets, 'ytdlp-settings.js'), 'utf8');

// Arayüz metinleri ana sözlükten gelir; testte gerçek sözlükle çeviri yapılır.
const dict = (() => {
  const main = fs.readFileSync(path.join(assets, 'main-BO-Tg4de.js'), 'utf8');
  const start = main.indexOf('var e = {');
  const end = main.indexOf('\n  detectSystemDefaultLang = ');
  return vm.runInNewContext('(' + main.slice(start + 'var e = '.length, end).trim().replace(/,$/, '') + ')');
})();
const translator = (lang) => (key, vars) => Object.entries(vars || {}).reduce((text, [k, v]) => text.split('{' + k + '}').join(v), dict[lang][key] ?? key);

function element() {
  const listeners = {};
  return {
    checked: false, hidden: true, disabled: false, textContent: '', style: {},
    addEventListener: (type, fn) => { listeners[type] = fn; },
    fire: (type) => listeners[type]?.()
  };
}

function load(neptune) {
  const elements = { 'ytdlp-auto-update-toggle': element(), 'ytdlp-check-btn': element(), 'ytdlp-state': element(), 'ytdlp-status': element() };
  const windowListeners = {};
  const window = {
    neptune, console, __neptuneT: translator('tr'), __neptuneGetLang: () => 'tr',
    addEventListener: (type, fn) => { windowListeners[type] = fn; }
  };
  const document = { readyState: 'complete', getElementById: (id) => elements[id] || null, addEventListener() {} };
  vm.runInNewContext(source, { window, document, console, Promise });
  return { window, elements, windowListeners, info: elements['ytdlp-status'], state: elements['ytdlp-state'] };
}

const flush = () => new Promise((resolve) => setImmediate(resolve));

const base = { enabled: true, status: 'idle', busy: false, activeVersion: '2026.10.26', usingDownloaded: false, downloadedVersion: null, bundledVersion: '2026.10.26', latestVersion: null, targetVersion: null, lastCheck: null, lastError: null };

test('Kullanılan ve uygulamayla gelen sürüm gösterilir', async () => {
  const { elements, info, state } = load({ getYtDlpStatus: async () => ({ ...base, activeVersion: '2026.11.20', usingDownloaded: true, downloadedVersion: '2026.11.20' }) });
  await flush();
  assert.equal(info.hidden, false);
  assert.equal(info.textContent, 'Kullanılan sürüm: 2026.11.20 (güncellenmiş)\nUygulamayla gelen: 2026.10.26\nHenüz denetlenmedi');
  assert.equal(state.hidden, true, 'boştayken durum satırı gizlidir');
  assert.equal(elements['ytdlp-auto-update-toggle'].checked, true);
  assert.equal(elements['ytdlp-check-btn'].disabled, false);
});

test('Kapalıyken uygulamayla gelen sürüm kullanıldığı söylenir ve düğme kapanır', async () => {
  const { elements, info, state } = load({ getYtDlpStatus: async () => ({ ...base, enabled: false, lastCheck: Date.UTC(2026, 11, 1, 9, 30) }) });
  await flush();
  const lines = info.textContent.split('\n');
  assert.equal(lines[0], 'Kullanılan sürüm: 2026.10.26');
  assert.match(lines[1], /^Son denetim: .*2026/);
  assert.equal(state.textContent, 'Otomatik güncelleme kapalı; uygulamayla gelen sürüm kullanılıyor.');
  assert.equal(state.style.color, '', 'kapalı durum renklendirilmez');
  assert.equal(elements['ytdlp-auto-update-toggle'].checked, false);
  assert.equal(elements['ytdlp-check-btn'].disabled, true);
});

test('Denetim hatası seçili dilde, yalnızca kendi satırında kırmızı gösterilir', async () => {
  let result = { ...base, status: 'error', lastError: 'hash', lastErrorDetail: 'beklenen a, inen b' };
  const { elements, info, state } = load({ getYtDlpStatus: async () => base, checkYtDlpUpdate: async () => result });
  await flush();
  elements['ytdlp-check-btn'].fire('click');
  await flush();
  assert.equal(state.textContent, 'Denetlenemedi: İndirilen dosya doğrulanamadı (SHA-256 tutmadı) ve silindi.');
  assert.equal(state.hidden, false);
  assert.equal(state.style.color, '#f15e6c');
  assert.equal(info.style.color, undefined, 'sürüm satırları kırmızıya boyanmaz');
  assert.doesNotMatch(info.textContent, /Denetlenemedi/);
  result = { ...base, status: 'error', lastError: 'beklenmeyen-kod' };
  elements['ytdlp-check-btn'].fire('click');
  await flush();
  assert.equal(state.textContent, 'Denetlenemedi: Bilinmeyen bir hata oluştu.');
  assert.doesNotMatch(state.textContent + info.textContent, /ytdlp\./, 'çeviri anahtarı görünmez');
});

test('Köprü hatası da okunur metinle gösterilir', async () => {
  const { elements, state } = load({ getYtDlpStatus: async () => base, checkYtDlpUpdate: async () => { throw new Error('köprü yok'); } });
  await flush();
  elements['ytdlp-check-btn'].fire('click');
  await flush();
  assert.equal(state.textContent, 'Denetlenemedi: Bilinmeyen bir hata oluştu.');
  assert.equal(elements['ytdlp-check-btn'].disabled, false, 'yeniden denenebilir');
});

test('Anahtar kapatılınca ayar kaydedilir, açılınca hemen denetlenir', async () => {
  const calls = [];
  const { elements, info, state } = load({
    getYtDlpStatus: async () => { calls.push('status'); return base; },
    checkYtDlpUpdate: async () => { calls.push('check'); return { ...base, status: 'up-to-date', lastCheck: Date.now() }; },
    setSettings: async (patch) => { calls.push({ ...patch }); }
  });
  await flush();
  const toggle = elements['ytdlp-auto-update-toggle'];
  toggle.checked = false;
  toggle.fire('change');
  await flush();
  toggle.checked = true;
  toggle.fire('change');
  await flush();
  assert.deepEqual(calls, ['status', { ytDlpAutoUpdate: false }, 'status', { ytDlpAutoUpdate: true }, 'check']);
  assert.equal(state.textContent, 'yt-dlp güncel.');
  assert.match(info.textContent, /\nSon denetim: /);
});

test('Arka plandaki indirme durumu canlı izlenir ve dil değişince yeniden yazılır', async () => {
  let push = null;
  const { window, elements, windowListeners, info, state } = load({ getYtDlpStatus: async () => base, onYtDlpStatus: (fn) => { push = fn; } });
  await flush();
  push({ ...base, status: 'downloading', busy: true, targetVersion: '2099.01.01' });
  assert.equal(state.textContent, '2099.01.01 indiriliyor ve doğrulanıyor...');
  assert.equal(state.style.color, '#42b8ff');
  assert.equal(elements['ytdlp-check-btn'].disabled, true);
  push({ ...base, status: 'updated', activeVersion: '2099.01.01', usingDownloaded: true, downloadedVersion: '2099.01.01', lastCheck: Date.now() });
  assert.match(info.textContent, /^Kullanılan sürüm: 2099\.01\.01 \(güncellenmiş\)\nUygulamayla gelen: 2026\.10\.26\nSon denetim: /);
  assert.equal(state.textContent, '2099.01.01 sürümüne güncellendi.');
  window.__neptuneT = translator('ru');
  windowListeners['neptune:language-changed']();
  assert.match(info.textContent, /^Используемая версия: 2099\.01\.01 \(обновлённая\)\nПоставляется с приложением: 2026\.10\.26\nПоследняя проверка: /);
  assert.equal(state.textContent, 'Обновлено до 2099.01.01.');
});

test('Arka ucun bildirdiği her hata kodunun dört dilde metni vardır', () => {
  const rust = fs.readFileSync(path.join(root, 'src-tauri', 'src', 'ytdlp_update.rs'), 'utf8');
  const codes = new Set([...rust.matchAll(/(?:Failure|Self)::new\("(\w+)"/g)].map((m) => m[1]));
  assert.deepEqual([...codes].sort(), ['disk', 'hash', 'http', 'network', 'probe', 'size', 'sums', 'tag']);
  const mapped = new Map([...source.matchAll(/(\w+): \(\) => tY\('ytdlp\.err\.(\w+)'\)/g)].map((m) => [m[1], m[2]]));
  for (const code of [...codes, 'unknown']) {
    assert.equal(mapped.get(code), code, code);
    for (const lang of ['tr', 'en', 'hu', 'ru']) assert.ok(dict[lang][`ytdlp.err.${code}`], `${lang}:${code}`);
  }
});
