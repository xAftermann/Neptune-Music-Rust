const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

test('indirme tamamlandığında kullanıcı duraklattıysa oynatma kendiliğinden başlamaz', async () => {
  const events = new Map();
  let onDownloaded;
  let playCalls = 0;
  const audio = {
    currentTime: 12, duration: 120, paused: true,
    removeAttribute() {}, load() {},
    addEventListener(name, handler) { events.set(name, handler); },
    play() { playCalls++; return Promise.resolve(); }
  };
  const currentTrack = { id: 'stream-id', streaming: true };
  const context = {
    document: { getElementById: () => audio },
    window: {
      neptune: { onStreamDownloaded: (handler) => { onDownloaded = handler; }, toFileUrl: (value) => `file://${value}` },
      __neptuneCurrentTrack: currentTrack
    }
  };
  const source = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/stream-playback-fallback.js'), 'utf8');
  vm.runInNewContext(source, context);
  onDownloaded({ tempId: 'stream-id', track: { id: 'local-id', filePath: 'song.opus' } });
  events.get('loadedmetadata')();
  assert.equal(audio.src, 'file://song.opus');
  assert.equal(playCalls, 0);
});
