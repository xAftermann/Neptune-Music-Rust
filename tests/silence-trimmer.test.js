const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, '..', 'src-tauri', 'templates', 'plugins', 'silence-trimmer', 'index.js'), 'utf8');

/** Eklentiyi sessiz (sıfır enerjili) bir ses grafiğiyle yükler; denetim döngüsü elle çalıştırılır. */
function load({ muted = false, volume = 1, currentTime = 0, duration = 200 } = {}) {
  const seeks = [];
  let nextClicks = 0;
  let current = currentTime;
  const audio = {
    paused: false, seeking: false, readyState: 4, duration, muted, volume, src: 'a.mp3', currentSrc: 'a.mp3',
    get currentTime() { return current; },
    set currentTime(value) { seeks.push(value); current = value; }
  };
  const analyser = {
    frequencyBinCount: 8, fftSize: 16,
    getByteFrequencyData(buf) { buf.fill(0); },
    getByteTimeDomainData(buf) { buf.fill(128); }
  };
  let tick = null;
  const document = {
    getElementById: (id) => (id === 'audio-el' ? audio : id === 'next-btn' ? { click: () => { nextClicks += 1; } } : null),
    querySelector: () => null,
    createElement: () => ({ classList: { add() {}, remove() {} } })
  };
  const context = {
    mountUI() {}, getSettings: () => ({}), getAudioNodes: () => ({ analyser }), getAudioContext: () => ({ state: 'running' }),
    on() {}, onDeactivate() {}
  };
  const run = () => { tick(); };
  vm.runInNewContext(source, {
    window: {}, document, context, Date, Math, Number, Uint8Array,
    setInterval: (fn) => { tick = fn; return 1; }, clearInterval() {},
    setTimeout: () => 1, clearTimeout() {}
  });
  return { audio, seeks, run, nextClicks: () => nextClicks };
}

test('Sessiz şarkı başı normal ses seviyesinde atlanır', () => {
  const ctx = load();
  ctx.run();
  assert.equal(ctx.seeks.length, 1);
  assert.ok(ctx.seeks[0] > 0.5 && ctx.seeks[0] < 1);
});

test('Ses kapalıyken şarkı başı atlanmaz', () => {
  const ctx = load({ muted: true });
  for (let i = 0; i < 20; i++) ctx.run();
  assert.deepEqual(ctx.seeks, []);
});

test('Ses çok kısıkken şarkı başı atlanmaz', () => {
  const ctx = load({ volume: 0.0001 });
  for (let i = 0; i < 20; i++) ctx.run();
  assert.deepEqual(ctx.seeks, []);
});

test('Ses kapalıyken şarkının sonu kesilip sonrakine geçilmez', async () => {
  const ctx = load({ muted: true, currentTime: 190 });
  for (let i = 0; i < 40; i++) {
    ctx.run();
    await new Promise((resolve) => setTimeout(resolve, 60));
  }
  assert.equal(ctx.nextClicks(), 0);
});
