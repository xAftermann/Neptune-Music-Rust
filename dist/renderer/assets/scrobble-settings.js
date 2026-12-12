// Ayarlar > Sistem: ListenBrainz ve Last.fm dinleme kaydı. Anahtarlar yalnızca arka uçta (scrobble.json) saklanır;
// bu sayfa durum için "anahtar var mı" bilgisini alır, kayıtlı anahtarı hiçbir zaman geri okumaz.
(function () {
  const TEXT = {
    tr: {
      title: 'Dinleme Kaydı (Scrobble)',
      intro: 'Dinlediğin şarkıları ListenBrainz ve Last.fm hesabına gönderir. Şarkının yarısı (en çok 4 dakika) dinlenince kaydedilir; bağlantı yoksa sonra yeniden denenir.',
      lbName: 'ListenBrainz', lbToken: 'Kullanıcı anahtarı', lbSave: 'Kaydet ve doğrula', lbOff: 'Bağlantıyı kaldır',
      lfName: 'Last.fm', lfKey: 'API anahtarı', lfSecret: 'Gizli anahtar', lfKeysSave: 'Anahtarları kaydet', lfUser: 'Kullanıcı adı', lfPass: 'Parola (saklanmaz)', lfLogin: 'Giriş yap', lfLogout: 'Çıkış yap',
      enabled: 'Kaydı gönder', connected: 'Bağlı', notConnected: 'Bağlı değil', queued: 'Bekleyen kayıt', retry: 'Bekleyenleri şimdi gönder', saved: 'Kaydedildi.', failed: 'Hata'
    },
    en: {
      title: 'Listening History (Scrobble)',
      intro: 'Sends the tracks you play to your ListenBrainz and Last.fm accounts. A track is recorded once half of it (at most 4 minutes) has played; offline plays are retried later.',
      lbName: 'ListenBrainz', lbToken: 'User token', lbSave: 'Save and verify', lbOff: 'Disconnect',
      lfName: 'Last.fm', lfKey: 'API key', lfSecret: 'Shared secret', lfKeysSave: 'Save keys', lfUser: 'Username', lfPass: 'Password (not stored)', lfLogin: 'Sign in', lfLogout: 'Sign out',
      enabled: 'Submit plays', connected: 'Connected', notConnected: 'Not connected', queued: 'Queued plays', retry: 'Send queued now', saved: 'Saved.', failed: 'Error'
    },
    hu: {
      title: 'Hallgatási napló (Scrobble)', intro: 'Elküldi a lejátszott számokat a ListenBrainz- és Last.fm-fiókodba. Egy szám akkor kerül a naplóba, ha a fele (legfeljebb 4 perc) lejátszódott; a kapcsolat nélküli lejátszásokat később újra elküldi.', lbName: 'ListenBrainz', lbToken: 'Felhasználói token', lbSave: 'Mentés és ellenőrzés', lbOff: 'Leválasztás', lfName: 'Last.fm', lfKey: 'API-kulcs', lfSecret: 'Titkos kulcs', lfKeysSave: 'Kulcsok mentése', lfUser: 'Felhasználónév', lfPass: 'Jelszó (nem tároljuk)', lfLogin: 'Bejelentkezés', lfLogout: 'Kijelentkezés', enabled: 'Lejátszások küldése', connected: 'Csatlakoztatva', notConnected: 'Nincs csatlakoztatva', queued: 'Várakozó lejátszások', retry: 'Várakozók küldése most', saved: 'Mentve.', failed: 'Hiba'
    },
    ru: {
      title: 'История прослушивания (скробблинг)', intro: 'Отправляет прослушанные треки в ваши аккаунты ListenBrainz и Last.fm. Трек засчитывается, когда проиграна его половина (не более 4 минут); прослушивания без сети отправляются позже.', lbName: 'ListenBrainz', lbToken: 'Токен пользователя', lbSave: 'Сохранить и проверить', lbOff: 'Отключить', lfName: 'Last.fm', lfKey: 'Ключ API', lfSecret: 'Секретный ключ', lfKeysSave: 'Сохранить ключи', lfUser: 'Имя пользователя', lfPass: 'Пароль (не сохраняется)', lfLogin: 'Войти', lfLogout: 'Выйти', enabled: 'Отправлять прослушивания', connected: 'Подключено', notConnected: 'Не подключено', queued: 'В очереди', retry: 'Отправить очередь сейчас', saved: 'Сохранено.', failed: 'Ошибка'
    }
  };
  let t = TEXT.tr;

  // Arayüzün o anki dili esas alınır; köprü yoksa kayıtlı ayar kullanılır.
  async function pickTexts() {
    let lang = typeof window.__neptuneGetLang === 'function' ? window.__neptuneGetLang() : '';
    if (!lang) {
      try { lang = (await window.neptune.getSettings())?.language || ''; } catch { /* varsayılan dil */ }
    }
    lang = String(lang || 'tr');
    return TEXT[lang] || (lang === 'tr' ? TEXT.tr : TEXT.en);
  }

  // Dil değişince panel yerinde yeniden kurulur; yazılmış ama kaydedilmemiş alanlar korunur.
  function mountPanel(host, panel) {
    const old = document.getElementById(panel.id);
    if (!old) { host.parentElement.appendChild(panel); return; }
    old.querySelectorAll('input[id]').forEach((input) => {
      const twin = panel.querySelector('#' + input.id);
      if (twin && input.type !== 'checkbox' && input.value) twin.value = input.value;
    });
    old.replaceWith(panel);
  }

  const esc = (value) => String(value ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  function build(host) {
    const panel = document.createElement('div');
    panel.id = 'scrobble-settings';
    panel.className = 'settings-panel settings-section';
    panel.setAttribute('data-category', 'system');
    panel.setAttribute('data-keywords', 'scrobble dinleme kaydi listenbrainz last.fm lastfm lastfm hesap gecmis dinleme gonder');
    panel.innerHTML = `<h3>${esc(t.title)}</h3>
      <p class="settings-hint" style="margin:0 0 12px;opacity:.75;font-size:12px;">${esc(t.intro)}</p>
      <h4 style="margin:8px 0 6px;">${esc(t.lbName)} <small id="sc-lb-state" style="opacity:.7;font-weight:400;"></small></h4>
      <div class="appearance-row"><label>${esc(t.lbToken)}</label><input id="sc-lb-token" type="password" autocomplete="off" spellcheck="false" style="flex:1;min-width:160px;"></div>
      <div class="appearance-row"><button id="sc-lb-save" class="folder-btn" type="button">${esc(t.lbSave)}</button><button id="sc-lb-off" class="folder-btn" type="button">${esc(t.lbOff)}</button></div>
      <label class="format-option"><input id="sc-lb-enabled" type="checkbox"><div><strong>${esc(t.enabled)}</strong></div></label>
      <h4 style="margin:14px 0 6px;">${esc(t.lfName)} <small id="sc-lf-state" style="opacity:.7;font-weight:400;"></small></h4>
      <div class="appearance-row"><label>${esc(t.lfKey)}</label><input id="sc-lf-key" type="text" autocomplete="off" spellcheck="false" style="flex:1;min-width:160px;"></div>
      <div class="appearance-row"><label>${esc(t.lfSecret)}</label><input id="sc-lf-secret" type="password" autocomplete="off" spellcheck="false" style="flex:1;min-width:160px;"></div>
      <div class="appearance-row"><button id="sc-lf-keys" class="folder-btn" type="button">${esc(t.lfKeysSave)}</button></div>
      <div class="appearance-row"><label>${esc(t.lfUser)}</label><input id="sc-lf-user" type="text" autocomplete="off" spellcheck="false" style="flex:1;min-width:160px;"></div>
      <div class="appearance-row"><label>${esc(t.lfPass)}</label><input id="sc-lf-pass" type="password" autocomplete="off" style="flex:1;min-width:160px;"></div>
      <div class="appearance-row"><button id="sc-lf-login" class="folder-btn" type="button">${esc(t.lfLogin)}</button><button id="sc-lf-logout" class="folder-btn" type="button">${esc(t.lfLogout)}</button></div>
      <label class="format-option"><input id="sc-lf-enabled" type="checkbox"><div><strong>${esc(t.enabled)}</strong></div></label>
      <div class="appearance-row"><span id="sc-queue" style="opacity:.8;"></span><button id="sc-flush" class="folder-btn" type="button">${esc(t.retry)}</button></div>
      <div id="sc-message" role="status" style="min-height:18px;font-size:12px;opacity:.85;"></div>`;
    mountPanel(host, panel);
    return panel;
  }

  async function init(rebuild = false) {
    const host = document.querySelector('#view-settings .settings-section');
    if (!host || (document.getElementById('scrobble-settings') && !rebuild) || !window.neptune || typeof window.neptune.getScrobbleStatus !== 'function') return;
    t = await pickTexts();
    const panel = build(host);
    const $ = (id) => panel.querySelector('#' + id);
    const say = (text, bad) => { const el = $('sc-message'); el.textContent = text || ''; el.style.color = bad ? '#ff7b7b' : ''; };

    const render = (s) => {
      $('sc-lb-state').textContent = s.listenbrainz.hasToken ? `${t.connected}${s.listenbrainz.user ? ': ' + s.listenbrainz.user : ''}` : t.notConnected;
      $('sc-lb-enabled').checked = !!s.listenbrainz.wanted;
      $('sc-lb-enabled').disabled = !s.listenbrainz.hasToken;
      $('sc-lf-state').textContent = s.lastfm.loggedIn ? `${t.connected}${s.lastfm.user ? ': ' + s.lastfm.user : ''}` : t.notConnected;
      $('sc-lf-enabled').checked = !!s.lastfm.wanted;
      $('sc-lf-enabled').disabled = !s.lastfm.loggedIn;
      $('sc-queue').textContent = `${t.queued}: ${s.queued}`;
      if (s.lastError) say(s.lastError, true);
    };
    const refresh = async () => { try { render(await window.neptune.getScrobbleStatus()); } catch (e) { say(String(e?.message || e), true); } };
    const run = async (work) => {
      say('');
      try { render(await work()); } catch (e) { say(String(e?.message || e).replace(/^Error: /, ''), true); }
    };

    $('sc-lb-save').onclick = () => run(async () => { const r = await window.neptune.setListenBrainz($('sc-lb-token').value.trim(), true); $('sc-lb-token').value = ''; say(t.saved); return r; });
    $('sc-lb-off').onclick = () => run(() => window.neptune.setListenBrainz('', false));
    $('sc-lb-enabled').onchange = () => run(() => window.neptune.setScrobbleEnabled('listenbrainz', $('sc-lb-enabled').checked));
    $('sc-lf-keys').onclick = () => run(async () => { const r = await window.neptune.setLastfmKeys($('sc-lf-key').value.trim(), $('sc-lf-secret').value.trim()); $('sc-lf-secret').value = ''; say(t.saved); return r; });
    $('sc-lf-login').onclick = () => run(async () => { const r = await window.neptune.lastfmLogin($('sc-lf-user').value.trim(), $('sc-lf-pass').value); $('sc-lf-pass').value = ''; say(t.saved); return r; });
    $('sc-lf-logout').onclick = () => run(() => window.neptune.lastfmLogout());
    $('sc-lf-enabled').onchange = () => run(() => window.neptune.setScrobbleEnabled('lastfm', $('sc-lf-enabled').checked));
    $('sc-flush').onclick = () => run(() => window.neptune.flushScrobbleQueue());
    await refresh();
  }

  let rebuilding = Promise.resolve();
  window.addEventListener('neptune:language-changed', () => {
    if (!document.getElementById('scrobble-settings')) return;
    rebuilding = rebuilding.then(() => init(true)).catch(() => {});
  });

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', () => init());
  else init();
})();
