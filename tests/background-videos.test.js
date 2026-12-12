const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { execFileSync } = require('node:child_process');

const root = path.join(__dirname, '..');
const assets = path.join(root, 'dist', 'renderer', 'assets');
const misc = fs.readFileSync(path.join(root, 'src-tauri', 'src', 'misc.rs'), 'utf8');
const listed = [...misc.matchAll(/\("(\w+)", "(background\d*\.mp4)", (\d+)\)/g)].map((m) => ({ id: m[1], file: m[2], size: Number(m[3]) }));

test('Arka plan video listesindeki boyutlar dosyalarla aynıdır', () => {
  assert.equal(listed.length, 15);
  for (const v of listed) {
    assert.equal(fs.statSync(path.join(assets, v.file)).size, v.size, v.file);
  }
});

test('Yeni arka plan videoları sessiz ve en fazla 30 kare/sn', (t) => {
  let ffmpeg;
  try { ffmpeg = require('ffmpeg-static'); } catch { ffmpeg = null; }
  if (!ffmpeg || !fs.existsSync(ffmpeg)) return t.skip('ffmpeg bulunamadı');
  for (const n of [11, 12, 13, 14, 15]) {
    const file = path.join(assets, `background${n}.mp4`);
    let info = '';
    try { execFileSync(ffmpeg, ['-hide_banner', '-i', file], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }); } catch (e) { info = String(e.stderr || ''); }
    assert.doesNotMatch(info, /Audio:/, `background${n}.mp4 ses akışı taşımamalı`);
    const fps = Number((info.match(/(\d+(?:\.\d+)?) fps/) || [])[1]);
    assert.ok(fps > 0 && fps <= 30, `background${n}.mp4 kare hızı ${fps}`);
  }
});
