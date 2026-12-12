'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const assets = path.join(__dirname, '..', 'dist', 'renderer', 'assets');

// innerHTML ile kurulan paneller için en küçük sahte DOM: alanlar kimlikleriyle istenince oluşturulur.
function makeDom() {
  const byId = {};
  function stub(id, type = 'text') {
    return { id, type, value: '', checked: false, disabled: false, textContent: '', innerHTML: '', title: '', style: {}, options: [], selectedIndex: 0 };
  }
  function makePanel() {
    const fields = {};
    const panel = {
      id: '', className: '', innerHTML: '', attrs: {},
      setAttribute(k, v) { panel.attrs[k] = v; },
      querySelector(sel) {
        const id = sel.replace(/^#/, '');
        if (!fields[id]) {
          const m = panel.innerHTML.match(new RegExp(`<input id="${id}" type="(\\w+)"`));
          fields[id] = stub(id, m ? m[1] : 'text');
        }
        return fields[id];
      },
      querySelectorAll(sel) {
        if (sel !== 'input[id]') return [];
        return [...panel.innerHTML.matchAll(/<input id="([\w-]+)"/g)].map((m) => panel.querySelector('#' + m[1]));
      },
      replaceWith(next) {
        panel.replacedBy = next;
        byId[panel.id] = next;
        parent.children[parent.children.indexOf(panel)] = next;
      }
    };
    return panel;
  }
  const parent = { children: [], appendChild(node) { parent.children.push(node); byId[node.id] = node; } };
  const host = { parentElement: parent };
  const listeners = {};
  const document = {
    readyState: 'complete',
    querySelector: (sel) => (sel === '#view-settings .settings-section' ? host : null),
    getElementById: (id) => byId[id] || null,
    createElement: () => makePanel(),
    addEventListener() {}
  };
  return { document, parent, listeners };
}

const flush = async () => { for (let i = 0; i < 6; i += 1) await new Promise((r) => setImmediate(r)); };

function load(file, neptune, lang) {
  const dom = makeDom();
  const window = {
    neptune,
    __neptuneGetLang: () => window.lang,
    lang,
    addEventListener: (type, fn) => { dom.listeners[type] = fn; }
  };
  vm.runInNewContext(fs.readFileSync(path.join(assets, file), 'utf8'), { window, document: dom.document, console, Promise, Number, String, Date });
  return { window, dom };
}

const PANELS = [
  {
    file: 'scrobble-settings.js', id: 'scrobble-settings',
    neptune: { getScrobbleStatus: async () => ({ listenbrainz: { hasToken: false }, lastfm: { loggedIn: false }, queued: 2 }) },
    titles: { tr: 'Dinleme Kaydı (Scrobble)', hu: 'Hallgatási napló (Scrobble)', ru: 'История прослушивания (скробблинг)', en: 'Listening History (Scrobble)' },
    check: (panel) => panel.querySelector('#sc-queue').textContent,
    checks: { hu: 'Várakozó lejátszások: 2', ru: 'В очереди: 2' }
  },
  {
    file: 'auto-backup-settings.js', id: 'auto-backup-settings',
    neptune: { getAutoBackupStatus: async () => ({ enabled: false, intervalHours: 24, keep: 7, lastRun: null }) },
    titles: { tr: 'Otomatik Yedek', hu: 'Automatikus biztonsági mentés', ru: 'Автоматическое резервное копирование', en: 'Automatic Backup' },
    check: (panel) => panel.querySelector('#ab-last').textContent,
    checks: { hu: 'Utolsó mentés: Még nem volt', ru: 'Последняя копия: Ещё не создавалась' }
  },
  {
    file: 'stats-export.js', id: 'stats-export-settings',
    neptune: { getStatsYearSummary: async () => ({ year: 2026, totalSeconds: 0, availableYears: [2026] }) },
    titles: { tr: 'Dinleme İstatistikleri Dışa Aktarma', hu: 'Hallgatási statisztikák exportálása', ru: 'Экспорт статистики прослушивания', en: 'Listening Statistics Export' },
    check: (panel) => panel.querySelector('#se-summary').textContent,
    checks: { hu: 'Erre az évre nincs rögzített hallgatás.', ru: 'За этот год прослушиваний нет.' }
  }
];

for (const p of PANELS) {
  test(`${p.file}: arayüz dilinde kurulur, dil değişince yerinde yeniden kurulur`, async () => {
    const { window, dom } = load(p.file, p.neptune, 'hu');
    await flush();
    assert.equal(dom.parent.children.length, 1);
    const first = dom.parent.children[0];
    assert.equal(first.id, p.id);
    assert.ok(first.innerHTML.startsWith(`<h3>${p.titles.hu}</h3>`), first.innerHTML.slice(0, 80));
    assert.equal(p.check(first), p.checks.hu);

    window.lang = 'ru';
    dom.listeners['neptune:language-changed']();
    await flush();
    assert.equal(dom.parent.children.length, 1, 'panel çoğaltılmaz, yerinde değişir');
    const second = dom.parent.children[0];
    assert.notEqual(second, first);
    assert.ok(second.innerHTML.startsWith(`<h3>${p.titles.ru}</h3>`), second.innerHTML.slice(0, 80));
    assert.equal(p.check(second), p.checks.ru);

    // Art arda dil değişimleri de tek panel bırakır.
    window.lang = 'en';
    dom.listeners['neptune:language-changed']();
    window.lang = 'tr';
    dom.listeners['neptune:language-changed']();
    await flush();
    assert.equal(dom.parent.children.length, 1);
    assert.ok(dom.parent.children[0].innerHTML.startsWith(`<h3>${p.titles.tr}</h3>`));
  });
}

test('Scrobble paneli yeniden kurulurken yazılmış ama kaydedilmemiş alanlar korunur', async () => {
  const { window, dom } = load('scrobble-settings.js', PANELS[0].neptune, 'en');
  await flush();
  const first = dom.parent.children[0];
  first.querySelector('#sc-lb-token').value = 'yazilan-anahtar';
  first.querySelector('#sc-lf-user').value = 'neptune';
  window.lang = 'hu';
  dom.listeners['neptune:language-changed']();
  await flush();
  const second = dom.parent.children[0];
  assert.equal(second.querySelector('#sc-lb-token').value, 'yazilan-anahtar');
  assert.equal(second.querySelector('#sc-lf-user').value, 'neptune');
  assert.equal(second.querySelector('#sc-lb-enabled').checked, false, 'onay kutuları durumdan gelir');
});

test('Köprüde dil bilgisi yoksa kayıtlı ayardaki dil kullanılır', async () => {
  const dom = makeDom();
  const window = {
    neptune: { ...PANELS[1].neptune, getSettings: async () => ({ language: 'ru' }) },
    addEventListener: (type, fn) => { dom.listeners[type] = fn; }
  };
  vm.runInNewContext(fs.readFileSync(path.join(assets, 'auto-backup-settings.js'), 'utf8'), { window, document: dom.document, console, Promise, Number, String, Date });
  await flush();
  assert.ok(dom.parent.children[0].innerHTML.startsWith('<h3>Автоматическое резервное копирование</h3>'));
});

test('Perde düğmesi, yerel API ve ritim sahnesi durumu dil değişince yenilenir', () => {
  const read = (f) => fs.readFileSync(path.join(assets, f), 'utf8');
  assert.match(read('audio-effects.js'), /naturalPill\.textContent = `0 \(\$\{FX\('natural'\)\}\)`/);
  assert.match(read('main-BO-Tg4de.js'), /addEventListener\(`neptune:language-changed`, \(\) => \{ Co\(\); \}\);\nasync function Co\(\)/);
  assert.match(read('beat-stage.js'), /addEventListener\('neptune:language-changed', \(\) => \{ refreshAiModelStatus\(\); \}\)/);
  assert.match(read('audio-output.js'), /addEventListener\?\.\('neptune:language-changed'/);
});
