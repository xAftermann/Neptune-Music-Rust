const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function deferred() {
  let resolve;
  const promise = new Promise((yes) => { resolve = yes; });
  return { promise, resolve };
}

test('sonraki şarkıya geçilince önceki şarkının geç inen videosu gösterilmez', async () => {
  const listeners = new Map();
  const audio = {
    src: 'file:///C:/music/a.opus', currentSrc: '', currentTime: 1, playbackRate: 1, paused: false,
    addEventListener(name, callback) { listeners.set(name, callback); }
  };
  const video = {
    src: '', style: {}, currentTime: 0,
    addEventListener() {}, pause() {}, play: async () => {}
  };
  const image = { src: '', hidden: true };
  const videos = { a: deferred(), b: deferred() };
  const tracks = [
    { id: 'a', filePath: 'C:\\music\\a.opus', cover: 'a.jpg', sourceUrl: 'https://youtube.com/a' },
    { id: 'b', filePath: 'C:\\music\\b.opus', cover: 'b.jpg', sourceUrl: 'https://youtube.com/b' }
  ];
  const script = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/track-video-background.js'), 'utf8');
  vm.runInNewContext(script, {
    document: {
      getElementById(id) { return { 'audio-el': audio, 'bg-video': video, 'bg-image': image }[id]; },
      querySelector: () => null, addEventListener() {}
    },
    window: { neptune: {
      getSettings: async () => ({ trackVideoDownload: true }),
      getLibrary: async () => tracks, getPlaylists: async () => [],
      ensureTrackVideo: (id) => videos[id].promise,
      toFileUrl: (value) => value
    } },
    URL, decodeURIComponent, console
  });
  listeners.get('loadedmetadata')();
  await new Promise((resolve) => setImmediate(resolve));
  audio.src = 'file:///C:/music/b.opus';
  listeners.get('loadedmetadata')();
  await new Promise((resolve) => setImmediate(resolve));
  videos.a.resolve('a.mp4');
  await new Promise((resolve) => setImmediate(resolve));
  assert.notEqual(video.src, 'a.mp4');
  videos.b.resolve('b.mp4');
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(video.src, 'b.mp4');
});

test('trackVideoAutoSwitch kapalıyken şarkı videosuna geçiş yapılmaz ve varsayılan videoda kalınır', async () => {
  const listeners = new Map();
  const audio = {
    src: 'file:///C:/music/a.opus', currentSrc: '', currentTime: 1, playbackRate: 1, paused: false,
    addEventListener(name, callback) { listeners.set(name, callback); }
  };
  const video = {
    src: 'file:///default-loop.mp4', style: {}, currentTime: 0,
    addEventListener() {}, pause() {}, play: async () => {}
  };
  const image = { src: '', hidden: true };
  let ensureCalled = false;
  const tracks = [
    { id: 'a', filePath: 'C:\\music\\a.opus', cover: 'a.jpg', sourceUrl: 'https://youtube.com/a' }
  ];
  const script = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/track-video-background.js'), 'utf8');
  vm.runInNewContext(script, {
    document: {
      getElementById(id) { return { 'audio-el': audio, 'bg-video': video, 'bg-image': image }[id]; },
      querySelector: () => null, addEventListener() {}
    },
    window: { neptune: {
      getSettings: async () => ({ trackVideoAutoSwitch: false, trackVideoDownload: true }),
      getLibrary: async () => tracks, getPlaylists: async () => [],
      ensureTrackVideo: async () => { ensureCalled = true; return 'a.mp4'; },
      toFileUrl: (value) => value
    } },
    URL, decodeURIComponent, console
  });
  listeners.get('loadedmetadata')();
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(ensureCalled, false);
  assert.equal(video.src, 'file:///default-loop.mp4');
});

test('trackVideoAutoDownload kapalıyken şarkı videosu indirilmez', async () => {
  const listeners = new Map();
  const audio = {
    src: 'file:///C:/music/a.opus', currentSrc: '', currentTime: 1, playbackRate: 1, paused: false,
    addEventListener(name, callback) { listeners.set(name, callback); }
  };
  const video = {
    src: 'file:///default.mp4', style: {}, currentTime: 0,
    addEventListener() {}, pause() {}, play: async () => {}
  };
  const image = { src: '', hidden: true };
  let ensureCalled = false;
  const tracks = [
    { id: 'a', filePath: 'C:\\music\\a.opus', cover: 'a.jpg', sourceUrl: 'https://youtube.com/a' }
  ];
  const script = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/track-video-background.js'), 'utf8');
  vm.runInNewContext(script, {
    document: {
      getElementById(id) { return { 'audio-el': audio, 'bg-video': video, 'bg-image': image }[id]; },
      querySelector: () => null, addEventListener() {}
    },
    window: { neptune: {
      getSettings: async () => ({ trackVideoAutoDownload: false, trackVideoDownload: false }),
      getLibrary: async () => tracks, getPlaylists: async () => [],
      ensureTrackVideo: async () => { ensureCalled = true; return 'a.mp4'; },
      toFileUrl: (value) => value
    } },
    URL, decodeURIComponent, console
  });
  listeners.get('loadedmetadata')();
  await new Promise((resolve) => setImmediate(resolve));
  assert.equal(ensureCalled, false);
});
