// Neptune Music - yt-dlp güncelleme ayarı (Ayarlar > Sistem)
(function () {
  'use strict';

  const tY = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const LOCALES = { tr: 'tr-TR', en: 'en-US', hu: 'hu-HU', ru: 'ru-RU' };
  const COLORS = { checking: '#42b8ff', downloading: '#42b8ff', updated: '#50fa7b', error: '#f15e6c' };

  // Arka uç hata nedenini kod olarak bildirir; metin burada seçilen dilde gösterilir.
  const ERROR_TEXT = {
    network: () => tY('ytdlp.err.network'),
    http: () => tY('ytdlp.err.http'),
    tag: () => tY('ytdlp.err.tag'),
    sums: () => tY('ytdlp.err.sums'),
    hash: () => tY('ytdlp.err.hash'),
    size: () => tY('ytdlp.err.size'),
    probe: () => tY('ytdlp.err.probe'),
    disk: () => tY('ytdlp.err.disk'),
    unknown: () => tY('ytdlp.err.unknown')
  };

  function formatTime(ms) {
    const lang = typeof window.__neptuneGetLang === 'function' ? window.__neptuneGetLang() : 'tr';
    const date = new Date(ms);
    try {
      return date.toLocaleString(LOCALES[lang] || LOCALES.tr, { dateStyle: 'medium', timeStyle: 'short' });
    } catch {
      return date.toISOString();
    }
  }

  function stateLine(status) {
    if (status.enabled === false) return tY('ytdlp.disabled');
    switch (status.status) {
      case 'checking': return tY('ytdlp.checking');
      case 'downloading': return tY('ytdlp.downloading', { v: status.targetVersion || '' });
      case 'updated': return tY('ytdlp.updated', { v: status.activeVersion || '' });
      case 'up-to-date': return tY('ytdlp.upToDate');
      case 'error': return tY('ytdlp.error', { msg: (ERROR_TEXT[status.lastError] || ERROR_TEXT.unknown)() });
      default: return '';
    }
  }

  /** Sürüm bilgileri; durum satırı ayrı ve renkli gösterilir, böylece hata yalnızca kendi satırını boyar. */
  function infoLines(status) {
    const lines = [];
    const inUse = tY('ytdlp.inUse', { v: status.activeVersion || tY('ytdlp.unknown') });
    lines.push(status.usingDownloaded ? `${inUse} ${tY('ytdlp.downloadedTag')}` : inUse);
    if (status.usingDownloaded && status.bundledVersion) lines.push(tY('ytdlp.bundled', { v: status.bundledVersion }));
    lines.push(status.lastCheck ? tY('ytdlp.lastCheck', { time: formatTime(status.lastCheck) }) : tY('ytdlp.neverChecked'));
    return lines;
  }

  function init() {
    const api = window.neptune;
    if (!api || typeof api.getYtDlpStatus !== 'function') return;
    const toggle = document.getElementById('ytdlp-auto-update-toggle');
    const button = document.getElementById('ytdlp-check-btn');
    const stateBox = document.getElementById('ytdlp-state');
    const box = document.getElementById('ytdlp-status');
    if (!box || !stateBox) return;
    let last = null;

    function render(status) {
      if (!status || typeof status !== 'object') return;
      last = status;
      if (toggle) toggle.checked = status.enabled !== false;
      if (button) button.disabled = status.enabled === false || status.busy === true;
      const state = stateLine(status);
      stateBox.hidden = !state;
      stateBox.textContent = state;
      stateBox.style.color = (status.enabled !== false && COLORS[status.status]) || '';
      box.hidden = false;
      box.textContent = infoLines(status).join('\n');
    }

    function refresh() {
      return Promise.resolve(api.getYtDlpStatus()).then(render).catch((error) => console.warn('[yt-dlp] durum alınamadı:', error?.message || error));
    }

    function check() {
      if (button) button.disabled = true;
      return Promise.resolve(api.checkYtDlpUpdate()).then(render).catch((error) => {
        console.warn('[yt-dlp] denetim başarısız:', error?.message || error);
        render({ ...(last || {}), status: 'error', busy: false, lastError: 'unknown' });
      });
    }

    toggle?.addEventListener('change', () => {
      const enabled = toggle.checked;
      const save = typeof api.setSettings === 'function' ? api.setSettings : api.updateSettings;
      if (typeof save !== 'function') return;
      Promise.resolve(save({ ytDlpAutoUpdate: enabled }))
        .then(() => (enabled ? check() : refresh()))
        .catch((error) => {
          console.warn('[yt-dlp] ayar kaydedilemedi:', error?.message || error);
          refresh();
        });
    });
    button?.addEventListener('click', () => { check(); });
    if (typeof api.onYtDlpStatus === 'function') api.onYtDlpStatus(render);
    window.addEventListener?.('neptune:language-changed', () => { if (last) render(last); });
    refresh();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
