// Neptune Music - Canli Sarki Sozleri ve AI Ilerleme Takip Motoru
// Canli Whisper transkripsiyonu ve NLLB ceviri islemlerinde yuzde (%) gostergesi,
// AI altyazidan cevrimici resmi sozlere gecis ve dinamik soz guncelleme.

(() => {
  'use strict';

  const tLyrics = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  function updateAiProgress(label, pct, done = false) {
    const wrap = document.getElementById('lyrics-ai-progress-wrap');
    if (!wrap) return;

    if (done || pct >= 100) {
      const fillEl = document.getElementById('lyrics-ai-progress-fill');
      const pctEl = document.getElementById('lyrics-ai-progress-pct');
      if (fillEl) fillEl.style.width = '100%';
      if (pctEl) pctEl.textContent = '%100';
      setTimeout(() => {
        wrap.hidden = true;
      }, 700);
      return;
    }

    wrap.hidden = false;
    const labelEl = document.getElementById('lyrics-ai-progress-label');
    const pctEl = document.getElementById('lyrics-ai-progress-pct');
    const fillEl = document.getElementById('lyrics-ai-progress-fill');

    if (labelEl && label) labelEl.textContent = label;
    if (pctEl) pctEl.textContent = tLyrics('ui.percent', { n: Math.max(0, Math.min(100, pct || 0)) });
    if (fillEl) fillEl.style.width = `${Math.max(0, Math.min(100, pct || 0))}%`;
  }

  // Canlı çeviri parçaları (NLLB) geldikçe mevcut şarkı sözü satırlarını bozmadan
  // sadece ilgili satırın çeviri alanını günceller ve tahmini yüzdeyi gösterir.
  if (window.neptune?.onLyricsTranslationPartial) {
    window.neptune.onLyricsTranslationPartial(({ lines, progress, done }) => {
      if (typeof progress === 'number') {
        updateAiProgress(tLyrics('lyrics.aiTranslating'), progress, done);
      }

      const host = document.getElementById('lyrics-lines');
      if (!host || !Array.isArray(lines)) return;
      lines.forEach((l, index) => {
        if (!l || !l.translation) return;
        const target = host.querySelector(`.lyrics-line-translation[data-idx="${index}"]`);
        if (target) {
          target.textContent = l.translation;
          target.hidden = false;
        }
      });
    });
  }

  // Canlı söz tanıma (Whisper) parçaları gelirken satırları data-idx ile güvenle gösterir
  // ve transkripsiyon ilerleme yüzdesini (%0 - %100) canlı olarak yansıtır.
  if (window.neptune?.onLyricsPartial) {
    window.neptune.onLyricsPartial(({ lines, done, progress }) => {
      if (typeof progress === 'number') {
        updateAiProgress(tLyrics('lyrics.aiSubtitles'), progress, done);
      }

      const host = document.getElementById('lyrics-lines');
      const statusEl = document.getElementById('lyrics-status');
      const emptyBox = document.getElementById('lyrics-empty-ai-box');
      if (!host || !Array.isArray(lines) || !lines.length) return;

      if (emptyBox) emptyBox.hidden = true;
      if (statusEl) statusEl.hidden = true;

      // Eğer ana oynatıcı zaten resmi senkron internet sözlerini yerleştirdiyse
      // veya kullanıcı "AI ile Altyazı Çıkart" demeden arka planda transkripsiyon geldiyse DOM'u ezme!
      if (typeof window.__neptuneHasOfficialLyrics === 'function' && window.__neptuneHasOfficialLyrics()) return;

      // Eğer ana oynatıcı zaten tam satırları yerleştirdiyse DOM'u gereksiz ezme
      const existingIndexed = host.querySelectorAll('.lyrics-line[data-idx]');
      if (existingIndexed.length >= lines.length && !done) return;

      host.innerHTML = lines.map((l, index) => {
        const text = String(l.text || '').replace(/[&<>"']/g, (m) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[m]));
        const trans = l.translation ? String(l.translation).replace(/[&<>"']/g, (m) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[m])) : '';
        return `
          <div class="lyrics-line" data-idx="${index}">
            <div class="lyrics-line-text">${text}</div>
            <div class="lyrics-line-translation" data-idx="${index}" ${trans ? '' : 'hidden'}>${trans}</div>
          </div>
        `;
      }).join('');
    });
  }

  // İnternetten Söz Getir / Çevrimdışı AI Altyazısından Resmi Sözlere Geri Dönme Mekanizması
  function showToast(msg) {
    if (typeof window.showToast === 'function') {
      window.showToast(msg);
    } else {
      const container = document.getElementById('toast-container');
      if (container) {
        const toast = document.createElement('div');
        toast.className = 'toast';
        toast.textContent = msg;
        container.appendChild(toast);
        setTimeout(() => toast.remove(), 2600);
      }
    }
  }

  async function handleFetchOnlineLyrics() {
    let track = window.__neptuneGetCurrentTrack?.();
    if (!track || !track.title) {
      const titleEl = document.getElementById('lyrics-side-title') || document.getElementById('lyrics-track-title') || document.getElementById('player-title') || document.querySelector('.now-playing-title') || document.querySelector('#current-title');
      const artistEl = document.getElementById('lyrics-side-artist') || document.getElementById('lyrics-track-artist') || document.getElementById('player-artist') || document.querySelector('.now-playing-artist') || document.querySelector('#current-artist');
      if (titleEl && titleEl.textContent && titleEl.textContent.trim()) {
        track = {
          title: titleEl.textContent.trim(),
          artist: artistEl ? artistEl.textContent.trim() : '',
          id: track?.id || ''
        };
      }
    }

    if (!track || !track.title) {
      showToast(tLyrics('lyrics.trackInfoError'));
      return;
    }

    const host = document.getElementById('lyrics-lines');
    const statusEl = document.getElementById('lyrics-status');
    const emptyBox = document.getElementById('lyrics-empty-ai-box');
    const fetchBtns = document.querySelectorAll('#lyrics-fetch-online-btn, #lyrics-tools-fetch-online-btn, #lyrics-empty-online-btn, .lyrics-fetch-online-action');

    fetchBtns.forEach((b) => { if (b) b.disabled = true; });
    showToast(tLyrics('lyrics.searchingOnline'));

    try {
      if (typeof window.neptune?.forceFetchLyrics === 'function') {
        const lines = await window.neptune.forceFetchLyrics({
          title: track.title,
          artist: track.artist || '',
          trackId: track.id
        });

        if (Array.isArray(lines) && lines.length > 0) {
          if (emptyBox) emptyBox.hidden = true;
          if (statusEl) statusEl.hidden = true;
          if (typeof window.__neptuneSetLyrics === 'function') {
            window.__neptuneSetLyrics(lines, { autoGenerated: false });
          } else if (host) {
            host.innerHTML = lines.map((l, index) => {
              const text = String(l.text || '').replace(/[&<>"']/g, (m) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[m]));
              return `
                <div class="lyrics-line" data-idx="${index}">
                  <div class="lyrics-line-text">${text}</div>
                  <div class="lyrics-line-translation" data-idx="${index}" hidden></div>
                </div>
              `;
            }).join('');
          }
          showToast(tLyrics('lyrics.onlineFound'));
          if (typeof window.__neptuneTranslateCurrentLyrics === 'function') {
            window.__neptuneTranslateCurrentLyrics(false);
          }
        } else {
          showToast(tLyrics('lyrics.onlineNotFound'));
          if (emptyBox) emptyBox.hidden = false;
        }
      }
    } catch (err) {
      console.warn('[streaming-lyrics] online söz alma hatası:', err);
      showToast(tLyrics('lyrics.onlineError'));
    } finally {
      fetchBtns.forEach((b) => { if (b) b.disabled = false; });
    }
  }

  async function handleDeleteLyrics() {
    let track = window.__neptuneGetCurrentTrack?.();
    if (!track || !track.id) {
      const titleEl = document.getElementById('lyrics-side-title') || document.getElementById('lyrics-track-title') || document.getElementById('player-title') || document.querySelector('.now-playing-title') || document.querySelector('#current-title');
      if (titleEl && titleEl.textContent && titleEl.textContent.trim()) {
        track = {
          title: titleEl.textContent.trim(),
          artist: '',
          id: track?.id || ''
        };
      }
    }

    if (!track) {
      showToast(tLyrics('lyrics.trackInfoError'));
      return;
    }

    const host = document.getElementById('lyrics-lines');
    const statusEl = document.getElementById('lyrics-status');
    const emptyBox = document.getElementById('lyrics-empty-ai-box');
    const deleteBtns = document.querySelectorAll('#lyrics-delete-btn, #lyrics-tools-delete-btn, .lyrics-delete-action');

    deleteBtns.forEach((b) => { if (b) b.disabled = true; });

    try {
      if (track.id && typeof window.neptune?.deleteLyricsCache === 'function') {
        await window.neptune.deleteLyricsCache(track.id);
      }
      if (typeof window.__neptuneSetLyrics === 'function') {
        window.__neptuneSetLyrics([]);
      } else if (host) {
        host.innerHTML = '';
      }
      if (statusEl) {
        statusEl.hidden = false;
        statusEl.textContent = tLyrics('lyrics.noneYet');
      }
      if (emptyBox) emptyBox.hidden = false;
      showToast(tLyrics('toast.lyricsDeleted'));
    } catch (err) {
      console.warn('[streaming-lyrics] söz silme hatası:', err);
      showToast(tLyrics('lyrics.deleteError'));
    } finally {
      deleteBtns.forEach((b) => { if (b) b.disabled = false; });
    }
  }

  window.__neptuneDeleteCurrentLyrics = handleDeleteLyrics;
  window.__neptuneRefetchOnlineLyrics = handleFetchOnlineLyrics;

  function bindOnlineLyricsButtons() {
    const fetchSelectors = ['#lyrics-fetch-online-btn', '#lyrics-tools-fetch-online-btn', '#lyrics-empty-online-btn', '.lyrics-fetch-online-action'];
    fetchSelectors.forEach((sel) => {
      document.querySelectorAll(sel).forEach((btn) => {
        if (btn && !btn.__bound) {
          btn.__bound = true;
          btn.addEventListener('click', (e) => {
            e.preventDefault();
            e.stopPropagation();
            handleFetchOnlineLyrics();
          });
        }
      });
    });

    const deleteSelectors = ['#lyrics-delete-btn', '#lyrics-tools-delete-btn', '.lyrics-delete-action'];
    deleteSelectors.forEach((sel) => {
      document.querySelectorAll(sel).forEach((btn) => {
        if (btn && !btn.__bound) {
          btn.__bound = true;
          btn.addEventListener('click', (e) => {
            e.preventDefault();
            e.stopPropagation();
            handleDeleteLyrics();
          });
        }
      });
    });
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', bindOnlineLyricsButtons);
  } else {
    setTimeout(bindOnlineLyricsButtons, 100);
  }
  document.addEventListener('click', () => setTimeout(bindOnlineLyricsButtons, 250));
})();
