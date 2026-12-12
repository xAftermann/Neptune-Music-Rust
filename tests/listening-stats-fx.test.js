'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const { translator } = require('./helpers/i18n-dict');

function loadStatsModule(initialState = {}) {
  const state = { ...initialState };
  class FakeStore {
    constructor(opts = {}) {
      if (opts.defaults) {
        for (const [k, v] of Object.entries(opts.defaults)) {
          if (state[k] === undefined) state[k] = structuredClone(v);
        }
      }
    }
    get(key, fallback) {
      return state[key] !== undefined ? structuredClone(state[key]) : structuredClone(fallback);
    }
    set(keyOrObject, value) {
      if (typeof keyOrObject === 'object' && keyOrObject !== null) {
        for (const [k, v] of Object.entries(keyOrObject)) {
          state[k] = structuredClone(v);
        }
      } else {
        state[keyOrObject] = structuredClone(value);
      }
    }
  }

  const moduleObj = { exports: {} };
  vm.runInNewContext(source, {
    module: moduleObj,
    exports: moduleObj.exports,
    require(id) {
      throw new Error(`Unexpected require: ${id}`);
    },
    setTimeout,
    clearTimeout
  });
  return { stats: moduleObj.exports, state };
}




test('Arayüz Doğrulaması: index.html ve renderer dosyasında kulak süresi FX bileşenleri tanımlıdır', () => {
  const htmlPath = path.join(__dirname, '../dist/renderer/index.html');
  const html = fs.readFileSync(htmlPath, 'utf8');

  // index.html elementleri
  assert.ok(html.includes('id="ear-time-topfx"'), 'ear-time-topfx elementi bulunmali');
  assert.ok(html.includes('id="ear-time-topartist"'), 'ear-time-topartist elementi bulunmali');
  assert.ok(html.includes('id="ear-time-speed"'), 'ear-time-speed elementi bulunmali');
  assert.ok(html.includes('id="ear-time-eq"'), 'ear-time-eq elementi bulunmali');
  assert.ok(html.includes('id="ear-time-eightd-pct"'), 'ear-time-eightd-pct elementi bulunmali');
  assert.ok(html.includes('id="ear-time-fx-breakdown"'), 'ear-time-fx-breakdown elementi bulunmali');

  // main bundle kontrolü
  const jsPath = path.join(__dirname, '../dist/renderer/assets/main-BO-Tg4de.js');
  const js = fs.readFileSync(jsPath, 'utf8');

  // recordStatsChunk argümanları
  assert.ok(js.includes('fxMode: window.__neptuneAudioFx?.getMode?.() || `normal`'), 'fxMode recordStatsChunk a gecilmeli');
  assert.ok(js.includes('playbackRate: S.playbackRate || 1'), 'playbackRate recordStatsChunk a gecilmeli');
  assert.ok(js.includes('eqProfile: document.querySelector(`input[name="eq"]:checked`)?.value || $.eqProfile || `flat`'), 'eqProfile recordStatsChunk a gecilmeli');

  // render fonksiyonu bağlantıları
  assert.ok(js.includes('ear-time-topartist'), 'ear-time-topartist baglantisi yapilmis olmali');
  assert.ok(js.includes('ear-time-topfx'), 'ear-time-topfx baglantisi yapilmis olmali');
  assert.ok(js.includes('ear-time-speed'), 'ear-time-speed baglantisi yapilmis olmali');
  assert.ok(js.includes('ear-time-eq'), 'ear-time-eq baglantisi yapilmis olmali');
  assert.ok(js.includes('ear-time-eightd-pct'), 'ear-time-eightd-pct baglantisi yapilmis olmali');
  assert.ok(js.includes('ear-time-fx-breakdown'), 'ear-time-fx-breakdown render kodu bulunmali');
});

