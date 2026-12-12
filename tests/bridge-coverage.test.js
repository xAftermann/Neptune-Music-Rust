const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const root = path.join(__dirname, '..');
const read = (...p) => fs.readFileSync(path.join(root, ...p), 'utf8');
const bridgeDir = path.join(root, 'src-tauri', 'bridge');
const bridge = fs.readdirSync(bridgeDir).filter((f) => f.endsWith('.js')).map((f) => read('src-tauri', 'bridge', f)).join('\n');
const api = read('src-tauri', 'bridge', 'neptune-api.js');
const rust = fs.readdirSync(path.join(root, 'src-tauri', 'src')).filter((f) => f.endsWith('.rs')).map((f) => read('src-tauri', 'src', f)).join('\n');

function rendererSources() {
  const dirs = [path.join(root, 'dist', 'renderer', 'assets'), path.join(root, 'dist', 'renderer')];
  const out = [];
  for (const dir of dirs) {
    for (const f of fs.readdirSync(dir)) {
      if (/\.(js|html)$/.test(f)) out.push(fs.readFileSync(path.join(dir, f), 'utf8'));
    }
  }
  return out.join('\n');
}

// R9'daki güncelleme ayarı hatası ve "Şarkı Tanı > bağlantıdan tanı" bu yüzden çalışmıyordu:
// arayüz köprüde olmayan bir işlevi çağırıyordu.
test('Arayüzün çağırdığı her window.neptune işlevi köprüde tanımlıdır', () => {
  const used = new Set([...rendererSources().matchAll(/\bneptune\??\.([A-Za-z0-9_]+)/g)].map((m) => m[1]));
  const defined = new Set([
    ...[...api.matchAll(/^\s+(?:async\s+)?([A-Za-z0-9_]+)\s*(?::|\()/gm)].map((m) => m[1]),
    ...[...api.matchAll(/^\s+([A-Za-z0-9_]+),?\s*$/gm)].map((m) => m[1])
  ]);
  const missing = [...used].filter((name) => !defined.has(name)).sort();
  assert.deepEqual(missing, []);
});

test('Köprüdeki her IPC kanalının arka uçta işleyicisi vardır', () => {
  const channels = new Set([...bridge.matchAll(/ipcRenderer\.(?:invoke|send)\('([^']+)'/g)].map((m) => m[1]));
  const missing = [...channels].filter((c) => !rust.includes(`"${c}"`)).sort();
  assert.ok(channels.size > 150);
  assert.deepEqual(missing, []);
});
