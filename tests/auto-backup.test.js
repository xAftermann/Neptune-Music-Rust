'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const read = (...parts) => fs.readFileSync(path.join(__dirname, '..', ...parts), 'utf8');

test('köprüdeki otomatik yedek kanalları Rust tarafında karşılanır', () => {
  const bridge = read('src-tauri', 'bridge', 'neptune-api.js');
  const rust = read('src-tauri', 'src', 'auto_backup.rs');
  const ipc = read('src-tauri', 'src', 'ipc.rs');
  assert.ok(ipc.includes('c.starts_with("autoBackup:")'));
  const channels = [...bridge.matchAll(/invoke\('(autoBackup:[A-Za-z]+)'/g)].map((m) => m[1]);
  assert.ok(channels.length >= 4);
  for (const channel of channels) assert.ok(rust.includes(`"${channel}"`), `${channel} Rust tarafında bulunmalıdır`);
});

test('otomatik yedek ve istatistik kartları sayfaya eklenir', () => {
  const html = read('dist', 'renderer', 'index.html');
  for (const file of ['auto-backup-settings.js', 'stats-export.js', 'scrobble-settings.js']) {
    assert.ok(html.includes(`./assets/${file}`), `${file} index.html içinde yüklenmelidir`);
    assert.ok(fs.existsSync(path.join(__dirname, '..', 'dist', 'renderer', 'assets', file)));
  }
});

test('otomatik yedek oturum bilgilerini bulut klasörüne yazmaz', () => {
  const rust = read('src-tauri', 'src', 'auto_backup.rs');
  for (const key of ['discordBotToken', 'discordAuth', 'localApiToken']) {
    assert.ok(rust.includes(`"${key}"`), `${key} yedekten çıkarılmalıdır`);
  }
  assert.ok(rust.includes('strip_secrets(&mut backup)'));
});
