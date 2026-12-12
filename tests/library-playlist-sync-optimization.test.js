const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function loadPlaylists(initial) {
  const state = { playlists: structuredClone(initial) };
  class Store {
    get(key) { return structuredClone(state[key]); }
    set(key, value) { state[key] = structuredClone(value); }
  }
  const module = { exports: {} };
  vm.runInNewContext(source, {
    module,
    require(id) {
      if (id === 'uuid') return { v4: () => 'uuid-' + Math.random().toString(36).slice(2, 8) };
      if (id === 'crypto') return require('node:crypto');
      if (id === 'fs') return require('node:fs');
      if (id === 'path') return require('node:path');
      throw new Error(id);
    }
  });
  return { playlists: module.exports, state };
}




test('Preload ve Renderer: onPlaylistsChanged ve reaktif olay dinleyicileri tanımlıdır', () => {
  const preloadSource = fs.readFileSync(path.join(__dirname, '..', 'src-tauri', 'bridge', 'neptune-api.js'), 'utf8');
  assert.ok(preloadSource.includes('onPlaylistsChanged:'), 'preload.js içinde onPlaylistsChanged bulunmalıdır');
  assert.ok(preloadSource.includes("ipcRenderer.on('playlists:changed'"), 'preload.js playlists:changed dinlemelidir');

  const mainAsset = fs.readFileSync(path.join(__dirname, '..', 'dist/renderer/assets/main-BO-Tg4de.js'), 'utf8');
  assert.ok(mainAsset.includes('window.neptune.onPlaylistsChanged'), 'main-BO-Tg4de.js onPlaylistsChanged dinlemelidir');
  assert.ok(mainAsset.includes('neptune:playlists-refresh'), 'main-BO-Tg4de.js neptune:playlists-refresh dinlemelidir');
  assert.ok(mainAsset.includes('neptune:library-refresh'), 'main-BO-Tg4de.js neptune:library-refresh dinlemelidir');

  // Sekme geçişinde Z() ve H() çağrılması kontrolü
  assert.ok(mainAsset.includes('(ja(), da(), ka(), ca(), Z())'), 'Çalma listeleri sekmesine geçişte Z() çağrılmalıdır');
  assert.ok(mainAsset.includes('(Rr(), H())'), 'Kütüphane sekmesine geçişte H() çağrılmalıdır');

  // history-actions ve share-center refresh yayını kontrolü
  const historySource = fs.readFileSync(path.join(__dirname, '..', 'dist/renderer/assets/history-actions.js'), 'utf8');
  assert.ok(historySource.includes("dispatchEvent(new CustomEvent('neptune:playlists-refresh'"), 'history-actions.js playlist eklendiğinde refresh yayını yapmalıdır');

  const shareSource = fs.readFileSync(path.join(__dirname, '..', 'dist/renderer/assets/share-center.js'), 'utf8');
  assert.ok(shareSource.includes("dispatchEvent(new CustomEvent('neptune:playlists-refresh'"), 'share-center.js import sonrası playlist refresh yayını yapmalıdır');
});