test('Kulak Süresi butonu tıklandığında neptune-wrapped modalı görünür olmalı ve CSS konumlandırması tanımlı olmalı', async () => {
  const featuresCss = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/features.css'), 'utf8');
  assert.match(featuresCss, /\.wrapped-modal-backdrop\s*\{[^}]*position:\s*fixed/s);
  assert.match(featuresCss, /\.wrapped-modal-backdrop\[hidden\]\s*\{[^}]*display:\s*none/s);

  const bridgeJs = fs.readFileSync(path.join(__dirname, '../src-tauri/bridge/neptune-api.js'), 'utf8');
  assert.equal((bridgeJs.match(/getListeningStats\s*:/g) || []).length, 1, 'getListeningStats tekil olmalidir');
  assert.ok(bridgeJs.includes("getWrappedStats: () => ipcRenderer.invoke('stats:getWrapped')"));

  const wrappedSrc = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/neptune-wrapped.js'), 'utf8');
  const listeners = {};
  const created = {};
  const earBtn = {
    addEventListener(evt, fn) {
      listeners[`ear:${evt}`] = fn;
    }
  };
  function makeEl(tag) {
    const el = {
      tagName: tag,
      id: '',
      className: '',
      hidden: false,
      innerHTML: '',
      children: [],
      addEventListener(evt, fn) {
        listeners[`${el.id || tag}:${evt}`] = fn;
      },
      appendChild(child) {
        el.children.push(child);
      },
      querySelector(sel) {
        const id = sel.startsWith('#') ? sel.slice(1) : sel;
        if (!created[id]) {
          created[id] = makeEl('button');
          created[id].id = id;
        }
        return created[id];
      }
    };
    return el;
  }
  const fakeDoc = {
    readyState: 'complete',
    body: {
      appendChild(node) {
        created[node.id] = node;
      }
    },
    getElementById(id) {
      if (id === 'ear-time-btn') return earBtn;
      if (id === 'neptune-wrapped-modal') return created['neptune-wrapped-modal'] || null;
      if (id === 'wrapped-content-area') return created['wrapped-content-area'] || (created['wrapped-content-area'] = makeEl('div'));
      if (id === 'wrapped-close-btn' || id === 'wrapped-done-btn' || id === 'wrapped-copy-btn') return makeEl('button');
      return null;
    },
    createElement: makeEl,
    addEventListener(evt, fn) {
      listeners[`doc:${evt}`] = fn;
    }
  };

  const windowListeners = {};
  const fakeWindow = {
    __neptuneT: translator('tr'),
    addEventListener(evt, fn) {
      windowListeners[evt] = fn;
    },
    neptune: {
        async getWrappedStats() {
          return {
            totalHours: 2,
            totalMinutes: 15,
            totalTracks: 12,
            totalPlayCount: 34,
            favoriteFx: '8d',
            topTracks: [{ title: 'Deneme', artist: 'Sanatçı', playCount: 10 }],
            topArtists: [{ artist: 'Sanatçı', count: 10 }]
          };
        }
    }
  };
  let copied = '';

  vm.runInNewContext(wrappedSrc, {
    document: fakeDoc,
    window: fakeWindow,
    navigator: { clipboard: { writeText: async (text) => { copied = text; } } },
    setTimeout,
    clearTimeout
  });

  assert.ok(created['neptune-wrapped-modal'], 'Modal olusturulmus olmali');
  assert.equal(created['neptune-wrapped-modal'].hidden, true, 'Baslangicta gizli olmali');

  await listeners['ear:click']({ preventDefault() {}, stopPropagation() {} });
  await new Promise((resolve) => setTimeout(resolve, 10));
  assert.equal(created['neptune-wrapped-modal'].hidden, false, 'Tiklandiginda modal acilmali');
  const content = created['wrapped-content-area'];
  assert.ok(content.innerHTML.includes('2 saat 15 dakika'));
  assert.ok(content.innerHTML.includes('Deneme'));
  assert.ok(content.innerHTML.includes('Sanatçı • 10 dinleme'));
  assert.doesNotMatch(content.innerHTML, /wrapped\.\w/, 'çeviri anahtarı görünmez');

  // Açık özet dil değişince seçilen dilde yeniden çizilir; kopyalanan metin de o dilde olur.
  fakeWindow.__neptuneT = translator('en');
  windowListeners['neptune:language-changed']();
  assert.ok(content.innerHTML.includes('2 h 15 min'));
  assert.ok(content.innerHTML.includes('Most Played Songs'));
  assert.ok(content.innerHTML.includes('10 tracks played'));
  assert.doesNotMatch(content.innerHTML, /dakika|Zirvedeki|dinleme/);
  await listeners['wrapped-copy-btn:click']();
  await new Promise((resolve) => setTimeout(resolve, 5));
  assert.equal(copied, [
    '--- Neptune Music Wrapped ---',
    'Total listening time: 2 h 15 min',
    'Total plays: 34',
    'Library: 12 tracks',
    'Favorite effect: 8d',
    'Top song: Deneme (Sanatçı)'
  ].join('\n'));
});
