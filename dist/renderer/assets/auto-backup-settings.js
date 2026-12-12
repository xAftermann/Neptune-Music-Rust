// Ayarlar > Sistem: zamanlanmış otomatik yedek ve bulut eşitleme klasörü.
(function () {
  const TEXT = {
    tr: {
      title: 'Otomatik Yedek', intro: 'Kütüphane, çalma listeleri, ayarlar ve istatistikler (müzik dosyaları olmadan) belirli aralıklarla ZIP olarak kaydedilir. OneDrive, Dropbox veya Google Drive klasörünü seçersen yedekler bulutla eşitlenir. Discord girişi ve API anahtarı yedeğe konmaz.',
      enabled: 'Otomatik yedek al', every: 'Aralık (saat)', keep: 'Saklanacak yedek sayısı', folder: 'Klasör', defaultFolder: 'Varsayılan (uygulama verisi/backups)', pick: 'Klasör seç', now: 'Şimdi yedekle',
      last: 'Son yedek', never: 'Henüz alınmadı', saved: 'Kaydedildi.', done: 'Yedek alındı: ', running: 'Yedekleniyor...'
    },
    en: {
      title: 'Automatic Backup', intro: 'Library, playlists, settings and statistics (without music files) are saved as a ZIP at a fixed interval. Pick a OneDrive, Dropbox or Google Drive folder to sync backups to the cloud. Discord login and API keys are not included.',
      enabled: 'Back up automatically', every: 'Interval (hours)', keep: 'Backups to keep', folder: 'Folder', defaultFolder: 'Default (app data/backups)', pick: 'Choose folder', now: 'Back up now',
      last: 'Last backup', never: 'Not yet', saved: 'Saved.', done: 'Backup created: ', running: 'Backing up...'
    },
    hu: {
      title: 'Automatikus biztonsági mentés', intro: 'A könyvtár, a lejátszási listák, a beállítások és a statisztikák (zenefájlok nélkül) rendszeres időközönként ZIP-fájlba kerülnek. Válassz egy OneDrive-, Dropbox- vagy Google Drive-mappát, hogy a mentések a felhőbe is szinkronizálódjanak. A Discord-bejelentkezés és az API-kulcsok nem kerülnek bele.', enabled: 'Automatikus mentés', every: 'Időköz (óra)', keep: 'Megtartott mentések', folder: 'Mappa', defaultFolder: 'Alapértelmezett (alkalmazásadatok/backups)', pick: 'Mappa kiválasztása', now: 'Mentés most', last: 'Utolsó mentés', never: 'Még nem volt', saved: 'Mentve.', done: 'Mentés elkészült: ', running: 'Mentés folyamatban...'
    },
    ru: {
      title: 'Автоматическое резервное копирование', intro: 'Библиотека, плейлисты, настройки и статистика (без музыкальных файлов) регулярно сохраняются в ZIP-архив. Выберите папку OneDrive, Dropbox или Google Диска, чтобы копии синхронизировались с облаком. Вход в Discord и ключи API не сохраняются.', enabled: 'Создавать копии автоматически', every: 'Интервал (часы)', keep: 'Сколько копий хранить', folder: 'Папка', defaultFolder: 'По умолчанию (данные приложения/backups)', pick: 'Выбрать папку', now: 'Создать копию сейчас', last: 'Последняя копия', never: 'Ещё не создавалась', saved: 'Сохранено.', done: 'Копия создана: ', running: 'Создание копии...'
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

  async function init(rebuild = false) {
    const host = document.querySelector('#view-settings .settings-section');
    if (!host || (document.getElementById('auto-backup-settings') && !rebuild) || !window.neptune || typeof window.neptune.getAutoBackupStatus !== 'function') return;
    t = await pickTexts();
    const panel = document.createElement('div');
    panel.id = 'auto-backup-settings';
    panel.className = 'settings-panel settings-section';
    panel.setAttribute('data-category', 'system');
    panel.setAttribute('data-keywords', 'otomatik yedek zamanlanmis backup bulut onedrive dropbox google drive klasor');
    panel.innerHTML = `<h3>${esc(t.title)}</h3>
      <p style="margin:0 0 12px;opacity:.75;font-size:12px;">${esc(t.intro)}</p>
      <label class="format-option"><input id="ab-enabled" type="checkbox"><div><strong>${esc(t.enabled)}</strong></div></label>
      <div class="appearance-row"><label>${esc(t.every)}</label><input id="ab-hours" type="number" min="1" max="720" style="width:90px;"></div>
      <div class="appearance-row"><label>${esc(t.keep)}</label><input id="ab-keep" type="number" min="1" max="60" style="width:90px;"></div>
      <div class="appearance-row"><label>${esc(t.folder)}</label><span id="ab-dir" style="flex:1;min-width:120px;overflow-wrap:anywhere;opacity:.85;"></span><button id="ab-pick" class="folder-btn" type="button">${esc(t.pick)}</button></div>
      <div class="appearance-row"><button id="ab-now" class="folder-btn" type="button">${esc(t.now)}</button><span id="ab-last" style="opacity:.8;font-size:12px;"></span></div>
      <div id="ab-message" role="status" style="min-height:18px;font-size:12px;opacity:.85;overflow-wrap:anywhere;"></div>`;
    mountPanel(host, panel);
    const $ = (id) => panel.querySelector('#' + id);
    const say = (text, bad) => { const el = $('ab-message'); el.textContent = text || ''; el.style.color = bad ? '#ff7b7b' : ''; };
    const render = (s) => {
      $('ab-enabled').checked = !!s.enabled;
      $('ab-hours').value = s.intervalHours;
      $('ab-keep').value = s.keep;
      $('ab-dir').textContent = s.directory || t.defaultFolder;
      $('ab-dir').title = s.effectiveDirectory || '';
      $('ab-last').textContent = `${t.last}: ${s.lastRun && s.lastPath ? new Date(s.lastRun).toLocaleString() : t.never}`;
      if (s.lastError) say(s.lastError, true);
    };
    const run = async (work, okMessage) => {
      say('');
      try { const r = await work(); if (r) render(r); if (okMessage) say(okMessage(r)); } catch (e) { say(String(e?.message || e).replace(/^Error: /, ''), true); }
    };
    $('ab-enabled').onchange = () => run(() => window.neptune.setAutoBackup({ enabled: $('ab-enabled').checked }));
    $('ab-hours').onchange = () => run(() => window.neptune.setAutoBackup({ intervalHours: Number($('ab-hours').value) }));
    $('ab-keep').onchange = () => run(() => window.neptune.setAutoBackup({ keep: Number($('ab-keep').value) }));
    $('ab-pick').onclick = () => run(() => window.neptune.pickAutoBackupDirectory());
    $('ab-now').onclick = () => { say(t.running); return run(() => window.neptune.runAutoBackupNow(), (r) => t.done + (r?.result?.path || '')); };
    try { render(await window.neptune.getAutoBackupStatus()); } catch (e) { say(String(e?.message || e), true); }
  }

  let rebuilding = Promise.resolve();
  window.addEventListener('neptune:language-changed', () => {
    if (!document.getElementById('auto-backup-settings')) return;
    rebuilding = rebuilding.then(() => init(true)).catch(() => {});
  });

  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', () => init());
  else init();
})();
