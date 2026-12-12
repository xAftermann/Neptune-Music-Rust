'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const read = (...parts) => fs.readFileSync(path.join(__dirname, '..', ...parts), 'utf8');

test('köprü ve Rust tarafı aynı bırakma iletisini kullanır', () => {
  const shim = read('src-tauri', 'bridge', 'ipc-shim.js');
  const rust = read('src-tauri', 'src', 'file_drop.rs');
  const message = rust.match(/pub const MESSAGE: &str = "([^"]+)"/)[1];
  assert.ok(shim.includes(`postMessageWithAdditionalObjects('${message}'`), 'Köprü Rust ile aynı iletiyi göndermelidir');
  assert.match(rust, /"files:dropped"/);
  assert.ok(shim.includes("rawIpcRenderer.on('files:dropped'"));
});

test('bırakılan dosya yolları arayüzün mevcut bırakma işleyicisine yapay drop olayıyla iletilir', () => {
  const shim = read('src-tauri', 'bridge', 'ipc-shim.js');
  const events = [];
  const listeners = {};
  let posted = null;
  const document = {
    addEventListener: (type, fn, capture) => { listeners[type] = { fn, capture }; },
    dispatchEvent: (event) => { events.push(event); return true; }
  };
  const channels = {};
  class FakeEvent { constructor(type) { this.type = type; } }
  const snippet = shim.slice(shim.indexOf('// Dosya bırakma:'));
  new Function('document', 'window', 'rawIpcRenderer', 'Event', 'Array', snippet)(
    document,
    { chrome: { webview: { postMessageWithAdditionalObjects: (message, files) => { posted = { message, files }; } } } },
    { on: (channel, fn) => { channels[channel] = fn; } },
    FakeEvent,
    Array
  );

  assert.equal(listeners.drop.capture, true, 'Bırakma dinleyicisi yakalama aşamasında olmalıdır');
  listeners.drop.fn({ dataTransfer: { files: [{ name: 'a.mp3' }] } });
  assert.equal(posted.message, 'neptune:file-drop');
  assert.equal(posted.files.length, 1);

  posted = null;
  listeners.drop.fn({ dataTransfer: { files: [] } });
  assert.equal(posted, null, 'Dosyasız bırakmada ileti gönderilmemelidir');
  listeners.drop.fn({ __neptuneSynthetic: true, dataTransfer: { files: [{ name: 'a.mp3' }] } });
  assert.equal(posted, null, 'Yapay olay yeniden gönderilmemelidir (döngü olmaz)');

  channels['files:dropped']({}, { paths: ['C:\\Muzik\\a.mp3', '', 5] });
  assert.equal(events.length, 1);
  assert.equal(events[0].type, 'drop');
  assert.equal(events[0].__neptuneSynthetic, true);
  assert.deepEqual(events[0].dataTransfer.files, [{ path: 'C:\\Muzik\\a.mp3', name: 'a.mp3' }]);
  channels['files:dropped']({}, { paths: [] });
  assert.equal(events.length, 1, 'Boş yol listesi olay üretmemelidir');
});
