const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const root = path.join(__dirname, '..');





test('lyrics video katmanı ikinci video ve periyodik IPC taraması oluşturmaz', () => {
  const source = fs.readFileSync(path.join(root, 'dist', 'renderer', 'assets', 'lyrics-video-background.js'), 'utf8');
  assert.doesNotMatch(source, /createElement\(['"]video['"]\)/);
  assert.doesNotMatch(source, /setInterval/);
  assert.doesNotMatch(source, /getLibrary|getPlaylists/);
});

test('AI ayar paneli eklendikten sonra polling zamanlayıcısını kapatır', () => {
  const source = fs.readFileSync(path.join(root, 'dist', 'renderer', 'assets', 'ai-settings.js'), 'utf8');
  assert.match(source, /clearInterval/);
});



