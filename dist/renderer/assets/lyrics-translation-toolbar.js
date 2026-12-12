(() => {
  'use strict';
  const tL = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);

  function initLyricsTranslationToolbar() {
    const quickSelect = document.getElementById('lyrics-quick-target-lang');
    const quickBtn = document.getElementById('lyrics-retranslate-btn');
    const toolsSelect = document.getElementById('lyrics-tools-target-lang-select');
    const toolsBtn = document.getElementById('lyrics-tools-retranslate-btn');

    if (!quickSelect && !toolsSelect) return;

    let isTranslating = false;

    // Ayarlardan mevcut hedef dili alıp seçim kutularını senkronize et
    async function syncTargetLangWithSettings() {
      try {
        const s = await window.neptune?.getSettings();
        if (!s) return;
        const currentTarget = s.bilingualTargetLang || 'auto';
        if (quickSelect) quickSelect.value = currentTarget;
        if (toolsSelect) toolsSelect.value = currentTarget;
      } catch {}
    }

    function setSpinning(spinning) {
      if (quickBtn) quickBtn.classList.toggle('spinning', spinning);
      if (toolsBtn) toolsBtn.classList.toggle('spinning', spinning);
    }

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

    async function handleTargetLangChange(newLang) {
      if (quickSelect) quickSelect.value = newLang;
      if (toolsSelect) toolsSelect.value = newLang;

      try {
        await window.neptune?.setSettings({
          bilingualLyrics: true,
          bilingualTargetLang: newLang
        });
      } catch (err) {
        console.warn('[lyrics-trans-toolbar] ayar kaydedilemedi:', err);
      }

      const lines = window.__neptuneGetCurrentLyrics?.();
      if (lines && lines.length) {
        triggerRetranslate(newLang);
      }
    }

    async function triggerRetranslate(targetLangOverride = null) {
      if (isTranslating) return;
      const lines = window.__neptuneGetCurrentLyrics?.();
      const track = window.__neptuneGetCurrentTrack?.();

      if (!lines || !lines.length || !track) {
        showToast(tL('lyrics.nothingToTranslate'));
        return;
      }

      const lang = targetLangOverride || quickSelect?.value || toolsSelect?.value || 'auto';
      isTranslating = true;
      setSpinning(true);
      showToast(tL('lyrics.translatingToast'));

      try {
        if (typeof window.__neptuneTranslateCurrentLyrics === 'function') {
          await window.__neptuneTranslateCurrentLyrics(true, lang);
        } else {
          const res = await window.neptune.getOrTranslateLyrics({
            trackId: track.id,
            title: track.title,
            artist: track.artist,
            lines,
            targetLang: lang,
            forceRetranslate: true
          });
          if (res && Array.isArray(res.lines)) {
            const container = document.getElementById('lyrics-lines');
            if (container) {
              res.lines.forEach((translatedText, idx) => {
                const el = container.querySelector(`.lyrics-line-translation[data-idx="${idx}"]`);
                if (el && translatedText) {
                  el.textContent = translatedText;
                  el.hidden = false;
                }
              });
            }
          }
        }
        showToast(tL('lyrics.translateOk'));
      } catch (err) {
        console.warn('[lyrics-trans-toolbar] çeviri hatası:', err);
        showToast(tL('lyrics.translateError'));
      } finally {
        isTranslating = false;
        setSpinning(false);
      }
    }

    if (quickSelect) {
      quickSelect.addEventListener('change', (e) => handleTargetLangChange(e.target.value));
    }
    if (toolsSelect) {
      toolsSelect.addEventListener('change', (e) => handleTargetLangChange(e.target.value));
    }

    if (quickBtn) {
      quickBtn.addEventListener('click', () => triggerRetranslate());
    }
    if (toolsBtn) {
      toolsBtn.addEventListener('click', () => triggerRetranslate());
    }

    let isTranscribingAi = false;
    async function triggerAiTranscription() {
      if (isTranscribingAi) return;
      const track = window.__neptuneGetCurrentTrack?.();
      if (!track || !track.id) {
        showToast(tL('lyrics.noTrack'));
        return;
      }

      const statusEl = document.getElementById('lyrics-status');
      const emptyAiBox = document.getElementById('lyrics-empty-ai-box');
      const linesEl = document.getElementById('lyrics-lines');
      const quickAiBtn = document.getElementById('lyrics-quick-ai-btn');
      const emptyAiBtn = document.getElementById('lyrics-empty-ai-btn');
      const toolsAiBtn = document.getElementById('lyrics-ai-retranscribe-btn');
      const modelSelect = document.getElementById('lyrics-ai-model-select');

      isTranscribingAi = true;
      if (emptyAiBox) emptyAiBox.hidden = true;
      if (statusEl) {
        statusEl.hidden = false;
        statusEl.textContent = tL('lyrics.transcribing');
      }
      [quickAiBtn, emptyAiBtn, toolsAiBtn].forEach((b) => {
        if (b) {
          b.classList.add('spinning');
          b.disabled = true;
        }
      });
      showToast(tL('lyrics.quickAiStarted'));

      try {
        const s = await window.neptune?.getSettings?.();
        const modelName = modelSelect?.value || s?.aiModel || 'base';
        const lines = await window.neptune?.retranscribeLyrics?.({
          trackId: track.id,
          modelName
        });

        if (lines && lines.length) {
          if (statusEl) statusEl.hidden = true;
          if (emptyAiBox) emptyAiBox.hidden = true;

          if (typeof window.__neptuneSetCurrentLyrics === 'function') {
            window.__neptuneSetCurrentLyrics(lines, { autoGenerated: true });
          } else if (linesEl) {
            linesEl.innerHTML = lines.map((l, index) => {
              const text = String(l.text || '').replace(/[&<>"']/g, (m) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[m]));
              return `
                <div class="lyrics-line" data-idx="${index}">
                  <div class="lyrics-line-text">${text}</div>
                  <div class="lyrics-line-translation" data-idx="${index}" hidden></div>
                </div>
              `;
            }).join('');
          }

          if (typeof window.__neptuneTranslateCurrentLyrics === 'function') {
            window.__neptuneTranslateCurrentLyrics(false);
          }

          showToast(tL('lyrics.quickAiSuccess'));
        } else {
          if (statusEl) {
            statusEl.hidden = false;
            statusEl.textContent = tL('lyrics.transcribeEmpty');
          }
          if (emptyAiBox) emptyAiBox.hidden = false;
        }
      } catch (err) {
        console.warn('[lyrics-ai] transkripsiyon hatası:', err);
        if (statusEl) {
          statusEl.hidden = false;
          statusEl.textContent = tL('identify.error', { message: err?.message || '' });
        }
        if (emptyAiBox) emptyAiBox.hidden = false;
        showToast(tL('lyrics.quickAiFailed', { msg: err?.message || '' }));
      } finally {
        isTranscribingAi = false;
        [quickAiBtn, emptyAiBtn, toolsAiBtn].forEach((b) => {
          if (b) {
            b.classList.remove('spinning');
            b.disabled = false;
          }
        });
      }
    }

    const quickAiBtn = document.getElementById('lyrics-quick-ai-btn');
    const emptyAiBtn = document.getElementById('lyrics-empty-ai-btn');
    const toolsAiBtn = document.getElementById('lyrics-ai-retranscribe-btn');

    if (quickAiBtn) {
      quickAiBtn.addEventListener('click', triggerAiTranscription);
    }
    if (emptyAiBtn) {
      emptyAiBtn.addEventListener('click', triggerAiTranscription);
    }
    if (toolsAiBtn) {
      toolsAiBtn.addEventListener('click', triggerAiTranscription);
    }

    // İlk açılışta senkronizasyon
    syncTargetLangWithSettings();

    // Dışarıya yardımcı köprü
    window.__neptuneRetranslateLyricsManual = triggerRetranslate;
    window.__neptuneTriggerAiTranscription = triggerAiTranscription;
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initLyricsTranslationToolbar);
  } else {
    initLyricsTranslationToolbar();
  }
})();
