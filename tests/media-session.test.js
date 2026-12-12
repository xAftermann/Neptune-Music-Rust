const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, '..', 'dist', 'renderer', 'assets', 'media-session.js'), 'utf8');

function setup({ title = 'Çalan şarkı yok', artist = '—', cover = '' } = {}) {
  const listeners = {};
  const node = (props = {}) => ({
    textContent: '', disabled: false, clicks: 0, ...props,
    click() { this.clicks += 1; },
    addEventListener(type, fn) { (listeners[`${props.id}:${type}`] ||= []).push(fn); }
  });
  const audio = node({ id: 'audio-el', src: 'http://tauri.localhost/a.mp3', paused: true, duration: 200, currentTime: 12, playbackRate: 1 });
  const elements = {
    'player-title': node({ id: 'player-title', textContent: title }),
    'player-artist': node({ id: 'player-artist', textContent: artist }),
    'player-cover': node({ id: 'player-cover', src: cover, currentSrc: cover }),
    'play-btn': node({ id: 'play-btn' }),
    'next-btn': node({ id: 'next-btn' }),
    'prev-btn': node({ id: 'prev-btn' }),
    'audio-el': audio
  };
  const handlers = {};
  const positions = [];
  const session = {
    metadata: null,
    playbackState: 'none',
    setActionHandler(action, fn) { handlers[action] = fn; },
    setPositionState(state) { positions.push(state); }
  };
  const observers = [];
  class MutationObserver {
    constructor(fn) { this.fn = fn; observers.push(this); }
    observe() {}
  }
  class MediaMetadata {
    constructor(init) { Object.assign(this, { artwork: [], ...init }); }
  }
  const window = {
    navigator: { mediaSession: session },
    MediaMetadata,
    location: { href: 'http://tauri.localhost/' },
    queueMicrotask: (fn) => fn()
  };
  const document = { readyState: 'complete', getElementById: (id) => elements[id] || null, addEventListener() {} };
  window.document = document;
  vm.runInNewContext(source, { window, document, MutationObserver, console, Number, Math, Set, Object });
  const fire = (id, type) => (listeners[`${id}:${type}`] || []).forEach((fn) => fn());
  const mutate = () => observers.forEach((o) => o.fn());
  return { window, elements, session, handlers, positions, fire, mutate, audio };
}

test('Şarkı yokken Windows kartına bilgi gönderilmez', () => {
  const { session } = setup();
  assert.equal(session.metadata, null);
});

test('Çalan şarkının adı, sanatçısı ve kapağı iletilir, değişince güncellenir', () => {
  const ctx = setup({ title: 'Harder, Better', artist: 'Daft Punk', cover: 'http://tauri.localhost/__media/kapak.jpg' });
  assert.equal(ctx.session.metadata.title, 'Harder, Better');
  assert.equal(ctx.session.metadata.artist, 'Daft Punk');
  assert.equal(ctx.session.metadata.artwork[0].src, 'http://tauri.localhost/__media/kapak.jpg');
  ctx.elements['player-title'].textContent = '  Yeni   Şarkı ';
  ctx.elements['player-artist'].textContent = '—';
  ctx.elements['player-cover'].src = ctx.elements['player-cover'].currentSrc = 'data:image/svg+xml,yer-tutucu';
  ctx.mutate();
  assert.equal(ctx.session.metadata.title, 'Yeni Şarkı');
  assert.equal(ctx.session.metadata.artist, '');
  assert.equal(ctx.session.metadata.artwork.length, 0);
});

test('Oynatma durumu ses öğesini izler', () => {
  const ctx = setup({ title: 'A', artist: 'B' });
  assert.equal(ctx.session.playbackState, 'paused');
  ctx.audio.paused = false;
  ctx.fire('audio-el', 'play');
  assert.equal(ctx.session.playbackState, 'playing');
  ctx.audio.paused = true;
  ctx.fire('audio-el', 'pause');
  assert.equal(ctx.session.playbackState, 'paused');
});

test('Windows komutları oynatıcının kendi düğmelerine gider', () => {
  const ctx = setup({ title: 'A', artist: 'B' });
  ctx.handlers.play();
  assert.equal(ctx.elements['play-btn'].clicks, 1, 'duraklatılmışken oynat');
  ctx.handlers.pause();
  assert.equal(ctx.elements['play-btn'].clicks, 1, 'zaten duraklatılmışken duraklat tıklamaz');
  ctx.audio.paused = false;
  ctx.handlers.play();
  assert.equal(ctx.elements['play-btn'].clicks, 1, 'çalarken oynat tıklamaz');
  ctx.handlers.pause();
  assert.equal(ctx.elements['play-btn'].clicks, 2);
  ctx.handlers.nexttrack();
  ctx.handlers.previoustrack();
  assert.equal(ctx.elements['next-btn'].clicks, 1);
  assert.equal(ctx.elements['prev-btn'].clicks, 1);
});

test('Konum bildirilir, ileri sarma ses öğesine uygulanır', () => {
  const ctx = setup({ title: 'A', artist: 'B' });
  ctx.handlers.seekto({ seekTime: 90 });
  assert.equal(ctx.audio.currentTime, 90);
  const last = ctx.positions.at(-1);
  assert.equal(last.duration, 200);
  assert.equal(last.position, 90);
  ctx.audio.duration = Infinity;
  ctx.fire('audio-el', 'durationchange');
  assert.equal(ctx.positions.at(-1), undefined, 'süre bilinmiyorsa konum temizlenir');
});
