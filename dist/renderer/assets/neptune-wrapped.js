(() => {
  'use strict';
  const tW = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);

  function init() {
    const earTimeBtn = document.getElementById('ear-time-btn');
    if (!earTimeBtn) return;

    // Yeni zengin modal elemanı oluştur
    let modal = document.getElementById('neptune-wrapped-modal');
    if (!modal) {
      modal = document.createElement('div');
      modal.id = 'neptune-wrapped-modal';
      modal.className = 'modal-backdrop wrapped-modal-backdrop';
      modal.hidden = true;
      modal.innerHTML = `
        <div class="modal wrapped-modal-card">
          <div class="wrapped-header">
            <div class="wrapped-title-wrap">
              <span class="wrapped-badge">NEPTUNE WRAPPED</span>
              <h2 class="wrapped-title" data-i18n="wrapped.title">${escapeHtml(tW('wrapped.title'))}</h2>
            </div>
            <button type="button" class="modal-close-btn wrapped-close-btn" id="wrapped-close-btn" aria-label="${escapeHtml(tW('ui.close'))}" data-i18n-aria="ui.close">×</button>
          </div>

          <div class="wrapped-body" id="wrapped-content-area">
            <div class="wrapped-loading">${escapeHtml(tW('wrapped.loading'))}</div>
          </div>

          <div class="wrapped-footer">
            <button type="button" class="btn btn-secondary" id="wrapped-copy-btn" data-i18n="wrapped.copyBtn">${escapeHtml(tW('wrapped.copyBtn'))}</button>
            <button type="button" class="btn btn-primary" id="wrapped-done-btn" data-i18n="wrapped.doneBtn">${escapeHtml(tW('wrapped.doneBtn'))}</button>
          </div>
        </div>
      `;
      document.body.appendChild(modal);

      modal.querySelector('#wrapped-close-btn')?.addEventListener('click', () => { modal.hidden = true; });
      modal.querySelector('#wrapped-done-btn')?.addEventListener('click', () => { modal.hidden = true; });
      modal.addEventListener('click', (e) => {
        if (e.target === modal) modal.hidden = true;
      });

      modal.querySelector('#wrapped-copy-btn')?.addEventListener('click', () => {
        copySummaryText();
      });
    }

    // Kulak süresi butonunu yakala ve zengin modalı aç
    earTimeBtn.addEventListener('click', (e) => {
      e.preventDefault();
      e.stopPropagation();
      openWrappedModal();
    }, true); // Capture fazında yakala ki eski basit alert devreye girmesin

    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && !modal.hidden) {
        modal.hidden = true;
      }
    });

    // Başlık ve düğmeler data-i18n ile güncellenir; açık özet içeriği seçilen dilde yeniden çizilir.
    window.addEventListener?.('neptune:language-changed', () => {
      if (!modal.hidden && cachedStats) renderWrappedStats(cachedStats);
    });
  }

  let cachedStats = null;

  async function openWrappedModal() {
    const modal = document.getElementById('neptune-wrapped-modal');
    const content = document.getElementById('wrapped-content-area');
    if (!modal || !content) return;

    modal.hidden = false;
    content.innerHTML = `<div class="wrapped-loading">${escapeHtml(tW('wrapped.loading'))}</div>`;

    try {
      const fetchStats = window.neptune?.getWrappedStats || window.neptune?.getListeningStats;
      if (fetchStats) {
        cachedStats = await fetchStats();
        renderWrappedStats(cachedStats);
      } else {
        content.innerHTML = `<div class="wrapped-error">${escapeHtml(tW('wrapped.unavailable'))}</div>`;
      }
    } catch (err) {
      content.innerHTML = `<div class="wrapped-error">${escapeHtml(tW('wrapped.loadError', { msg: err?.message || err }))}</div>`;
    }
  }

  function renderWrappedStats(stats) {
    const content = document.getElementById('wrapped-content-area');
    if (!content || !stats) return;

    const timeStr = stats.totalHours > 0
      ? tW('wrapped.hoursMinutes', { h: stats.totalHours, m: stats.totalMinutes || 0 })
      : tW('wrapped.minutesOnly', { m: stats.totalMinutes || 0 });

    const topTracksHtml = stats.topTracks && stats.topTracks.length > 0
      ? stats.topTracks.map((t, idx) => `
          <div class="wrapped-rank-item">
            <span class="wrapped-rank-num">#${idx + 1}</span>
            <div class="wrapped-rank-info">
              <span class="wrapped-rank-title">${escapeHtml(t.title)}</span>
              <span class="wrapped-rank-sub">${escapeHtml(tW('wrapped.trackPlays', { artist: t.artist || '', n: t.playCount || 0 }))}</span>
            </div>
          </div>
        `).join('')
      : `<div class="wrapped-empty">${escapeHtml(tW('wrapped.noTracks'))}</div>`;

    const topArtistsHtml = stats.topArtists && stats.topArtists.length > 0
      ? stats.topArtists.map((a, idx) => `
          <div class="wrapped-rank-item">
            <span class="wrapped-rank-num">#${idx + 1}</span>
            <div class="wrapped-rank-info">
              <span class="wrapped-rank-title">${escapeHtml(a.artist)}</span>
              <span class="wrapped-rank-sub">${escapeHtml(tW('wrapped.artistTracks', { n: a.count || 0 }))}</span>
            </div>
          </div>
        `).join('')
      : `<div class="wrapped-empty">${escapeHtml(tW('wrapped.noArtists'))}</div>`;

    content.innerHTML = `
      <div class="wrapped-kpi-grid">
        <div class="wrapped-kpi-card">
          <span class="wrapped-kpi-label">${escapeHtml(tW('wrapped.kpiTime'))}</span>
          <span class="wrapped-kpi-value">${escapeHtml(timeStr)}</span>
        </div>
        <div class="wrapped-kpi-card">
          <span class="wrapped-kpi-label">${escapeHtml(tW('wrapped.kpiLibrary'))}</span>
          <span class="wrapped-kpi-value">${stats.totalTracks || 0}</span>
        </div>
        <div class="wrapped-kpi-card">
          <span class="wrapped-kpi-label">${escapeHtml(tW('wrapped.kpiPlays'))}</span>
          <span class="wrapped-kpi-value">${stats.totalPlayCount || 0}</span>
        </div>
        <div class="wrapped-kpi-card">
          <span class="wrapped-kpi-label">${escapeHtml(tW('wrapped.kpiFx'))}</span>
          <span class="wrapped-kpi-value wrapped-kpi-fx">${escapeHtml(String(stats.favoriteFx || 'Normal').toUpperCase())}</span>
        </div>
      </div>

      <div class="wrapped-sections-grid">
        <div class="wrapped-section">
          <h3 class="wrapped-section-title">${escapeHtml(tW('wrapped.topTracks'))}</h3>
          <div class="wrapped-rank-list">${topTracksHtml}</div>
        </div>
        <div class="wrapped-section">
          <h3 class="wrapped-section-title">${escapeHtml(tW('wrapped.topArtists'))}</h3>
          <div class="wrapped-rank-list">${topArtistsHtml}</div>
        </div>
      </div>
    `;
  }

  function copySummaryText() {
    if (!cachedStats) return;
    const timeStr = tW('wrapped.hoursMinutes', { h: cachedStats.totalHours || 0, m: cachedStats.totalMinutes || 0 });
    const top = cachedStats.topTracks?.[0];
    const topTitle = top?.title ? (top.artist ? `${top.title} (${top.artist})` : top.title) : tW('wrapped.copy.none');
    const text = [
      '--- Neptune Music Wrapped ---',
      tW('wrapped.copy.time', { time: timeStr }),
      tW('wrapped.copy.plays', { n: cachedStats.totalPlayCount || 0 }),
      tW('wrapped.copy.library', { n: cachedStats.totalTracks || 0 }),
      tW('wrapped.copy.fx', { fx: cachedStats.favoriteFx || 'Normal' }),
      tW('wrapped.copy.topTrack', { title: topTitle })
    ].join('\n');

    navigator.clipboard.writeText(text).then(() => {
      const btn = document.getElementById('wrapped-copy-btn');
      if (btn) {
        btn.textContent = tW('wrapped.copied');
        setTimeout(() => { btn.textContent = tW('wrapped.copyBtn'); }, 2000);
      }
    }).catch(() => {});
  }

  function escapeHtml(str) {
    return String(str || '').replace(/[&<>"']/g, (m) => ({
      '&': '&amp;',
      '<': '&lt;',
      '>': '&gt;',
      '"': '&quot;',
      "'": '&#39;'
    })[m]);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
