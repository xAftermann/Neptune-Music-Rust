const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function preloadWithFailure(rawMessage, events = new Map()) {
  const window = {};
  const rawIpcRenderer = {
    invoke() { return Promise.reject(new Error(rawMessage)); },
    on(channel, listener) { events.set(channel, listener); },
    removeListener() {},
    send() {}
  };
  const bridge = fs.readFileSync(path.join(__dirname, '..', 'src-tauri', 'bridge', 'neptune-api.js'), 'utf8');
  vm.runInNewContext(bridge, { window, rawIpcRenderer, MEDIA_PREFIX: '/__media/', console });
  return window.neptune;
}

test('köprü yerel modül gerektirmeden API yüzeyini kurar', () => {
  const api = preloadWithFailure('unused');
  assert.equal(typeof api.getRecommendations, 'function');
  assert.equal(typeof api.getLibrary, 'function');
  assert.equal(typeof api.describeError, 'function');
});

test('Spotify embed parser failure suggests checks without exposing library internals', async () => {
  const api = preloadWithFailure("Error invoking remote method 'playlists:importFromSpotify': TypeError: Couldn't find any data in embed page that we know how to parse. Please report the problem at https://github.com/microlinkhq/spotify-url-info/issues.");
  await assert.rejects(api.importPlaylistFromSpotify('https://open.spotify.com/playlist/example'), (error) => {
    assert.match(error.message, /Spotify/);
    assert.match(error.message, /bağlantı|link/i);
    assert.match(error.message, /gizli|özel|erişim/i);
    assert.match(error.message, /yeniden|tekrar/i);
    assert.doesNotMatch(error.message, /TypeError|github|embed page|remote method/i);
    return true;
  });
});

test('network, access, rate limit and storage failures have different actions', async () => {
  const cases = [
    ['ENOTFOUND open.spotify.com', 'importPlaylistFromSpotify', /internet|bağlantı/i],
    ['HTTP 429 Too Many Requests', 'importPlaylistFromSpotify', /bekle|sonra/i],
    ['HTTP 404 Not Found', 'importPlaylistFromSpotify', /link|bağlantı|erişim/i],
    ['ERROR: HTTP Error 403: Forbidden', 'addTrack', /YouTube|video|kaynak/i],
    ['ENOSPC: no space left on device', 'addTrack', /disk|alan/i],
    ['EACCES: permission denied', 'exportBackup', /izin|erişim/i],
    ['ffmpeg not found', 'addTrack', /kurulum|yeniden yükle/i],
    ['MEDIA_ERR_SRC_NOT_SUPPORTED', 'prepareCompatibleTrack', /biçim|format|dönüştür/i]
  ];
  for (const [message, method, expected] of cases) {
    const api = preloadWithFailure(message);
    await assert.rejects(api[method](), (error) => {
      assert.match(error.message, expected, message);
      assert.doesNotMatch(error.message, /Error invoking remote method|stack trace/i);
      return true;
    });
  }
});

test('already useful Turkish validation errors remain actionable', async () => {
  const api = preloadWithFailure("Error invoking remote method 'track:add': Error: Sadece YouTube veya Spotify linkleri destekleniyor.");
  await assert.rejects(api.addTrack('bad'), /Sadece YouTube veya Spotify linkleri destekleniyor/);
});

test('unclassified errors still identify the operation and next step', async () => {
  const api = preloadWithFailure('TypeError: opaque implementation detail');
  await assert.rejects(api.importPlaylistFromYoutube('id'), (error) => {
    assert.match(error.message, /YouTube|çalma listesi/i);
    assert.match(error.message, /tekrar|Hata Bildirimi/i);
    assert.doesNotMatch(error.message, /opaque implementation detail/);
    return true;
  });
});

test('Spotify song lookup is not mislabeled as playlist import', async () => {
  const api = preloadWithFailure("Couldn't find any data in embed page that we know how to parse.");
  await assert.rejects(api.addTrack('https://open.spotify.com/track/example'), (error) => {
    assert.match(error.message, /Spotify bağlantısı/);
    assert.doesNotMatch(error.message, /Spotify listesi/);
    return true;
  });
});

test('service outage gives a different next step from a broken link', async () => {
  const api = preloadWithFailure('HTTP 503 Service Unavailable');
  await assert.rejects(api.importPlaylistFromSpotify('https://open.spotify.com/playlist/example'), (error) => {
    assert.match(error.message, /Spotify/);
    assert.match(error.message, /geçici|servis/i);
    assert.match(error.message, /sonra|yeniden/i);
    assert.doesNotMatch(error.message, /linki yeniden kopyala/i);
    return true;
  });
});

