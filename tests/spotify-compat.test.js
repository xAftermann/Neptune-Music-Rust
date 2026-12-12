'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const root = path.join(__dirname, '..');
const read = (...parts) => fs.readFileSync(path.join(root, ...parts), 'utf8');

const ROUTES = [
  'GET /v1/me',
  'GET /v1/me/player',
  'GET /v1/me/player/currently-playing',
  'GET /v1/me/player/devices',
  'GET /v1/me/player/recently-played',
  'PUT /v1/me/player/play',
  'PUT /v1/me/player/pause',
  'POST /v1/me/player/next',
  'POST /v1/me/player/previous',
  'PUT /v1/me/player/seek',
  'PUT /v1/me/player/volume',
  'PUT /v1/me/player/shuffle',
  'PUT /v1/me/player/repeat',
  'GET /v1/me/player/queue',
  'POST /v1/me/player/queue',
  'GET /v1/search',
  'GET /v1/tracks/:id',
  'GET /v1/tracks'
];

test('Spotify biçimli yollar yol listesinde, OpenAPI belgesinde ve API.md içinde tanımlıdır', () => {
  const routes = JSON.parse(read('src-tauri', 'templates', 'api-routes.json'));
  const spec = JSON.parse(read('src-tauri', 'templates', 'openapi.json'));
  const doc = read('API.md');
  for (const route of ROUTES) {
    const [method, url] = route.split(' ');
    assert.ok(routes.includes(route), `${route} yol listesinde olmalıdır`);
    const specUrl = url.replace(/:id\b/, '{id}');
    const operation = spec.paths[specUrl]?.[method.toLowerCase()];
    assert.ok(operation, `${route} OpenAPI belgesinde olmalıdır`);
    assert.ok(operation.responses['204'] || operation.responses['200'], `${route} yanıt tanımlamalıdır`);
    assert.ok(doc.includes(url.replace(/:id\b/, '{kimlik}')) || doc.includes(url), `${url} API.md içinde anlatılmalıdır`);
  }
});

test('Spotify uyumlu işleyici /v1 ve /api/v1 yollarını yetkilendirmeden sonra karşılar', () => {
  const server = read('src-tauri', 'src', 'api_server.rs');
  assert.match(server, /fn spotify_path\(pathname: &str\)/);
  assert.match(server, /path == "\/v1" \|\| path\.starts_with\("\/v1\/"\)/);
  const auth = server.indexOf('if let Some(compat) = spotify_path(&pathname)');
  const unauthorized = server.indexOf('is_authorized(&headers, &query)', auth);
  const dispatch = server.indexOf('spotify_dispatch(&method, &compat', auth);
  assert.ok(auth > 0 && unauthorized > auth && dispatch > unauthorized, 'Yetki denetimi işleyiciden önce yapılmalıdır');
});

test('çalma yalnızca Neptune adreslerini kabul eder, Spotify adreslerini açık mesajla reddeder', () => {
  const server = read('src-tauri', 'src', 'api_server.rs');
  assert.match(server, /neptune_track_id/);
  assert.match(server, /Spotify adresleri desteklenmez/);
  assert.match(server, /uris ve context_uri birlikte verilemez/);
  const compat = read('src-tauri', 'src', 'spotify_compat.rs');
  assert.match(compat, /pub fn neptune_track_id/);
  assert.match(compat, /spotify:track:/, 'Spotify adresinin reddedildiği test bulunmalıdır');
});