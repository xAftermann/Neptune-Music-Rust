const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const source = fs.readFileSync(path.join(__dirname, '..', 'dist', 'renderer', 'assets', 'media-playback-recovery.js'), 'utf8');

function setup({ outcome = { status: 'deleted' }, prepareError = 'Oynatma dosyası bulunamadı.', lang = 'tr', backgroundUrls = null } = {}) {
  const listeners = {};
  const audio = {
    id: 'audio-el', src: '', paused: false, loads: 0, pauses: 0, plays: 0,
    addEventListener(type, fn) { (listeners[type] ||= []).push(fn); },
    load() { this.loads += 1; },
    pause() { this.pauses += 1; this.paused = true; },
    play() { this.plays += 1; return Promise.resolve(); }
  };
  const next = { clicks: 0, click() { this.clicks += 1; } };
  const videoListeners = {};
  const attrs = {};
  const video = {
    id: 'bg-video', currentSrc: '', dataset: {}, style: { display: '' }, plays: 0, loads: 0,
    get src() { return attrs.src || ''; },
    set src(v) { attrs.src = v; this.currentSrc = v; },
    getAttribute: (n) => attrs[n] ?? null,
    removeAttribute(n) { delete attrs[n]; this.currentSrc = ''; },
    addEventListener(type, fn) { (videoListeners[type] ||= []).push(fn); },
    pause() {}, load() { this.loads += 1; },
    play() { this.plays += 1; return Promise.resolve(); }
  };
  const image = { hidden: true };
  const toasts = [];
  const reported = [];
  const located = [];
  const window = {
    showToast: (message, type) => toasts.push({ message, type }),
    __neptuneCurrentTrack: { id: 't1', title: 'Şarkı', filePath: 'D:\\Muzik\\t1.opus' },
    __neptuneBackgroundUrls: backgroundUrls,
    neptune: {
      prepareCompatibleTrack: async () => { throw new Error(prepareError); },
      locateMissingTrack: async (id) => { located.push(id); return typeof outcome === 'function' ? outcome() : outcome; },
      reportRendererError: (m) => reported.push(m),
      toFileUrl: (p) => `http://tauri.localhost/__media/${encodeURIComponent(p)}`
    }
  };
  const document = {
    documentElement: { lang },
    getElementById: (id) => ({ 'audio-el': audio, 'next-btn': next, 'bg-video': video, 'bg-image': image }[id] || null)
  };
  vm.runInNewContext(source, { window, document, console, String, Map });
  const fire = async (type) => { for (const fn of listeners[type] || []) await fn(); };
  const fireVideo = (type) => (videoListeners[type] || []).forEach((fn) => fn({}));
  return { audio, next, toasts, reported, located, window, fire, video, image, fireVideo };
}

test('Silinmiş dosyada kullanıcıya söylenir ve sıradaki şarkıya geçilir', async () => {
  const s = setup();
  await s.fire('error');
  assert.deepEqual(s.located, ['t1']);
  assert.equal(s.next.clicks, 1);
  assert.equal(s.toasts.length, 1);
  assert.match(s.toasts[0].message, /"Şarkı" çalınamadı: dosyası bulunamadı/);
  assert.deepEqual(s.reported, [], 'eksik dosya Hata Bildirimi listesine düşmemeli');
});

test('Klasöre ulaşılamıyorsa bu neden söylenir', async () => {
  const s = setup({ outcome: { status: 'unreachable' } });
  await s.fire('error');
  assert.match(s.toasts[0].message, /klasöre ya da diske ulaşılamıyor/);
  assert.equal(s.next.clicks, 1);
});

test('Taşınmış dosya yeni yolundan çalınır', async () => {
  const s = setup({ outcome: { status: 'relocated', filePath: 'E:\\Yeni\\t1.opus' } });
  await s.fire('error');
  assert.equal(s.window.__neptuneCurrentTrack.filePath, 'E:\\Yeni\\t1.opus');
  assert.equal(s.audio.src, `http://tauri.localhost/__media/${encodeURIComponent('E:\\Yeni\\t1.opus')}`);
  assert.equal(s.audio.plays, 1);
  assert.equal(s.next.clicks, 0);
  assert.equal(s.toasts.length, 0);
});