test('background error toast and error panel use helpful messages', () => {
  const events = new Map();
  const api = preloadWithFailure('unused', events);
  let toast;
  api.onAppToast((value) => { toast = value; });
  events.get('app:toast')({}, { type: 'error', message: 'Model indirme başarısız: ENOSPC no space left on device' });
  assert.match(toast.message, /disk|alan/i);
  assert.doesNotMatch(toast.message, /ENOSPC/);
  assert.match(api.describeError('Şarkı indirme', 'HTTP 429 Too Many Requests'), /bekle|sonra/i);
});

test('local API port conflict gives a concrete setting to change', () => {
  const api = preloadWithFailure('unused');
  const message = api.describeError('api:start', 'Yerel API başlatılamadı (port 143): EADDRINUSE');
  assert.match(message, /port/i);
  assert.match(message, /kullanımda/i);
  assert.match(message, /Ayarlar/i);
});

test('ONNX model bozulması ve deserialize tensor hataları kullanıcı dostu mesaja dönüştürülür', () => {
  const api = preloadWithFailure('unused');
  const onnxError = 'Deserialize tensor onnx::MatMul_5073 failed. External initializer: offset 1787658240 given file_length 1503751915 are out of bounds';
  const friendly = api.describeError('lyrics:getOrTranscribe', onnxError);
  assert.match(friendly, /AI modeli/i);
  assert.match(friendly, /eksik veya bozuk|hazırlanamadı/i);
  assert.doesNotMatch(friendly, /MatMul|tensorprotoutils|out of bounds/i);
});

test('Windows klasik hata kutuları yerine Neptune hata penceresi ve arayüz içi modal kullanılır', () => {
  const rootDir = path.join(__dirname, '..');
  const template = fs.readFileSync(path.join(rootDir, 'src-tauri', 'templates', 'error-dialog.html'), 'utf8');
  assert.ok(template.includes('{{TITLE}}') && template.includes('{{MESSAGE}}') && template.includes('{{DETAIL_BLOCK}}'));
  const dialogs = fs.readFileSync(path.join(rootDir, 'src-tauri', 'src', 'dialogs.rs'), 'utf8');
  assert.ok(dialogs.includes('app:custom-error-modal'), 'Ana pencere açıkken modal kullanılmalıdır');
  const lib = fs.readFileSync(path.join(rootDir, 'src-tauri', 'src', 'lib.rs'), 'utf8');
  assert.ok(lib.includes('panic::set_hook'), 'Yakalanmayan hatalar Neptune ekranına yönlendirilmelidir');

  const rendererCode = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'main-BO-Tg4de.js'), 'utf8');
  assert.ok(rendererCode.includes('window.alert ='), 'Tarayici alert cagrilari arayuz ici bildirimlere yonlendirilmelidir');
  assert.ok(rendererCode.includes('window.showToast ='), 'window.showToast global olarak erisilebilir olmalidir');
});

test('Hata ekranlarında metni kopyalama butonu ve panoya kopyalama yeteneği tanımlıdır', () => {
  const rootDir = path.join(__dirname, '..');
  const template = fs.readFileSync(path.join(rootDir, 'src-tauri', 'templates', 'error-dialog.html'), 'utf8');
  assert.ok(template.includes('btn-copy-all'), 'Hata penceresi footer bolumunde btn-copy-all butonu bulunmalidir');
  assert.ok(template.includes('Metni Kopyala'), 'Hata penceresinde Metni Kopyala butonu yer almalidir');
  assert.ok(template.includes('navigator.clipboard.writeText'), 'Panoya kopyalama API cagrisi bulunmalidir');

  const html = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'index.html'), 'utf8');
  assert.ok(html.includes('id="modal-copy-btn"'), 'Modal icinde modal-copy-btn butonu yer almalidir');

  const mainJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'main-BO-Tg4de.js'), 'utf8');
  assert.ok(mainJs.includes('modal-copy-btn'), 'main-BO-Tg4de.js modal-copy-btn butonunu yonetmelidir');

  const errNotifJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'error-notifications.js'), 'utf8');
  assert.ok(errNotifJs.includes('error-copy-btn'), 'error-notifications.js kartlarda error-copy-btn uretmelidir');
});
