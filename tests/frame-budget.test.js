'use strict';

const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const assets = path.resolve(__dirname, '..', 'dist', 'renderer');
const source = fs.readFileSync(path.join(assets, 'assets', 'frame-budget.js'), 'utf8');

/** Sanal saatli pencere: dikey eşitleme istenen yenileme hızında gelir. */
function createWindow({ refreshHz = 240, focused = true } = {}) {
  let now = 0;
  let nextTimer = 0;
  const timers = new Map();
  const frames = [];
  const listeners = {};
  const classes = new Set();
  const animations = [];
  let nativeFrames = 0;

  const window = {
    console,
    performance: { now: () => now },
    setTimeout: (fn, ms = 0) => { nextTimer += 1; timers.set(nextTimer, { at: now + ms, fn }); return nextTimer; },
    clearTimeout: (id) => { timers.delete(id); },
    requestAnimationFrame: (fn) => { frames.push(fn); return frames.length; },
    addEventListener: (name, fn) => { (listeners[name] ||= []).push(fn); },
    getComputedStyle: (target) => ({ animationPlayState: target.playState || 'running' }),
    document: {
      hasFocus: () => focused,
      body: { classList: { contains: (name) => classes.has(name) } },
      getAnimations: () => animations.slice()
    }
  };
  window.window = window;
  vm.runInNewContext(source, window);

  const frameMs = 1000 / refreshHz;
  function run(durationMs) {
    const end = now + durationMs;
    let vsync = Math.floor(now / frameMs) * frameMs + frameMs;
    while (now < end) {
      const nextTimerAt = Math.min(...[...timers.values()].map((t) => t.at), Infinity);
      now = Math.min(vsync, nextTimerAt, end);
      for (const [id, timer] of [...timers]) {
        if (timer.at <= now) { timers.delete(id); timer.fn(); }
      }
      if (now >= vsync) {
        vsync += frameMs;
        if (frames.length) {
          nativeFrames += 1;
          for (const frame of frames.splice(0)) frame(now);
        }
      }
    }
  }
  const fire = (name) => (listeners[name] || []).forEach((fn) => fn());
  return { window, run, fire, classes, animations, nativeFrames: () => nativeFrames };
}

function createAnimation({ iterations = Infinity, name = 'drift', target = {} } = {}) {
  return {
    animationName: name,
    playState: 'running',
    currentTime: 0,
    writes: 0,
    effect: { target, pseudoElement: null, getComputedTiming: () => ({ iterations }) },
    pause() {
      this.playState = 'paused';
      let value = this.currentTime;
      Object.defineProperty(this, 'currentTime', { configurable: true, get: () => value, set: (next) => { value = next; this.writes += 1; } });
    }
  };
}

function loop(window, onFrame) {
  const tick = () => { onFrame(); window.requestAnimationFrame(tick); };
  window.requestAnimationFrame(tick);
}

test('Kare döngüsü 240 Hz ekranda odaktayken 60 kareyi aşmaz', () => {
  const env = createWindow();
  let count = 0;
  loop(env.window, () => { count += 1; });
  env.run(2000);
  assert.ok(count >= 100 && count <= 125, `2 saniyede ${count} kare`);
  assert.equal(env.nativeFrames(), count);
});

test('Odak dışında 15, arka planda ve Oyun Modunda 4 kareye iner; odak dönünce hızlanır', () => {
  const env = createWindow();
  let count = 0;
  loop(env.window, () => { count += 1; });
  const measure = (ms) => { const before = count; env.run(ms); return count - before; };

  env.fire('blur');
  assert.ok(measure(2000) <= 32);
  env.classes.add('game-mode-active');
  assert.ok(measure(2000) <= 10);
  env.classes.delete('game-mode-active');
  env.classes.add('app-background-idle');
  env.fire('focus');
  assert.ok(measure(2000) <= 10);
  env.classes.delete('app-background-idle');
  env.fire('blur');
  env.fire('focus');
  assert.ok(measure(1000) >= 50);
});

test('Birden çok döngü aynı kareyi paylaşır ve iptal edilen çağrı çalışmaz', () => {
  const env = createWindow();
  let first = 0;
  let second = 0;
  loop(env.window, () => { first += 1; });
  loop(env.window, () => { second += 1; });
  let cancelled = false;
  const handle = env.window.requestAnimationFrame(() => { cancelled = true; });
  env.window.cancelAnimationFrame(handle);
  env.run(1000);
  assert.equal(first, second);
  assert.equal(env.nativeFrames(), first);
  assert.equal(cancelled, false);
});

test('Hata veren geri çağırma diğer döngüleri durdurmaz', () => {
  const env = createWindow();
  let count = 0;
  env.window.requestAnimationFrame(() => { throw new Error('bozuk'); });
  loop(env.window, () => { count += 1; });
  assert.throws(() => env.run(100), /bozuk/);
  env.run(500);
  assert.ok(count > 10);
});

test('Sonsuz CSS animasyonu duraklatılıp en çok 30 karede ilerletilir', () => {
  const env = createWindow();
  const infinite = createAnimation();
  const finite = createAnimation({ iterations: 1 });
  env.animations.push(infinite, finite);
  env.run(2300);
  assert.equal(infinite.playState, 'paused');
  assert.equal(finite.playState, 'running');
  assert.ok(infinite.writes >= 40 && infinite.writes <= 62, `${infinite.writes} adım`);
  assert.ok(infinite.currentTime > 1800 && infinite.currentTime <= 2300);
});

test('Odak dışında ve stil duraklattığında süs animasyonu ilerlemez', () => {
  const env = createWindow();
  const target = {};
  const animation = createAnimation({ target });
  env.animations.push(animation);
  env.run(600);
  env.fire('blur');
  const frozenAt = animation.currentTime;
  env.run(1000);
  assert.equal(animation.currentTime, frozenAt);
  env.fire('focus');
  target.playState = 'paused';
  env.run(1000);
  assert.equal(animation.currentTime, frozenAt);
  target.playState = 'running';
  env.run(500);
  assert.ok(animation.currentTime > frozenAt && animation.currentTime < frozenAt + 800);
});

test('Bir adımda bütün stiller zamanlar yazılmadan önce okunur', () => {
  const env = createWindow();
  const order = [];
  env.window.getComputedStyle = () => { order.push('oku'); return { animationPlayState: 'running' }; };
  for (let i = 0; i < 3; i += 1) {
    const animation = createAnimation();
    const pause = animation.pause;
    animation.pause = function wrapped() {
      pause.call(this);
      let value = this.currentTime;
      Object.defineProperty(this, 'currentTime', { configurable: true, get: () => value, set: (next) => { value = next; order.push('yaz'); } });
    };
    env.animations.push(animation);
  }
  env.window.__neptuneFrameBudget.stepAnimations();
  assert.deepEqual(order, ['oku', 'oku', 'oku', 'yaz', 'yaz', 'yaz']);
});

test('Betik diğer betiklerden önce yüklenir', () => {
  const html = fs.readFileSync(path.join(assets, 'index.html'), 'utf8');
  const scripts = [...html.matchAll(/<script\b[^>]*\bsrc="([^"]+)"/g)].map((m) => m[1]);
  assert.equal(scripts[0], './assets/frame-budget.js');
  assert.match(html, /<script src="\.\/assets\/frame-budget\.js"><\/script>/);
});