test('Dosya yerindeyse hata eksik dosya sayılmaz', async () => {
  const s = setup({ outcome: { status: 'present' } });
  await s.fire('error');
  assert.equal(s.next.clicks, 0);
  assert.equal(s.toasts.length, 0);
  assert.equal(s.reported.length, 1);
});

test('Dönüştürme hatası eskisi gibi bildirilir ve şarkı atlanmaz', async () => {
  const s = setup({ prepareError: 'ffmpeg çıkış kodu 1' });
  await s.fire('error');
  assert.deepEqual(s.located, []);
  assert.equal(s.next.clicks, 0);
  assert.equal(s.reported.length, 1);
});

test('Art arda 5 eksik şarkıdan sonra çalma durur', async () => {
  const s = setup();
  for (let i = 0; i < 5; i += 1) await s.fire('error');
  assert.equal(s.next.clicks, 4);
  assert.equal(s.audio.pauses, 1);
  assert.match(s.toasts.at(-1).message, /Art arda 5 şarkının dosyası bulunamadı/);
});

test('Arada çalan bir şarkı sayacı sıfırlar', async () => {
  const s = setup();
  for (let i = 0; i < 4; i += 1) await s.fire('error');
  await s.fire('playing');
  for (let i = 0; i < 4; i += 1) await s.fire('error');
  assert.equal(s.next.clicks, 8);
  assert.equal(s.audio.pauses, 0);
});

test('Arayüz dili İngilizceyse bildirim İngilizcedir', async () => {
  const s = setup({ lang: 'en' });
  await s.fire('error');
  assert.match(s.toasts[0].message, /^Couldn't play "Şarkı": its file was not found/);
});

const LOCAL_DEFAULT = 'http://tauri.localhost/__media/C%3A%5Cbg%5Cbackground.mp4';
const REMOTE_12 = 'https://pub.example.r2.dev/background12.mp4';

test('İndirilemeyen arka plan videosu yerine diskteki varsayılan gösterilir', () => {
  const s = setup({ backgroundUrls: { default: LOCAL_DEFAULT, video12: REMOTE_12 } });
  s.video.src = REMOTE_12;
  s.fireVideo('error');
  assert.equal(s.video.src, LOCAL_DEFAULT);
  assert.equal(s.video.style.display, '');
  assert.equal(s.image.hidden, true);
  assert.equal(s.video.plays, 1);
  assert.match(s.toasts[0].message, /varsayılan arka plan gösteriliyor/);
  // Aynı video yeniden denenip yine yüklenemezse bildirim tekrarlanmaz.
  s.video.src = REMOTE_12;
  s.fireVideo('error');
  assert.equal(s.video.src, LOCAL_DEFAULT);
  assert.equal(s.toasts.length, 1);
});

test('Varsayılan video da yüklenemezse döngüye girmeden gizlenir', () => {
  const s = setup({ backgroundUrls: { default: LOCAL_DEFAULT } });
  s.video.src = LOCAL_DEFAULT;
  s.fireVideo('error');
  assert.equal(s.video.style.display, 'none');
  assert.equal(s.image.hidden, false);
  assert.equal(s.toasts.length, 0);
});

test('Varsayılan video diskte değilse eskisi gibi gizlenir', () => {
  const s = setup({ backgroundUrls: { default: 'https://pub.example.r2.dev/background.mp4' } });
  s.video.src = REMOTE_12;
  s.fireVideo('error');
  assert.equal(s.video.style.display, 'none');
});

test('Şarkı videosu hatasında varsayılan arka plana geçilmez', () => {
  const s = setup({ backgroundUrls: { default: LOCAL_DEFAULT } });
  s.video.dataset.trackVideo = '1';
  s.video.src = 'http://tauri.localhost/__media/sarki.mp4';
  s.fireVideo('error');
  assert.equal(s.video.style.display, 'none');
});
