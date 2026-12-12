const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const bridge = fs.readFileSync(path.join(__dirname, '..', 'src-tauri', 'bridge', 'neptune-api.js'), 'utf8');
const start = bridge.indexOf('const ORDERED_CHANNELS');
const end = bridge.indexOf('\nconst ipcRenderer');
const snippet = bridge.slice(start, end);

function load(delays) {
  const handled = [];
  let call = 0;
  const rawIpcRenderer = {
    invoke(channel, value) {
      const delay = delays[call++ % delays.length];
      return new Promise((resolve, reject) => setTimeout(() => {
        handled.push(`${channel}=${value}`);
        if (value === 'hata') reject(new Error('başarısız'));
        else resolve(value);
      }, delay));
    }
  };
  const ctx = { rawIpcRenderer, Promise, Map, Set };
  vm.runInNewContext(`${snippet}\nthis.invokeInOrder = invokeInOrder;`, ctx);
  return { invoke: (channel, value) => ctx.invokeInOrder(channel, [value]), handled };
}

test('Ayar yazımları gönderildikleri sırayla işlenir', async () => {
  // İlk yazım en yavaş: sırasız işlenseydi son kaydedilen değer eski olurdu.
  const { invoke, handled } = load([40, 5, 20, 1]);
  await Promise.all(['video9', 'video10', 'video11', 'video8'].map((v) => invoke('settings:set', v)));
  assert.deepEqual(handled, ['settings:set=video9', 'settings:set=video10', 'settings:set=video11', 'settings:set=video8']);
});

test('Başarısız bir yazım sonrakileri durdurmaz', async () => {
  const { invoke, handled } = load([10, 1]);
  const first = invoke('settings:set', 'hata');
  const second = invoke('settings:set', 'tamam');
  await assert.rejects(first, /başarısız/);
  assert.equal(await second, 'tamam');
  assert.deepEqual(handled, ['settings:set=hata', 'settings:set=tamam']);
});

test('Diğer kanallar beklemeden paralel çalışır', async () => {
  const { invoke, handled } = load([30, 1]);
  await Promise.all([invoke('library:get', 'a'), invoke('library:get', 'b')]);
  assert.deepEqual(handled, ['library:get=b', 'library:get=a']);
});

test('Köprü invoke çağrısı sıralı yolu kullanır', () => {
  assert.ok(start > 0 && end > start);
  assert.match(bridge, /return await invokeInOrder\(channel, args\);/);
});
