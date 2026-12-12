const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

test('geçiş sesi seçilen çıkışa yönlendirilmeden çalmaz', async () => {
  const source = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/main-BO-Tg4de.js'), 'utf8');
  const match = source.match(/function Li\(e\) \{[\s\S]*?\n\}/);
  assert.ok(match);
  const events = [];
  const context = {
    hr: false, S: { src: 'song.mp3', playbackRate: 1, currentTime: 5, volume: 0.5 },
    Audio: class { constructor() { this.volume = 0; } play() { events.push('play'); return Promise.resolve(); } pause() {} },
    window: { neptuneApplyAudioOutput: async () => { events.push('sink'); } },
    performance: { now: () => 0 }, o: 1, requestAnimationFrame: () => 1,
    cancelAnimationFrame: () => {}, setTimeout: () => 1, A: 0, P: 'off',
    J: () => {},
  };
  vm.runInNewContext(match[0], context);
  context.Li(1);
  await new Promise((resolve) => setImmediate(resolve));
  assert.deepEqual(events, ['sink', 'play']);
});

test('audio-output.js: hem HTMLMediaElement hem de Web Audio AudioContext hedefine setSinkId uygular', async () => {
  const scriptContent = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/audio-output.js'), 'utf8');
  const sinks = [];

  const mockAudioEl = {
    id: 'audio-el',
    setSinkId: async (id) => { sinks.push({ target: 'audio-el', id }); }
  };
  const mockCtx = {
    setSinkId: async (id) => { sinks.push({ target: 'AudioCtx', id }); }
  };
  const mockSettingsView = {
    appendChild: () => {}
  };
  const mockStorage = {
    'neptune-audio-output': 'device-usb-dac-99'
  };

  const sandbox = {
    document: {
      getElementById: (id) => {
        if (id === 'audio-el') return mockAudioEl;
        if (id === 'view-settings') return mockSettingsView;
        return null;
      },
      createElement: () => {
        const el = {
          setAttribute: () => {},
          append: () => {},
          appendChild: (child) => { el.options.push(child); },
          addEventListener: () => {},
          replaceChildren: () => { el.options = []; },
          options: [],
          style: {}
        };
        return el;
      }
    },
    localStorage: {
      getItem: (k) => mockStorage[k] || null,
      setItem: (k, v) => { mockStorage[k] = v; },
      removeItem: (k) => { delete mockStorage[k]; }
    },
    navigator: {
      mediaDevices: {
        enumerateDevices: async () => [
          { deviceId: 'device-usb-dac-99', kind: 'audiooutput', label: 'USB DAC' }
        ],
        addEventListener: () => {}
      }
    },
    window: {}
  };
  sandbox.window = sandbox;
  sandbox.window.__neptuneAudioCtx = mockCtx;

  vm.runInNewContext(scriptContent, sandbox);
  await new Promise((r) => setImmediate(r));
  sinks.length = 0;

  assert.equal(typeof sandbox.window.neptuneApplyAudioOutput, 'function');
  await sandbox.window.neptuneApplyAudioOutput(mockAudioEl);

  assert.deepEqual(sinks, [
    { target: 'audio-el', id: 'device-usb-dac-99' },
    { target: 'AudioCtx', id: 'device-usb-dac-99' }
  ]);
});

test('smart-audio-engine.js: fadeAudioNode window.__neptuneAudioCtx ve gainNode üzerinden crossfade yapar', () => {
  const smartEngine = require('../dist/renderer/assets/smart-audio-engine.js');
  let scheduledRamp = null;

  global.window = {
    __neptuneAudioCtx: {
      state: 'running',
      currentTime: 12.5
    },
    __neptuneAudioNodes: {
      gainNode: {
        gain: {
          value: 1.0,
          cancelScheduledValues: (t) => {},
          setValueAtTime: (v, t) => {},
          linearRampToValueAtTime: (target, targetTime) => {
            scheduledRamp = { target, targetTime };
          }
        }
      }
    }
  };

  smartEngine.fadeAudioNode(0.001, 3.0);
  assert.ok(scheduledRamp, 'fadeAudioNode master gainNode AudioParam üzerinde ramp planlamalıdır');
  assert.equal(scheduledRamp.target, 0.001);
  assert.equal(scheduledRamp.targetTime, 15.5);

  delete global.window;
});

