// Neptune Music - Gelişmiş Paylaşım Merkezi İstemci Mantığı
(function () {
  'use strict';
  const tShare = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);

  // Simgeli düğmelerde yalnızca yazı alanı değişir; textContent simgeyi ve çeviri etiketini silmesin.
  function setButtonLabel(button, text) {
    if (!button) return;
    const label = button.querySelector?.('span');
    if (label) label.textContent = text;
    else button.textContent = text;
  }

  function isNoTrackTitle(el, title) {
    return !title || el?.dataset?.i18n === 'player.noTrack' || title === tShare('player.noTrack');
  }

  let currentParsedData = null;
  let currentCode = '';
  let selectedTrackIndices = new Set();
  let exportMode = 'playlist'; // 'playlist' | 'track'
  let cachedLibraryTracks = [];
  let selectedTrackForExport = null;

  const STORAGE_KEY = 'neptune_share_history';

  function formatDuration(ms) {
    if (!ms || ms <= 0) return '--:--';
    const totalSeconds = Math.floor(ms / 1000);
    const minutes = Math.floor(totalSeconds / 60);
    const seconds = totalSeconds % 60;
    return `${minutes}:${seconds.toString().padStart(2, '0')}`;
  }

  function formatTotalDuration(ms) {
    if (!ms || ms <= 0) return '0 dk';
    const totalMinutes = Math.round(ms / 60000);
    if (totalMinutes < 60) return `${totalMinutes} dakika`;
    const hours = Math.floor(totalMinutes / 60);
    const mins = totalMinutes % 60;
    return `${hours} sa ${mins} dk`;
  }

  function formatDate(isoString) {
    try {
      const d = new Date(isoString);
      if (isNaN(d.getTime())) return '';
      const day = String(d.getDate()).padStart(2, '0');
      const mon = String(d.getMonth() + 1).padStart(2, '0');
      const year = d.getFullYear();
      const hour = String(d.getHours()).padStart(2, '0');
      const min = String(d.getMinutes()).padStart(2, '0');
      return `${day}.${mon}.${year} ${hour}:${min}`;
    } catch {
      return '';
    }
  }

  function escapeHtml(str) {
    if (typeof str !== 'string') return '';
    return str
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  function showStatus(element, text, type = 'info') {
    if (!element) return;
    element.hidden = false;
    element.className = `share-status-message ${type}`;
    element.textContent = text;
  }

  function hideStatus(element) {
    if (!element) return;
    element.hidden = true;
    element.textContent = '';
  }

  // --- Geçmiş (History) Yönetimi ---
  function getShareHistory() {
    try {
      const raw = localStorage.getItem(STORAGE_KEY);
      if (!raw) return [];
      const parsed = JSON.parse(raw);
      return Array.isArray(parsed) ? parsed : [];
    } catch {
      return [];
    }
  }

  function saveHistoryEntry(entry) {
    try {
      const history = getShareHistory();
      const newEntry = {
        id: Date.now() + '-' + Math.random().toString(36).slice(2, 7),
        type: entry.type || 'export', // 'export' | 'import'
        kind: entry.kind || 'playlist', // 'playlist' | 'track'
        title: entry.title || tShare('share.untitledShort'),
        author: entry.author || '',
        trackCount: entry.trackCount || 1,
        code: entry.code || '',
        timestamp: new Date().toISOString()
      };

      // Aynı kod varsa eskisini kaldırıp en başa al
      const filtered = history.filter(h => h.code !== newEntry.code || h.type !== newEntry.type);
      filtered.unshift(newEntry);

      // En fazla 80 kayıt sakla
      if (filtered.length > 80) filtered.length = 80;

      localStorage.setItem(STORAGE_KEY, JSON.stringify(filtered));
    } catch (e) {
      console.warn('Paylaşım geçmişi kaydedilemedi:', e);
    }
  }

  function deleteHistoryEntry(id) {
    try {
      const history = getShareHistory().filter(h => h.id !== id);
      localStorage.setItem(STORAGE_KEY, JSON.stringify(history));
      renderHistory();
    } catch (e) {
      console.warn('Geçmiş silinemedi:', e);
    }
  }

  function clearAllHistory() {
    try {
      localStorage.removeItem(STORAGE_KEY);
      renderHistory();
    } catch (e) {
      console.warn('Geçmiş temizlenemedi:', e);
    }
  }

  function renderHistory() {
    const listEl = document.getElementById('share-history-list');
    const emptyEl = document.getElementById('share-history-empty');
    if (!listEl) return;

    const history = getShareHistory();
    if (history.length === 0) {
      listEl.innerHTML = '';
      if (emptyEl) emptyEl.hidden = false;
      return;
    }

    if (emptyEl) emptyEl.hidden = true;
    listEl.innerHTML = '';

    history.forEach(item => {
      const card = document.createElement('div');
      card.className = 'share-history-item';

      const typeLabel = item.type === 'export' ? tShare('share.histCreated') : tShare('share.histImported');
      const typeClass = item.type === 'export' ? 'export' : 'import';
      const kindLabel = item.kind === 'track' ? tShare('share.kindTrack') : tShare('share.kindPlaylist');
      const authorText = item.author ? escapeHtml(tShare('share.sharedBy', { name: item.author })) : '';
      const countText = escapeHtml(tShare('share.songCount', { n: item.trackCount }));
      const dateText = formatDate(item.timestamp);

      card.innerHTML = `
        <div class="history-meta">
          <div class="history-badge-row">
            <span class="history-type-badge ${typeClass}">${typeLabel}</span>
            <span class="history-kind-badge">${kindLabel}</span>
            <span style="color: #64748b; font-size: 0.75rem;">${dateText}</span>
          </div>
          <div class="history-title">${escapeHtml(item.title)}</div>
          <div class="history-details">
            <span>${countText}</span>
            ${authorText ? `<span>•</span><span>${authorText}</span>` : ''}
          </div>
        </div>
        <div class="history-actions">
          <button type="button" class="history-btn history-copy-btn" title="${escapeHtml(tShare('share.copyCodeBtn'))}">${escapeHtml(tShare('share.copyCodeBtn'))}</button>
          <button type="button" class="history-btn history-inspect-btn" title="${escapeHtml(tShare('share.histInspectTitle'))}">${escapeHtml(tShare('share.histInspect'))}</button>
          <button type="button" class="history-btn danger history-del-btn" title="${escapeHtml(tShare('share.histDeleteTitle'))}">${escapeHtml(tShare('share.histDelete'))}</button>
        </div>
      `;

      // Buton aksiyonları
      const copyBtn = card.querySelector('.history-copy-btn');
      copyBtn?.addEventListener('click', async () => {
        try {
          await navigator.clipboard.writeText(item.code);
          copyBtn.textContent = tShare('share.copied');
          setTimeout(() => { copyBtn.textContent = tShare('share.copyCodeBtn'); }, 2000);
        } catch {
          // Geri dönüş
        }
      });

      const inspectBtn = card.querySelector('.history-inspect-btn');
      inspectBtn?.addEventListener('click', () => {
        const importTabBtn = document.getElementById('share-tab-import-btn');
        const importInput = document.getElementById('share-import-input');
        const validateBtn = document.getElementById('share-validate-btn');
        if (importTabBtn) importTabBtn.click();
        if (importInput) importInput.value = item.code;
        if (validateBtn) validateBtn.click();
      });

      const delBtn = card.querySelector('.history-del-btn');
      delBtn?.addEventListener('click', () => {
        deleteHistoryEntry(item.id);
      });

      listEl.appendChild(card);
    });
  }

  function initShareCenter() {
    const viewShare = document.getElementById('view-share');
    if (!viewShare) return;

    // Sekmeler
    const tabExportBtn = document.getElementById('share-tab-export-btn');
    const tabImportBtn = document.getElementById('share-tab-import-btn');
    const tabHistoryBtn = document.getElementById('share-tab-history-btn');
    const contentExport = document.getElementById('share-content-export');
    const contentImport = document.getElementById('share-content-import');
    const contentHistory = document.getElementById('share-content-history');

    function switchTab(tab) {
      tabExportBtn?.classList.toggle('active', tab === 'export');
      tabImportBtn?.classList.toggle('active', tab === 'import');
      tabHistoryBtn?.classList.toggle('active', tab === 'history');

      contentExport?.classList.toggle('active', tab === 'export');
      contentImport?.classList.toggle('active', tab === 'import');
      contentHistory?.classList.toggle('active', tab === 'history');

      if (tab === 'export') {
        loadExportPlaylists();
        loadExportTracks();
        prefillAuthor();
      } else if (tab === 'history') {
        renderHistory();
      }
    }

    tabExportBtn?.addEventListener('click', () => switchTab('export'));
    tabImportBtn?.addEventListener('click', () => switchTab('import'));
    tabHistoryBtn?.addEventListener('click', () => switchTab('history'));

    const clearHistoryBtn = document.getElementById('share-clear-history-btn');
    clearHistoryBtn?.addEventListener('click', async () => {
      if (await (window.__neptuneConfirm || window.confirm)(tShare('share.clearHistoryConfirm'))) {
        clearAllHistory();
      }
    });

    // --- DIŞA AKTARMA (EXPORT) BÖLÜMÜ ---
    const modePlaylistBtn = document.getElementById('share-mode-playlist-btn');
    const modeTrackBtn = document.getElementById('share-mode-track-btn');
    const exportPlaylistSection = document.getElementById('share-export-playlist-section');
    const exportTrackSection = document.getElementById('share-export-track-section');

    function setExportMode(mode) {
      exportMode = mode;
      modePlaylistBtn?.classList.toggle('active', mode === 'playlist');
      modeTrackBtn?.classList.toggle('active', mode === 'track');
      if (exportPlaylistSection) exportPlaylistSection.hidden = (mode !== 'playlist');
      if (exportTrackSection) exportTrackSection.hidden = (mode !== 'track');

      if (mode === 'playlist') {
        loadExportPlaylists();
      } else {
        loadExportTracks();
      }
    }

    modePlaylistBtn?.addEventListener('click', () => setExportMode('playlist'));
    modeTrackBtn?.addEventListener('click', () => setExportMode('track'));

    // Çalma Listesi Seçimi
    const playlistSelect = document.getElementById('share-playlist-select');
    const generateBtn = document.getElementById('share-generate-btn');
    const previewBox = document.getElementById('share-playlist-preview');
    const previewTitle = document.getElementById('share-preview-title');
    const previewCount = document.getElementById('share-preview-count');

    // Tek Şarkı Seçimi
    const trackSelect = document.getElementById('share-track-select');
    const nowPlayingBtn = document.getElementById('share-now-playing-btn');
    const generateTrackBtn = document.getElementById('share-generate-track-btn');
    const trackPreviewBox = document.getElementById('share-track-preview');
    const trackPreviewTitle = document.getElementById('share-track-preview-title');
    const trackPreviewMeta = document.getElementById('share-track-preview-meta');

    // Ortak Meta Veriler
    const authorInput = document.getElementById('share-author-input');
    const genreInput = document.getElementById('share-genre-input');
    const descInput = document.getElementById('share-desc-input');

    // Sonuç Kartı ve Aksiyonlar
    const exportResultCard = document.getElementById('share-export-result-card');
    const generatedCodeArea = document.getElementById('share-generated-code');
    const copyCodeBtn = document.getElementById('share-copy-code-btn');
    const copyBtnText = document.getElementById('share-copy-btn-text');
    const copySocialBtn = document.getElementById('share-copy-social-btn');
    const copySocialBtnText = document.getElementById('share-copy-social-btn-text');
    const exportFileBtn = document.getElementById('share-export-file-btn');

    async function loadExportPlaylists() {
      if (!window.neptune?.getPlaylists || !playlistSelect) return;
      try {
        const playlists = await window.neptune.getPlaylists();
        const selectedValue = playlistSelect.value;
        playlistSelect.innerHTML = `<option value="" data-i18n="share.selectPlaylistPlaceholder">${escapeHtml(tShare('share.selectPlaylistPlaceholder'))}</option>`;

        for (const pl of playlists) {
          const opt = document.createElement('option');
          opt.value = pl.id;
          const trackCount = Array.isArray(pl.tracks) ? pl.tracks.length : 0;
          opt.textContent = tShare('share.playlistOption', { name: pl.name || tShare('share.untitled'), n: trackCount });
          playlistSelect.appendChild(opt);
        }

        if (selectedValue && playlists.some((p) => p.id === selectedValue)) {
          playlistSelect.value = selectedValue;
        } else {
          if (previewBox) previewBox.hidden = true;
          if (generateBtn) generateBtn.disabled = true;
        }
      } catch (err) {
        console.error('Çalma listeleri alınamadı:', err);
      }
    }

    async function loadExportTracks() {
      if (!window.neptune?.getLibrary || !trackSelect) return;
      try {
        const tracks = await window.neptune.getLibrary();
        cachedLibraryTracks = Array.isArray(tracks) ? tracks : [];
        const selectedValue = trackSelect.value;
        trackSelect.innerHTML = `<option value="" data-i18n="share.selectTrackPlaceholder">${escapeHtml(tShare('share.selectTrackPlaceholder'))}</option>`;

        for (const t of cachedLibraryTracks) {
          const opt = document.createElement('option');
          opt.value = t.id;
          opt.textContent = `${t.title || tShare('share.untitledSong')} - ${t.artist || tShare('share.unknownArtist')}`;
          trackSelect.appendChild(opt);
        }

        if (selectedValue && cachedLibraryTracks.some((t) => t.id === selectedValue)) {
          trackSelect.value = selectedValue;
        }
      } catch (err) {
        console.error('Kütüphane şarkıları alınamadı:', err);
      }
    }

    playlistSelect?.addEventListener('change', async () => {
      const id = playlistSelect.value;
      if (!id) {
        if (previewBox) previewBox.hidden = true;
        if (generateBtn) generateBtn.disabled = true;
        if (exportResultCard) exportResultCard.hidden = true;
        return;
      }
      try {
        const playlists = await window.neptune.getPlaylists();
        const pl = playlists.find((p) => p.id === id);
        if (pl) {
          const trackCount = Array.isArray(pl.tracks) ? pl.tracks.length : 0;
          if (previewTitle) previewTitle.textContent = pl.name || tShare('share.untitled');
          if (previewCount) previewCount.textContent = tShare('share.songCount', { n: trackCount });
          if (previewBox) previewBox.hidden = false;
          if (generateBtn) generateBtn.disabled = trackCount === 0;
        }
      } catch (err) {
        console.error(err);
      }
    });

    trackSelect?.addEventListener('change', () => {
      const id = trackSelect.value;
      if (!id) {
        selectedTrackForExport = null;
        if (trackPreviewBox) trackPreviewBox.hidden = true;
        if (generateTrackBtn) generateTrackBtn.disabled = true;
        return;
      }
      const track = cachedLibraryTracks.find(t => t.id === id);
      if (track) {
        selectedTrackForExport = track;
        if (trackPreviewTitle) trackPreviewTitle.textContent = `${track.title} - ${track.artist || tShare('share.unknownArtist')}`;
        if (trackPreviewMeta) trackPreviewMeta.textContent = `${formatDuration(track.durationMs)} • ${track.album || tShare('share.single')}`;
        if (trackPreviewBox) trackPreviewBox.hidden = false;
        if (generateTrackBtn) generateTrackBtn.disabled = false;
      }
    });

    // Şu an çalan şarkıyı hızlı seçme butonu
    nowPlayingBtn?.addEventListener('click', async () => {
      const playerTitleEl = document.getElementById('player-title');
      const playerArtistEl = document.getElementById('player-artist');
      const title = playerTitleEl?.textContent?.trim();
      const artist = playerArtistEl?.textContent?.trim();

      if (isNoTrackTitle(playerTitleEl, title)) {
        alert(tShare('share.noActiveTrack'));
        return;
      }

      // Kütüphaneden eşleşen şarkıyı bul
      if (cachedLibraryTracks.length === 0) {
        await loadExportTracks();
      }

      const match = cachedLibraryTracks.find(t =>
        (t.title && t.title.toLowerCase() === title.toLowerCase()) ||
        (t.artist && artist && t.artist.toLowerCase() === artist.toLowerCase() && t.title && t.title.toLowerCase().includes(title.toLowerCase()))
      );

      if (match) {
        if (trackSelect) trackSelect.value = match.id;
        selectedTrackForExport = match;
        if (trackPreviewTitle) trackPreviewTitle.textContent = `${match.title} - ${match.artist || tShare('share.unknownArtist')}`;
        if (trackPreviewMeta) trackPreviewMeta.textContent = `${formatDuration(match.durationMs)} • ${match.album || tShare('share.single')}`;
        if (trackPreviewBox) trackPreviewBox.hidden = false;
        if (generateTrackBtn) generateTrackBtn.disabled = false;
      } else {
        // Eşleşme yoksa doğrudan çalan bilgilerini temel alan nesne oluştur
        selectedTrackForExport = {
          title: title,
          artist: artist && artist !== '—' ? artist : tShare('share.unknownArtist'),
          durationMs: 0
        };
        if (trackPreviewTitle) trackPreviewTitle.textContent = `${title} - ${selectedTrackForExport.artist}`;
        if (trackPreviewMeta) trackPreviewMeta.textContent = tShare('share.nowPlayingMeta');
        if (trackPreviewBox) trackPreviewBox.hidden = false;
        if (generateTrackBtn) generateTrackBtn.disabled = false;
      }
    });

    async function prefillAuthor() {
      if (authorInput && !authorInput.value && window.neptune?.discordAuthGetProfile) {
        try {
          const profile = await window.neptune.discordAuthGetProfile();
          if (profile?.auth?.globalName || profile?.auth?.username) {
            authorInput.value = profile.auth.globalName || profile.auth.username;
          }
        } catch {
          // Boş kalır
        }
      }
    }

    // Çalma Listesi Kodu Oluştur
    generateBtn?.addEventListener('click', async () => {
      const id = playlistSelect.value;
      if (!id || !window.neptune?.shareCenterGenerateCode) return;

      generateBtn.disabled = true;
      generateBtn.textContent = tShare('share.generating');

      const author = (authorInput?.value || '').trim();
      const genre = (genreInput?.value || '').trim();
      const description = (descInput?.value || '').trim();

      try {
        const code = await window.neptune.shareCenterGenerateCode(id, { author, genre, description });
        if (generatedCodeArea) generatedCodeArea.value = code;
        if (exportResultCard) exportResultCard.hidden = false;

        // Geçmişe kaydet
        const playlists = await window.neptune.getPlaylists();
        const pl = playlists.find(p => p.id === id);
        saveHistoryEntry({
          type: 'export',
          kind: 'playlist',
          title: pl?.name || tShare('share.kindPlaylist'),
          author,
          trackCount: Array.isArray(pl?.tracks) ? pl.tracks.length : 0,
          code
        });
      } catch (err) {
        alert(tShare('share.generateError', { msg: err?.message || err }));
      } finally {
        generateBtn.disabled = false;
        generateBtn.textContent = tShare('share.generatePlaylistBtn');
      }
    });

    // Tek Şarkı Kodu Oluştur
    generateTrackBtn?.addEventListener('click', async () => {
      if (!selectedTrackForExport || !window.neptune?.shareCenterGenerateTrackCode) return;

      generateTrackBtn.disabled = true;
      generateTrackBtn.textContent = tShare('share.generatingTrack');

      const author = (authorInput?.value || '').trim();
      const genre = (genreInput?.value || '').trim();
      const description = (descInput?.value || '').trim();

      try {
        const code = await window.neptune.shareCenterGenerateTrackCode(selectedTrackForExport, { author, genre, description });
        if (generatedCodeArea) generatedCodeArea.value = code;
        if (exportResultCard) exportResultCard.hidden = false;

        // Geçmişe kaydet
        saveHistoryEntry({
          type: 'export',
          kind: 'track',
          title: selectedTrackForExport.title || tShare('share.colTitle'),
          author,
          trackCount: 1,
          code
        });
      } catch (err) {
        alert(tShare('share.generateTrackError', { msg: err?.message || err }));
      } finally {
        generateTrackBtn.disabled = false;
        generateTrackBtn.textContent = tShare('share.generateTrackBtn');
      }
    });

    // Kodu Kopyala
    copyCodeBtn?.addEventListener('click', async () => {
      const code = generatedCodeArea?.value;
      if (!code) return;
      try {
        await navigator.clipboard.writeText(code);
      } catch {
        generatedCodeArea.select();
        document.execCommand('copy');
      }
      if (copyBtnText) copyBtnText.textContent = tShare('share.copied');
      setTimeout(() => {
        if (copyBtnText) copyBtnText.textContent = tShare('share.copyCodeBtn');
      }, 2000);
    });

    // Discord / Sosyal Medya Metnini Kopyala
    copySocialBtn?.addEventListener('click', async () => {
      const code = generatedCodeArea?.value;
      if (!code || !window.neptune?.shareCenterFormatSocial) return;

      try {
        const formatted = await window.neptune.shareCenterFormatSocial(code);
        await navigator.clipboard.writeText(formatted);
        if (copySocialBtnText) copySocialBtnText.textContent = tShare('share.socialCopied');
        setTimeout(() => {
          if (copySocialBtnText) copySocialBtnText.textContent = tShare('share.copySocialBtn');
        }, 2000);
      } catch (err) {
        alert(tShare('share.socialError', { msg: err?.message || err }));
      }
    });

    // Dosya Olarak İndir (.neptuneplay)
    exportFileBtn?.addEventListener('click', async () => {
      const code = generatedCodeArea?.value;
      if (!code || !window.neptune?.shareCenterExportFile) return;

      try {
        const result = await window.neptune.shareCenterExportFile(code);
        if (result && !result.canceled) {
          alert(tShare('share.fileSaved'));
        }
      } catch (err) {
        alert(tShare('share.fileSaveError', { msg: err?.message || err }));
      }
    });

    // --- İÇE AKTARMA (IMPORT) BÖLÜMÜ ---
    const importInput = document.getElementById('share-import-input');
    const validateBtn = document.getElementById('share-validate-btn');
    const clearImportBtn = document.getElementById('share-clear-import-btn');
    const pasteBtn = document.getElementById('share-paste-btn');
    const importFileDialogBtn = document.getElementById('share-import-file-dialog-btn');
    const importStatus = document.getElementById('share-import-status');
    const importResultCard = document.getElementById('share-import-result-card');
    const importMetaTitle = document.getElementById('share-import-meta-title');
    const importMetaAuthor = document.getElementById('share-import-meta-author');
    const importMetaGenre = document.getElementById('share-import-meta-genre');
    const importMetaCount = document.getElementById('share-import-meta-count');
    const importMetaDuration = document.getElementById('share-import-meta-duration');
    const importStatsBox = document.getElementById('share-import-stats-box');
    const previewTableBody = document.getElementById('share-preview-table-body');
    const previewSearchInput = document.getElementById('share-preview-search-input');
    const selectAllCheckbox = document.getElementById('share-select-all-checkbox');
    const selectionCountBadge = document.getElementById('share-selection-count-badge');
    const confirmImportBtn = document.getElementById('share-confirm-import-btn');
    const confirmImportBtnText = document.getElementById('share-confirm-import-btn-text');

    // Hedef Konum Elemanları
    const targetNewRadio = document.getElementById('share-target-new-radio');
    const targetExistingRadio = document.getElementById('share-target-existing-radio');
    const targetNewInputWrap = document.getElementById('share-target-new-input-wrap');
    const targetExistingSelectWrap = document.getElementById('share-target-existing-select-wrap');
    const targetNewNameInput = document.getElementById('share-target-new-name');
    const targetExistingSelect = document.getElementById('share-target-existing-select');

    function updateDestinationVisibility() {
      const isExisting = targetExistingRadio?.checked;
      if (targetNewInputWrap) targetNewInputWrap.hidden = isExisting;
      if (targetExistingSelectWrap) targetExistingSelectWrap.hidden = !isExisting;
    }

    targetNewRadio?.addEventListener('change', updateDestinationVisibility);
    targetExistingRadio?.addEventListener('change', updateDestinationVisibility);

    async function loadImportDestinationPlaylists() {
      if (!window.neptune?.getPlaylists || !targetExistingSelect) return;
      try {
        const playlists = await window.neptune.getPlaylists();
        targetExistingSelect.innerHTML = `<option value="">${escapeHtml(tShare('share.destSelectPlaceholder'))}</option>`;
        for (const pl of playlists) {
          const opt = document.createElement('option');
          opt.value = pl.id;
          opt.textContent = tShare('share.playlistOption', { name: pl.name || tShare('share.untitled'), n: Array.isArray(pl.tracks) ? pl.tracks.length : 0 });
          targetExistingSelect.appendChild(opt);
        }
      } catch (err) {
        console.warn(err);
      }
    }

    // Panodan Yapıştır
    pasteBtn?.addEventListener('click', async () => {
      try {
        const text = await navigator.clipboard.readText();
        if (text && importInput) {
          importInput.value = text.trim();
          validateBtn?.click();
        }
      } catch (err) {
        showStatus(importStatus, tShare('share.clipboardError', { msg: err?.message || err }), 'error');
      }
    });

    // Dosyadan İçe Aktar
    importFileDialogBtn?.addEventListener('click', async () => {
      if (!window.neptune?.shareCenterImportFileDialog) return;
      try {
        const result = await window.neptune.shareCenterImportFileDialog();
        if (result && !result.canceled && result.code) {
          if (importInput) importInput.value = result.code;
          validateBtn?.click();
        }
      } catch (err) {
        showStatus(importStatus, tShare('share.fileReadError', { msg: err?.message || err }), 'error');
      }
    });

    // Sürükle ve Bırak (Drag & Drop)
    if (importInput) {
      importInput.addEventListener('dragover', (e) => {
        e.preventDefault();
        importInput.classList.add('dragover');
      });
      importInput.addEventListener('dragleave', () => {
        importInput.classList.remove('dragover');
      });
      importInput.addEventListener('drop', (e) => {
        e.preventDefault();
        importInput.classList.remove('dragover');

        const files = e.dataTransfer?.files;
        if (files && files.length > 0) {
          const file = files[0];
          const reader = new FileReader();
          reader.onload = (event) => {
            const content = event.target?.result;
            if (typeof content === 'string') {
              try {
                // JSON ise kod ayıkla
                if (content.includes('neptune_share_file') || content.trim().startsWith('{')) {
                  const parsed = JSON.parse(content);
                  importInput.value = parsed.code || content.trim();
                } else {
                  importInput.value = content.trim();
                }
                validateBtn?.click();
              } catch {
                importInput.value = content.trim();
                validateBtn?.click();
              }
            }
          };
          reader.readAsText(file);
        } else {
          const text = e.dataTransfer?.getData('text');
          if (text) {
            importInput.value = text.trim();
            validateBtn?.click();
          }
        }
      });
    }

    function updateSelectionBadge() {
      const total = currentParsedData?.tracks?.length || 0;
      const selected = selectedTrackIndices.size;
      if (selectionCountBadge) {
        selectionCountBadge.textContent = selected === total
          ? tShare('share.allSelectedCount', { n: total })
          : tShare('share.someSelected', { selected, total });
      }
      if (confirmImportBtnText) {
        confirmImportBtnText.textContent = selected === total
          ? tShare('share.importAll')
          : tShare('share.importSelected', { n: selected });
      }
      if (selectAllCheckbox) {
        selectAllCheckbox.checked = (selected === total && total > 0);
        selectAllCheckbox.indeterminate = (selected > 0 && selected < total);
      }
    }

    selectAllCheckbox?.addEventListener('change', () => {
      const checked = selectAllCheckbox.checked;
      const checkboxes = document.querySelectorAll('.share-track-checkbox');
      checkboxes.forEach((cb) => {
        cb.checked = checked;
        const index = parseInt(cb.dataset.index, 10);
        if (checked) {
          selectedTrackIndices.add(index);
        } else {
          selectedTrackIndices.delete(index);
        }
      });
      updateSelectionBadge();
    });

    // Arama Filtresi
    previewSearchInput?.addEventListener('input', () => {
      const query = (previewSearchInput.value || '').trim().toLowerCase();
      const rows = previewTableBody?.querySelectorAll('tr');
      if (!rows) return;

      rows.forEach(tr => {
        const text = tr.textContent.toLowerCase();
        tr.style.display = (!query || text.includes(query)) ? '' : 'none';
      });
    });

    // Kod Doğrulama ve İnceleme
    validateBtn?.addEventListener('click', async () => {
      const code = (importInput?.value || '').trim();
      hideStatus(importStatus);
      if (importResultCard) importResultCard.hidden = true;

      if (!code) {
        showStatus(importStatus, tShare('share.pasteCodeFirst'), 'error');
        return;
      }

      validateBtn.disabled = true;
      setButtonLabel(validateBtn, tShare('share.checking'));

      try {
        const result = await window.neptune.shareCenterParseCode(code);
        currentParsedData = result;
        currentCode = code;

        if (importMetaTitle) importMetaTitle.textContent = result.title;
        if (importMetaAuthor) importMetaAuthor.textContent = result.author || tShare('share.notSpecified');
        if (importMetaGenre) importMetaGenre.textContent = result.genre || tShare('share.notSpecified');
        if (importMetaCount) importMetaCount.textContent = tShare('share.songCount', { n: result.count });
        if (importMetaDuration) importMetaDuration.textContent = formatTotalDuration(result.totalDurationMs);

        // İstatistik ve On Yıllık Dönem Rozetleri
        if (importStatsBox) {
          let pillsHtml = '';
          if (result.type === 'track') {
            pillsHtml += `<span class="share-stat-pill">${escapeHtml(tShare('share.pillSingle'))}</span>`;
          }
          if (result.stats?.artistCount) {
            pillsHtml += `<span class="share-stat-pill">${escapeHtml(tShare('share.pillArtists', { n: result.stats.artistCount }))}</span>`;
          }
          if (result.stats?.albumCount) {
            pillsHtml += `<span class="share-stat-pill">${escapeHtml(tShare('share.pillAlbums', { n: result.stats.albumCount }))}</span>`;
          }
          if (result.stats?.topArtists && result.stats.topArtists.length > 0) {
            const topList = result.stats.topArtists.map(a => `${escapeHtml(a.artist)} (${a.count})`).join(', ');
            pillsHtml += `<span class="share-stat-pill">${tShare('share.pillTop', { list: topList })}</span>`;
          }
          // On Yıllık Dönemler
          if (result.stats?.topDecades && result.stats.topDecades.length > 0) {
            result.stats.topDecades.forEach(dec => {
              pillsHtml += `<span class="share-stat-pill decade">${escapeHtml(tShare('share.decadeCount', { decade: dec.decade, n: dec.count }))}</span>`;
            });
          }
          if (Array.isArray(result.tags) && result.tags.length > 0) {
            pillsHtml += result.tags.map(t => `<span class="share-stat-pill">#${escapeHtml(t)}</span>`).join('');
          }
          importStatsBox.innerHTML = pillsHtml;
          importStatsBox.hidden = !pillsHtml;
        }

        // Hedef Konum Ön Hazırlığı
        if (targetNewNameInput) {
          targetNewNameInput.value = result.title || tShare('share.importedListName');
        }
        await loadImportDestinationPlaylists();
        updateDestinationVisibility();

        // Şarkı Tablosunu Doldur
        if (previewTableBody) {
          previewTableBody.innerHTML = '';
          selectedTrackIndices = new Set();
          (result.tracks || []).forEach((t, index) => {
            selectedTrackIndices.add(index);
            const tr = document.createElement('tr');
            const genreYear = [t.genre, t.year].filter(Boolean).join(' • ') || '-';
            tr.innerHTML = `
              <td style="width: 32px">
                <input type="checkbox" class="share-track-checkbox" data-index="${index}" checked />
              </td>
              <td style="color: #64748b">${index + 1}</td>
              <td><strong>${escapeHtml(t.title)}</strong></td>
              <td style="color: #94a3b8">${escapeHtml(t.artist || tShare('share.unknownArtist'))}</td>
              <td style="color: #64748b; font-size: 0.84rem;">${escapeHtml(t.album || '-')}</td>
              <td style="color: #38bdf8; font-size: 0.82rem;">${escapeHtml(genreYear)}</td>
              <td style="text-align: right; color: #64748b">${formatDuration(t.durationMs)}</td>
            `;

            const cb = tr.querySelector('.share-track-checkbox');
            cb?.addEventListener('change', () => {
              if (cb.checked) {
                selectedTrackIndices.add(index);
              } else {
                selectedTrackIndices.delete(index);
              }
              updateSelectionBadge();
            });

            previewTableBody.appendChild(tr);
          });
        }

        if (previewSearchInput) previewSearchInput.value = '';
        updateSelectionBadge();

        if (importResultCard) importResultCard.hidden = false;
        showStatus(importStatus, tShare('share.verifyOk'), 'success');
      } catch (err) {
        currentParsedData = null;
        currentCode = '';
        showStatus(importStatus, tShare('share.verifyError', { msg: err?.message || err }), 'error');
      } finally {
        validateBtn.disabled = false;
        setButtonLabel(validateBtn, tShare('share.validateBtn'));
      }
    });

    clearImportBtn?.addEventListener('click', () => {
      if (importInput) importInput.value = '';
      hideStatus(importStatus);
      if (importResultCard) importResultCard.hidden = true;
      currentParsedData = null;
      currentCode = '';
      selectedTrackIndices.clear();
    });

    // İçe Aktarma Onayı
    confirmImportBtn?.addEventListener('click', async () => {
      if (!currentCode || !window.neptune?.shareCenterImportCode) return;

      if (selectedTrackIndices.size === 0) {
        alert(tShare('share.selectAtLeastOne'));
        return;
      }

      const selectedIndices = Array.from(selectedTrackIndices).sort((a, b) => a - b);
      const isExisting = targetExistingRadio?.checked;
      const targetPlaylistId = isExisting ? targetExistingSelect?.value : 'new';
      const newPlaylistName = targetNewNameInput?.value?.trim() || currentParsedData?.title;

      if (isExisting && !targetPlaylistId) {
        alert(tShare('share.selectTarget'));
        return;
      }

      confirmImportBtn.disabled = true;
      setButtonLabel(confirmImportBtn, tShare('share.importing'));

      try {
        const imported = await window.neptune.shareCenterImportCode(currentCode, {
          selectedIndices,
          targetPlaylistId,
          newPlaylistName
        });

        // Geçmişe kaydet
        saveHistoryEntry({
          type: 'import',
          kind: currentParsedData?.type || 'playlist',
          title: imported.name || currentParsedData?.title || tShare('share.importedListName'),
          author: currentParsedData?.author || '',
          trackCount: imported.trackCount || selectedIndices.length,
          code: currentCode
        });

        showStatus(importStatus, tShare('share.importDone', { name: imported.name, n: imported.trackCount }), 'success');
        window.dispatchEvent(new CustomEvent('neptune:playlists-refresh'));
        window.dispatchEvent(new CustomEvent('neptune:library-refresh'));
        if (importResultCard) importResultCard.hidden = true;
        if (importInput) importInput.value = '';
        currentParsedData = null;
        currentCode = '';
        selectedTrackIndices.clear();
      } catch (err) {
        showStatus(importStatus, tShare('share.importError', { msg: err?.message || err }), 'error');
      } finally {
        confirmImportBtn.disabled = false;
        updateSelectionBadge();
      }
    });

    // Dil değişince geçmiş kartları ve seçim sayacı seçilen dilde yeniden yazılır.
    window.addEventListener('neptune:language-changed', () => {
      if (contentHistory?.classList.contains('active')) renderHistory();
      if (currentParsedData) updateSelectionBadge();
    });

    // Gezinme tetikleyicisi
    const navShare = document.getElementById('nav-share');
    navShare?.addEventListener('click', () => {
      switchTab('export');
    });

    // İlk yükleme
    loadExportPlaylists();
    loadExportTracks();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initShareCenter);
  } else {
    initShareCenter();
  }
})();
