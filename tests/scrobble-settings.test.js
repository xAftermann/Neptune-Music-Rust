'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const read = (...parts) => fs.readFileSync(path.join(__dirname, '..', ...parts), 'utf8');

test('köprüdeki dinleme kaydı kanalları Rust tarafında karşılanır', () => {
  const bridge = read('src-tauri', 'bridge', 'neptune-api.js');
  const rust = read('src-tauri', 'src', 'scrobble.rs');
  const ipc = read('src-tauri', 'src', 'ipc.rs');
  assert.ok(ipc.includes('c.starts_with("scrobble:")'), 'ipc.rs scrobble: kanallarını yönlendirmelidir');
  const channels = [...bridge.matchAll(/invoke\('(scrobble:[A-Za-z]+)'/g)].map((m) => m[1]);
  assert.ok(channels.length >= 6, 'köprü tüm dinleme kaydı işlemlerini sunmalıdır');
  for (const channel of channels) {
    assert.ok(rust.includes(`"${channel}"`), `${channel} Rust tarafında bulunmalıdır`);
  }
});

test('ayar sayfası betiği yüklenir ve kayıtlı anahtarı geri okumaz', () => {
  const html = read('dist', 'renderer', 'index.html');
  assert.ok(html.includes('./assets/scrobble-settings.js'));
  const script = read('dist', 'renderer', 'assets', 'scrobble-settings.js');
  assert.match(script, /type="password"/, 'gizli alanlar parola alanı olmalıdır');
  assert.ok(!/\.value\s*=\s*(s|status|settings)\./.test(script), 'kayıtlı anahtarlar alanlara geri yazılmamalıdır');
});

test('anahtarlar settings.json ve yerel API anlık görüntüsüne girmez', () => {
  const settings = read('src-tauri', 'src', 'settings.rs');
  for (const key of ['listenbrainzToken', 'lastfmSecret', 'lastfmSession']) {
    assert.ok(!settings.includes(key), `${key} ayar anlık görüntüsünde bulunmamalıdır`);
  }
});

test('oynatıcı bilgisi albüm adını Rust tarafına iletir', () => {
  const main = read('dist', 'renderer', 'assets', 'main-BO-Tg4de.js');
  assert.match(main, /discordNowPlaying\(\{[\s\S]{0,400}album: e\.album/);
});