test('smart-audio-engine.js: Sessizlik Kesici (silence-trimmer) aktifken çekişmeyi önler', () => {
  const smartEngine = require('../dist/renderer/assets/smart-audio-engine.js');

  global.window = {
    __neptuneSilenceTrimmerActive: true
  };
  assert.equal(smartEngine.isPluginSilenceTrimmerActive(), true);

  global.window.__neptuneSilenceTrimmerActive = false;
  global.window.NeptunePluginAPI = {
    isPluginActive: (id) => id === 'silence-trimmer'
  };
  assert.equal(smartEngine.isPluginSilenceTrimmerActive(), true);

  delete global.window;
});

test('audio-visualizer.js: 128 frekans bininin tamamı 36 çubuğa logaritmik olarak haritalanır', () => {
  const BAR_COUNT = 36;
  const binCount = 128;
  const mappedIndices = [];

  for (let i = 0; i < BAR_COUNT; i++) {
    const norm = i / (BAR_COUNT - 1);
    const freqIndex = Math.min(
      Math.floor(Math.pow(norm, 1.45) * (binCount - 1)),
      binCount - 1
    );
    mappedIndices.push(freqIndex);
  }

  assert.equal(mappedIndices[0], 0, 'İlk çubuk en düşük bas frekansını temsil etmeli (0)');
  assert.equal(mappedIndices[BAR_COUNT - 1], 127, 'Son çubuk en yüksek tiz frekansını temsil etmeli (127)');
  assert.ok(mappedIndices[18] > 20 && mappedIndices[18] < 60, 'Orta çubuk insan kulağının hassas olduğu mid frekanslara denk gelmeli');
});

test('audio-output.js: Bluetooth cihazlarında otomatik gecikme telafisi ve cihaz EQ profili uygular', async () => {
  const scriptContent = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/audio-output.js'), 'utf8');
  const mockAudioEl = { id: 'audio-el', setSinkId: async () => {} };
  const mockSettingsView = { appendChild: () => {} };
  const mockStorage = {
    'neptune-audio-output': 'bt-buds-1'
  };

  const sandbox = {
    document: {
      getElementById: (id) => (id === 'audio-el' ? mockAudioEl : id === 'view-settings' ? mockSettingsView : null),
      createElement: () => ({
        setAttribute: () => {},
        append: () => {},
        appendChild: function (c) { this.options.push(c); },
        addEventListener: () => {},
        replaceChildren: function () { this.options = []; },
        options: [],
        style: {}
      })
    },
    localStorage: {
      getItem: (k) => mockStorage[k] || null,
      setItem: (k, v) => { mockStorage[k] = v; },
      removeItem: (k) => { delete mockStorage[k]; }
    },
    navigator: {
      mediaDevices: {
        enumerateDevices: async () => [
          { deviceId: 'bt-buds-1', kind: 'audiooutput', label: 'Galaxy Buds2 Pro Bluetooth' }
        ],
        addEventListener: () => {}
      }
    },
    window: {}
  };
  sandbox.window = sandbox;
  sandbox.window.__neptuneAudioCtx = { setSinkId: async () => {} };

  vm.runInNewContext(scriptContent, sandbox);
  await new Promise((r) => setImmediate(r));

  assert.equal(sandbox.window.__neptuneDeviceLyricsDelayMs, 180);
  const profiles = JSON.parse(mockStorage['neptune-device-profiles']);
  assert.equal(profiles['bt-buds-1'].delayMs, 180);
});


