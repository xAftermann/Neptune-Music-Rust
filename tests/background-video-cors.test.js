'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const html = fs.readFileSync(path.join(__dirname, '..', 'dist', 'renderer', 'index.html'), 'utf8');

// R2 sunucusu Access-Control-Allow-Origin göndermiyor; crossorigin özniteliği olan video uzak
// yedek adresten hiç oynamıyordu (MEDIA_ERR_SRC_NOT_SUPPORTED). Videonun pikselleri okunmadığı için
// CORS gerekmez.
test('arka plan videosu uzak yedek adresten oynayabilsin diye crossorigin taşımaz', () => {
  const tag = html.match(/<video id="bg-video"[^>]*>/);
  assert.ok(tag, 'bg-video etiketi bulunmalıdır');
  assert.doesNotMatch(tag[0], /crossorigin/i);
  assert.match(tag[0], /\bmuted\b/);
});
