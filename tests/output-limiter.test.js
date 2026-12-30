const test = require('node:test');
const assert = require('node:assert');
const fs = require('node:fs');
const path = require('node:path');
const assets = path.join(__dirname, '../dist/renderer/assets');
const { LimiterCore } = require(path.join(assets, 'limiter-worklet.js'));

const RATE = 48000;

function run(signal) {
  const core = new LimiterCore(RATE, 2);
  const out = [new Float32Array(signal.length), new Float32Array(signal.length)];
  for (let start = 0; start < signal.length; start += 128) {
    const frames = Math.min(128, signal.length - start);
    const block = signal.subarray(start, start + frames);
    core.process([block, block], out.map((c) => c.subarray(start, start + frames)), frames);
  }
  return { out: out[0], delay: core.length - 1 };
}

const sine = (hz, amplitude, seconds) => Float32Array.from({ length: RATE * seconds }, (_, i) => amplitude * Math.sin((2 * Math.PI * hz * i) / RATE));
const peak = (data) => data.reduce((max, v) => Math.max(max, Math.abs(v)), 0);

// Temel frekans dışında kalan enerjinin temel frekansa oranı.
function distortion(data, hz) {
  let s = 0, c = 0;
  for (let i = 0; i < data.length; i++) {
    const phase = (2 * Math.PI * hz * i) / RATE;
    s += data[i] * Math.sin(phase);
    c += data[i] * Math.cos(phase);
  }
  s *= 2 / data.length;
  c *= 2 / data.length;
  let rest = 0;
  for (let i = 0; i < data.length; i++) {
    const phase = (2 * Math.PI * hz * i) / RATE;
    rest += (data[i] - s * Math.sin(phase) - c * Math.cos(phase)) ** 2;
  }
  return Math.sqrt(rest / data.length) / (Math.hypot(s, c) / Math.SQRT2);
}

test('eşik altındaki ses yalnızca gecikir, değişmez', () => {
  const input = sine(440, 0.7, 1);
  const { out, delay } = run(input);
  for (let i = delay; i < input.length; i++) assert.strictEqual(out[i], input[i - delay]);
});

test('taşan bas kırpılmaz: tepe tavanın altında kalır ve bozulma oluşmaz', () => {
  for (const hz of [25, 60, 120]) {
    const input = sine(hz, 2.5, 2); // yaklaşık +8 dB bas yükseltmesi
    const { out } = run(input);
    assert.ok(peak(out) <= 0.981, `${hz} Hz tepe ${peak(out)}`);
    const clipped = input.map((v) => Math.max(-1, Math.min(1, v)));
    const steady = out.subarray(RATE);
    assert.ok(distortion(steady, hz) < 0.005, `${hz} Hz bozulma ${distortion(steady, hz)}`);
    assert.ok(distortion(clipped.subarray(RATE), hz) > 0.2, 'kırpma belirgin bozulma üretir');
  }
});

test('ani tepeler de tavanı aşmaz', () => {
  let seed = 7;
  const random = () => (seed = (seed * 48271) % 2147483647) / 2147483647;
  const input = Float32Array.from({ length: RATE }, () => (random() * 2 - 1) * (random() < 0.01 ? 6 : 0.8));
  assert.ok(peak(run(input).out) <= 0.981);
});

test('müzik ve efekt yolları sınırlayıcılı ortak çıkışa bağlanır', () => {
  const read = (name) => fs.readFileSync(path.join(assets, name), 'utf8');
  assert.match(read('main-BO-Tg4de.js'), /r\.connect\(window\.__neptuneCreateOutput\?\.\(R\) \|\| R\.destination\)/);
  const fx = read('audio-effects.js');
  assert.doesNotMatch(fx, /connect\(ctx\.destination\)/);
  const html = fs.readFileSync(path.join(assets, '../index.html'), 'utf8');
  assert.ok(html.indexOf('output-limiter.js') > 0 && html.indexOf('output-limiter.js') < html.indexOf('main-BO-Tg4de.js'));
});
