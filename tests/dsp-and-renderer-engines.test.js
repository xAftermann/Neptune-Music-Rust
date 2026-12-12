'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');
const vm = require('node:vm');

const rootDir = path.join(__dirname, '..');




test('game-mode: Oyun Modu açıldığında arka plan videolarını duraklatır ve kapatıldığında devam ettirir', async () => {
  const source = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'game-mode.js'), 'utf8');

  const createVideoMock = () => ({
    paused: false,
    pauseCalled: 0,
    playCalled: 0,
    pause() { this.paused = true; this.pauseCalled++; },
    play() { this.paused = false; this.playCalled++; return Promise.resolve(); }
  });

  const bgVideo = createVideoMock();
  const trackBgVideo = createVideoMock();
  const lyricsBgVideo = createVideoMock();
  const gameToggle = { checked: false, listeners: {}, addEventListener(e, fn) { this.listeners[e] = fn; } };
  const bodyClasses = new Set();
  const savedSettings = [];
  const dispatchedEvents = [];

  const fakeWindow = {
    showToast: () => {},
    dispatchEvent: (evt) => dispatchedEvents.push(evt),
    neptune: {
      getSettings: async () => ({ gameModeEnabled: false, smartTitleClean: true }),
      setSettings: (patch) => savedSettings.push(patch)
    }
  };

  const fakeDocument = {
    readyState: 'complete',
    body: {
      classList: {
        add: (c) => bodyClasses.add(c),
        remove: (c) => bodyClasses.delete(c)
      },
      appendChild: () => {}
    },
    getElementById: (id) => {
      if (id === 'game-mode-toggle') return gameToggle;
      if (id === 'bg-video') return bgVideo;
      if (id === 'track-bg-video') return trackBgVideo;
      if (id === 'lyrics-bg-video') return lyricsBgVideo;
      return null;
    }
  };

  vm.runInNewContext(source, {
    window: fakeWindow,
    document: fakeDocument,
    CustomEvent: class { constructor(type, init) { this.type = type; this.detail = init?.detail; } },
    setTimeout,
    console
  });

  await new Promise((r) => setTimeout(r, 10));
  assert.equal(fakeWindow.__neptuneIsGameMode(), false);

  // Oyun modunu aç
  fakeWindow.__neptuneToggleGameMode();
  assert.equal(fakeWindow.__neptuneIsGameMode(), true);
  assert.equal(bodyClasses.has('game-mode-active'), true);
  assert.equal(bgVideo.paused, true);
  assert.equal(trackBgVideo.paused, true);
  assert.equal(lyricsBgVideo.paused, true);
  assert.equal(savedSettings.at(-1).gameModeEnabled, true);
  assert.equal(dispatchedEvents.at(-1).detail.enabled, true);

  // Oyun modunu kapat
  fakeWindow.__neptuneToggleGameMode();
  assert.equal(fakeWindow.__neptuneIsGameMode(), false);
  assert.equal(bodyClasses.has('game-mode-active'), false);
  assert.equal(bgVideo.paused, false);
  assert.equal(savedSettings.at(-1).gameModeEnabled, false);
});

test('chameleon-theme: Kapak görselinden doygun rengi çıkarır ve kapatıldığında renkleri sıfırlar', async () => {
  const source = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'chameleon-theme.js'), 'utf8');

  const rootProps = {};
  const aura = { style: { background: '' } };
  const coverImg = {
    src: 'https://example.com/cover1.jpg',
    complete: true,
    naturalWidth: 300,
    addEventListener: () => {}
  };

  // Canlı turuncu-kırmızı pikseller döndüren sahte 16x16 canvas
  const pixelData = new Uint8ClampedArray(16 * 16 * 4);
  for (let i = 0; i < pixelData.length; i += 4) {
    pixelData[i] = 240;     // R
    pixelData[i + 1] = 80;  // G
    pixelData[i + 2] = 40;  // B
    pixelData[i + 3] = 255; // A
  }

  const fakeCanvas = {
    width: 16,
    height: 16,
    getContext: () => ({
      clearRect: () => {},
      drawImage: () => {},
      getImageData: () => ({ data: pixelData })
    })
  };

  const fakeWindow = {
    neptune: {
      getSettings: async () => ({ chameleonThemeEnabled: true }),
      setSettings: () => {},
      onSettingsChanged: () => {}
    }
  };

  const fakeDocument = {
    readyState: 'complete',
    documentElement: {
      style: {
        setProperty: (k, v) => { rootProps[k] = v; },
        removeProperty: (k) => { delete rootProps[k]; }
      }
    },
    createElement: (tag) => (tag === 'canvas' ? fakeCanvas : {}),
    getElementById: (id) => {
      if (id === 'cover-img') return coverImg;
      if (id === 'ambient-aura') return aura;
      return null;
    }
  };

  vm.runInNewContext(source, {
    window: fakeWindow,
    document: fakeDocument,
    MutationObserver: class { observe() {} },
    setInterval: () => {},
    Math
  });

  await new Promise((r) => setTimeout(r, 15));

  assert.equal(rootProps['--chameleon-accent'], '#f05028');
  assert.ok(rootProps['--chameleon-glow'].includes('240, 80, 40'));
  assert.ok(aura.style.background.includes('240, 80, 40'));

  // Kapatıldığında temizlenmeli
  fakeWindow.__neptuneSetChameleonEnabled(false);
  assert.equal(rootProps['--chameleon-accent'], undefined);
  assert.equal(aura.style.background, '');
});
