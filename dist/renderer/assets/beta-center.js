(() => {
  const esc = (value) => String(value ?? '').replace(/[<>&"]/g, (char) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;' }[char]));
  const formatBytes = (bytes) => {
    if (!bytes) return '0 B';
    const units = ['B', 'KB', 'MB', 'GB', 'TB'];
    const index = Math.min(Math.floor(Math.log(bytes) / Math.log(1024)), units.length - 1);
    return `${(bytes / (1024 ** index)).toFixed(index ? 1 : 0)} ${units[index]}`;
  };
  // Beta Merkezi metinleri. Ana sözlüğe eklenmez; modül kendi dört dillik tablosunu taşır.
  const BETA_TEXTS = {
    tr: {
      title: 'Neptune Beta Merkezi',
      diag: 'Tanılama', refresh: 'Yenile', exportReport: 'Raporu dışa aktar',
      models: 'AI Modelleri', prepareModels: 'Etkin özelliklerin modellerini hazırla',
      downloads: 'İndirme geçmişi', storage: 'Depolama kullanımı', scanSizes: 'Boyutları tara', notScanned: 'Henüz taranmadı.',
      library: 'Kütüphane Bakımı', scan: 'Tara', relink: 'Klasörü yeniden bağla',
      ready: 'Hazır', missing: 'Eksik', delete: 'Sil',
      noDownloads: 'Henüz indirme yok.', download: 'İndirme', measuring: 'Hız ölçülüyor…', perSecond: '{n}%/sn', remaining: 'Kalan {eta}',
      noRetryInfo: 'Bu eski kayıtta liste bilgisi yok; çalma listesini yeniden içe aktarın.',
      retry: 'Yeniden dene', pause: 'Duraklat', cancel: 'İptal',
      'status.running': 'İndiriliyor', 'status.completed': 'Tamamlandı', 'status.failed': 'Başarısız', 'status.paused': 'Duraklatıldı', 'status.cancelled': 'İptal edildi',
      'phase.audio': 'Ses', 'phase.video': 'Arka plan videosu', 'phase.processing': 'İşleniyor',
      calculating: 'Boyutlar hesaplanıyor…', total: 'Toplam', music: 'Müzik', videos: 'Arka plan videoları', ai: 'AI modelleri',
      application: 'Kurulu uygulama', other: 'Diğer uygulama verileri', lastScan: 'Son tarama: {date}',
      scanning: 'Taranıyor…', relinked: '{n} dosya yeniden bağlandı.',
    },
    en: {
      title: 'Neptune Beta Center',
      diag: 'Diagnostics', refresh: 'Refresh', exportReport: 'Export report',
      models: 'AI models', prepareModels: 'Prepare models for enabled features',
      downloads: 'Download history', storage: 'Storage usage', scanSizes: 'Scan sizes', notScanned: 'Not scanned yet.',
      library: 'Library maintenance', scan: 'Scan', relink: 'Relink folder',
      ready: 'Ready', missing: 'Missing', delete: 'Delete',
      noDownloads: 'No downloads yet.', download: 'Download', measuring: 'Measuring speed…', perSecond: '{n}%/s', remaining: '{eta} left',
      noRetryInfo: 'This old entry has no playlist information; import the playlist again.',
      retry: 'Retry', pause: 'Pause', cancel: 'Cancel',
      'status.running': 'Downloading', 'status.completed': 'Completed', 'status.failed': 'Failed', 'status.paused': 'Paused', 'status.cancelled': 'Cancelled',
      'phase.audio': 'Audio', 'phase.video': 'Background video', 'phase.processing': 'Processing',
      calculating: 'Calculating sizes…', total: 'Total', music: 'Music', videos: 'Background videos', ai: 'AI models',
      application: 'Installed app', other: 'Other app data', lastScan: 'Last scan: {date}',
      scanning: 'Scanning…', relinked: '{n} files relinked.',
    },
    hu: {
      title: 'Neptune Béta központ',
      diag: 'Diagnosztika', refresh: 'Frissítés', exportReport: 'Jelentés exportálása',
      models: 'MI-modellek', prepareModels: 'Az engedélyezett funkciók modelljeinek előkészítése',
      downloads: 'Letöltési előzmények', storage: 'Tárhelyhasználat', scanSizes: 'Méretek felmérése', notScanned: 'Még nincs felmérve.',
      library: 'Könyvtár karbantartása', scan: 'Vizsgálat', relink: 'Mappa újracsatolása',
      ready: 'Kész', missing: 'Hiányzik', delete: 'Törlés',
      noDownloads: 'Még nincs letöltés.', download: 'Letöltés', measuring: 'Sebesség mérése…', perSecond: '{n}%/mp', remaining: 'Hátravan: {eta}',
      noRetryInfo: 'Ebben a régi bejegyzésben nincs listaadat; importáld újra a lejátszási listát.',
      retry: 'Újra', pause: 'Szünet', cancel: 'Mégse',
      'status.running': 'Letöltés', 'status.completed': 'Kész', 'status.failed': 'Sikertelen', 'status.paused': 'Szüneteltetve', 'status.cancelled': 'Megszakítva',
      'phase.audio': 'Hang', 'phase.video': 'Háttérvideó', 'phase.processing': 'Feldolgozás',
      calculating: 'Méretek számítása…', total: 'Összesen', music: 'Zene', videos: 'Háttérvideók', ai: 'MI-modellek',
      application: 'Telepített alkalmazás', other: 'Egyéb alkalmazásadatok', lastScan: 'Utolsó felmérés: {date}',
      scanning: 'Vizsgálat…', relinked: '{n} fájl újracsatolva.',
    },
    ru: {
      title: 'Бета-центр Neptune',
      diag: 'Диагностика', refresh: 'Обновить', exportReport: 'Экспорт отчёта',
      models: 'Модели ИИ', prepareModels: 'Подготовить модели для включённых функций',
      downloads: 'История загрузок', storage: 'Использование диска', scanSizes: 'Подсчитать размеры', notScanned: 'Ещё не подсчитано.',
      library: 'Обслуживание библиотеки', scan: 'Сканировать', relink: 'Переподключить папку',
      ready: 'Готово', missing: 'Нет', delete: 'Удалить',
      noDownloads: 'Загрузок пока нет.', download: 'Загрузка', measuring: 'Измерение скорости…', perSecond: '{n}%/с', remaining: 'Осталось {eta}',
      noRetryInfo: 'В этой старой записи нет данных о плейлисте; импортируйте плейлист заново.',
      retry: 'Повторить', pause: 'Пауза', cancel: 'Отмена',
      'status.running': 'Загрузка', 'status.completed': 'Завершено', 'status.failed': 'Ошибка', 'status.paused': 'Приостановлено', 'status.cancelled': 'Отменено',
      'phase.audio': 'Аудио', 'phase.video': 'Фоновое видео', 'phase.processing': 'Обработка',
      calculating: 'Подсчёт размеров…', total: 'Всего', music: 'Музыка', videos: 'Фоновые видео', ai: 'Модели ИИ',
      application: 'Установленное приложение', other: 'Прочие данные приложения', lastScan: 'Последний подсчёт: {date}',
      scanning: 'Сканирование…', relinked: 'Переподключено файлов: {n}.',
    },
  };
  const lang = () => {
    const l = typeof window.__neptuneGetLang === 'function' ? window.__neptuneGetLang() : 'tr';
    return BETA_TEXTS[l] ? l : 'tr';
  };
  const B = (key, vars) => {
    const raw = BETA_TEXTS[lang()][key] ?? BETA_TEXTS.tr[key] ?? key;
    return vars ? raw.replace(/\{(\w+)\}/g, (m, k) => (k in vars ? String(vars[k]) : m)) : raw;
  };
  const LOCALES = { tr: 'tr-TR', en: 'en-US', hu: 'hu-HU', ru: 'ru-RU' };
  const statusLabel = (status) => (BETA_TEXTS.tr['status.' + status] ? B('status.' + status) : status);
  const phaseLabel = (phase) => (BETA_TEXTS.tr['phase.' + phase] ? B('phase.' + phase) : phase);
  const applyBetaTexts = (root) => {
    root.querySelectorAll('[data-beta]').forEach((el) => { el.textContent = B(el.dataset.beta); });
  };
  const init = async () => {
    const nav = document.querySelector('.sidebar .nav');
    const main = document.querySelector('.main');
    if (!nav || !main || document.getElementById('nav-beta-center')) return;
    const button = document.createElement('button');
    button.id = 'nav-beta-center';
    button.className = 'nav-item';
    // Diğer menü öğeleriyle aynı simge + yazı düzeni.
    button.innerHTML = '<svg class="nav-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="M9 3h6"/><path d="M10 3v6.5L4.6 18.4A1.7 1.7 0 0 0 6 21h12a1.7 1.7 0 0 0 1.4-2.6L14 9.5V3"/><path d="M7.5 15h9"/></svg><span data-i18n="nav.betaCenter">' + (window.__neptuneT ? window.__neptuneT('nav.betaCenter') : 'Beta Merkezi') + '</span>';
    button.hidden = true; // Varsayılanda gizli!
    nav.appendChild(button);

    const view = document.createElement('section');
    view.id = 'view-beta-center';
    view.className = 'content';
    view.hidden = true;
    view.innerHTML = `<h2 data-beta="title"></h2><div class="beta-grid"><div class="beta-card"><h3 data-beta="diag"></h3><div class="beta-actions"><button class="folder-btn" id="diag-refresh" data-beta="refresh"></button><button class="folder-btn" id="diag-export" data-beta="exportReport"></button></div><pre class="beta-output" id="diag-output"></pre></div><div class="beta-card" data-card="models"><h3 data-beta="models"></h3><div id="model-output" class="beta-output"></div><div class="beta-actions"><button class="folder-btn" id="model-download" data-beta="prepareModels"></button></div></div><div class="beta-card"><h3 data-beta="downloads"></h3><div class="beta-actions"><button class="folder-btn" id="downloads-refresh" data-beta="refresh"></button></div><div id="downloads-output" class="beta-output beta-download-list"></div></div><div class="beta-card"><h3 data-beta="storage"></h3><div class="beta-actions"><button class="folder-btn" id="storage-refresh" data-beta="scanSizes"></button></div><div id="storage-output" class="beta-output"><span data-beta="notScanned"></span></div></div><div class="beta-card"><h3 data-beta="library"></h3><div class="beta-actions"><button class="folder-btn" id="library-scan" data-beta="scan"></button><button class="folder-btn" id="library-relink" data-beta="relink"></button></div><pre class="beta-output" id="library-output"></pre></div></div>`;
    applyBetaTexts(view);
    main.appendChild(view);

    const hide = () => { view.hidden = true; button.classList.remove('active'); };
    nav.addEventListener('click', (event) => { if (!event.target.closest('#nav-beta-center')) hide(); });
    button.onclick = () => {
      document.querySelectorAll('.content').forEach((item) => { item.hidden = true; });
      document.querySelectorAll('.nav-item').forEach((item) => item.classList.remove('active'));
      button.classList.add('active');
      view.hidden = false;
      refreshDiagnostics(); refreshDownloads(); refreshStorage();
    };

    // Ayarlardaki Beta Merkezi aç/kapa durumunu bağla
    const toggle = document.getElementById('beta-center-toggle');
    const openFolderBtn = document.getElementById('open-folder-btn');
    const updateVisibility = (enabled) => {
      button.hidden = !enabled;
      if (openFolderBtn) {
        openFolderBtn.hidden = !enabled;
        if (!enabled) {
          openFolderBtn.style.setProperty('display', 'none', 'important');
        } else {
          openFolderBtn.style.removeProperty('display');
        }
      }
      if (!enabled && !view.hidden) {
        hide();
        document.querySelector('.nav-item[data-view="home"]')?.click();
      }
    };

    try {
      const settings = await window.neptune.getSettings();
      const isEnabled = settings?.betaCenter === true;
      if (toggle) toggle.checked = isEnabled;
      updateVisibility(isEnabled);
    } catch {
      updateVisibility(false);
    }

    if (toggle) {
      toggle.addEventListener('change', async () => {
        const isEnabled = toggle.checked;
        updateVisibility(isEnabled);
        try {
          await window.neptune.setSettings({ betaCenter: isEnabled });
        } catch (err) {
          console.error('[beta-center] Ayar kaydedilemedi:', err);
        }
      });
    }

    const showError = (error) => {
      const output = document.getElementById('model-output');
      output.insertAdjacentHTML('afterbegin', `<div class="beta-error">${esc(error?.message || error)}</div>`);
    };
    const renderModels = (models) => { document.getElementById('model-output').innerHTML = Object.entries(models || {}).map(([key, item]) => `<div><span class="beta-badge">${esc(key)}</span> ${esc(item.ready ? B('ready') : B('missing'))} · ${formatBytes(item.bytes)} ${item.ready ? `<button data-model="${esc(key)}">${esc(B('delete'))}</button>` : ''}</div>`).join(''); };
    const renderDownloads = (items) => {
      const target = document.getElementById('downloads-output');
      target.replaceChildren();
      if (!items?.length) { target.textContent = B('noDownloads'); return; }
      for (const item of items.slice(0, 100)) {
        const row = document.createElement('div'); row.className = 'beta-download-row';
        const title = item.url || item.kind || B('download');
        const rate = item.speed || (item.percentPerSecond ? B('perSecond', { n: Number(item.percentPerSecond).toFixed(1) }) : B('measuring'));
        row.innerHTML = `<strong>${esc(statusLabel(item.status))}</strong>${item.status === 'running' && item.phase ? ` · ${esc(phaseLabel(item.phase))}` : ''} · ${Math.round(item.percent || 0)}% · ${esc(rate)}${item.eta ? ` · ${esc(B('remaining', { eta: item.eta }))}` : ''}<div class="beta-download-url">${esc(title)}</div>${item.error ? `<div class="beta-error">${esc(item.error)}</div>` : ''}${item.warning ? `<div class="beta-error">${esc(item.warning)}</div>` : ''}${['failed', 'paused', 'cancelled'].includes(item.status) && item.canRetry === false ? `<div>${esc(B('noRetryInfo'))}</div>` : ''}${['failed', 'paused', 'cancelled'].includes(item.status) && item.canRetry !== false ? `<button data-retry="${esc(item.id)}">${esc(B('retry'))}</button>` : ''}${item.status === 'running' ? `<button data-pause="${esc(item.id)}">${esc(B('pause'))}</button><button data-cancel="${esc(item.id)}">${esc(B('cancel'))}</button>` : ''}`;
        target.appendChild(row);
      }
    };
    async function refreshDiagnostics() {
      try { const data = await window.neptune.getDiagnostics(); document.getElementById('diag-output').textContent = JSON.stringify(data, null, 2); renderModels(data.models); }
      catch (error) { showError(error); }
    }
    async function refreshDownloads() { try { renderDownloads(await window.neptune.getDownloads()); } catch (error) { showError(error); } }
    async function refreshStorage() {
      const target = document.getElementById('storage-output'); target.textContent = B('calculating');
      try {
        const usage = await window.neptune.getStorageUsage();
        const row = (key, bytes) => `<div>${esc(B(key))} <span>${formatBytes(bytes)}</span></div>`;
        target.innerHTML = `<div><strong>${esc(B('total'))}</strong><span>${formatBytes(usage.total)}</span></div>${row('music', usage.music)}${row('videos', usage.videos)}${row('ai', usage.ai)}${row('application', usage.application)}${row('other', usage.other)}<small>${esc(B('lastScan', { date: new Date(usage.scannedAt).toLocaleString(LOCALES[lang()]) }))}</small>`;
      } catch (error) { target.textContent = error?.message || String(error); }
    }
    document.getElementById('diag-refresh').onclick = refreshDiagnostics;
    document.getElementById('diag-export').onclick = () => window.neptune.exportDiagnostics();
    document.getElementById('downloads-refresh').onclick = refreshDownloads;
    document.getElementById('storage-refresh').onclick = refreshStorage;
    document.getElementById('model-download').onclick = async () => { try { const settings = await window.neptune.getSettings(); const needed = ['whisper']; if (settings.bilingualLyrics) needed.push('translate'); if (settings.voiceCommands) needed.push('voiceIntent'); await window.neptune.preloadAiModels(needed, settings.aiModel); await refreshDiagnostics(); } catch (error) { showError(error); } };
    const libraryOutput = document.getElementById('library-output');
    const runLibrary = async (task) => { libraryOutput.textContent = B('scanning'); try { libraryOutput.textContent = await task(); } catch (error) { libraryOutput.textContent = error?.message || String(error); } };
    document.getElementById('library-scan').onclick = () => runLibrary(async () => JSON.stringify(await window.neptune.scanLibrary(), null, 2));
    document.getElementById('library-relink').onclick = () => runLibrary(async () => { const result = await window.neptune.relinkLibraryFolder(); return B('relinked', { n: result?.changed ?? 0 }); });
    view.addEventListener('click', async (event) => {
      try {
        const target = event.target;
        if (target.dataset.model) { await window.neptune.deleteAiModel(target.dataset.model); refreshDiagnostics(); refreshStorage(); }
        if (target.dataset.retry) await window.neptune.retryDownload(target.dataset.retry);
        if (target.dataset.pause) await window.neptune.pauseDownload(target.dataset.pause);
        if (target.dataset.cancel) await window.neptune.cancelDownload(target.dataset.cancel);
        if (target.dataset.retry || target.dataset.pause || target.dataset.cancel) refreshDownloads();
      } catch (error) { showError(error); }
    });
    let downloadRefreshTimer;
    window.neptune.onDownloadProgress?.(() => { if (view.hidden) return; clearTimeout(downloadRefreshTimer); downloadRefreshTimer = setTimeout(refreshDownloads, 350); });
    window.neptune.onAiModelProgress?.(() => { if (!view.hidden) refreshDiagnostics(); });
    window.addEventListener('neptune:language-changed', () => {
      applyBetaTexts(view);
      if (!view.hidden) { refreshDiagnostics(); refreshDownloads(); refreshStorage(); }
    });
  };
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
  setTimeout(init, 300);
})();
