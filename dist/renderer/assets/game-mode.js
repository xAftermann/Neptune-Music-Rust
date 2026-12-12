/**
 * Neptune Music - Ultra Düşük Kaynaklı Oyun Modu (Game Mode)
 * Ağır render döngülerini, arka plan video oynatımını ve efektleri dondurarak
 * oyun sırasında CPU ve GPU tüketimini sıfıra yakın seviyeye çeker.
 *
 * Ayar açıksa mod sürekli devrededir. Ayar kapalıyken de öndeki pencere tam ekransa ya da
 * Windows'un oyun olarak tanıdığı bir uygulamaysa (app:game-detected) kendiliğinden devreye girer,
 * Neptune'a dönülünce kalkar. Kendiliğinden geçişler ayarı değiştirmez ve bildirim göstermez.
 */

(function () {
  const tG = (key, vars) => (typeof window !== 'undefined' && typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  let isGameModeActive = false;
  let manualEnabled = false;
  let autoDetected = false;

  function initGameMode() {
    const gameToggle = document.getElementById('game-mode-toggle');
    const titleToggle = document.getElementById('smart-title-clean-toggle');

    // Ayarları yükle ve arayüzü eşitle
    if (window.neptune?.getSettings) {
      window.neptune.getSettings().then((settings) => {
        if (!settings) return;

        if (gameToggle) {
          gameToggle.checked = Boolean(settings.gameModeEnabled);
          setManual(Boolean(settings.gameModeEnabled), false);
        }

        if (titleToggle) {
          titleToggle.checked = Boolean(settings.smartTitleClean ?? true);
        }
      }).catch((err) => {
        console.warn('[game-mode] Ayarlar yüklenirken hata:', err);
      });
    }

    if (gameToggle) {
      gameToggle.addEventListener('change', () => {
        const enabled = gameToggle.checked;
        setManual(enabled, true);
        window.neptune?.setSettings?.({ gameModeEnabled: enabled });
      });
    }

    if (window.neptune?.onGameDetected) {
      window.neptune.onGameDetected((data) => {
        autoDetected = Boolean(data?.active);
        sync(false);
      });
    }

    if (titleToggle) {
      titleToggle.addEventListener('change', () => {
        const enabled = titleToggle.checked;
        window.neptune?.setSettings?.({ smartTitleClean: enabled });
      });
    }
  }

  function setManual(enabled, notify) {
    manualEnabled = enabled;
    sync(notify);
  }

  /** Elle açma ya da algılanan oyun modu devreye sokar; durum değişmediyse bir şey yapılmaz. */
  function sync(notify) {
    const next = manualEnabled || autoDetected;
    if (next !== isGameModeActive) applyGameMode(next, notify);
  }

  function applyGameMode(enabled, notify = true) {
    isGameModeActive = enabled;

    const bgVideo = document.getElementById('bg-video');
    const trackBgVideo = document.getElementById('track-bg-video');
    const lyricsBgVideo = document.getElementById('lyrics-bg-video');

    if (enabled) {
      document.body.classList.add('game-mode-active');

      if (bgVideo && !bgVideo.paused) {
        bgVideo.pause();
      }
      if (trackBgVideo && !trackBgVideo.paused) {
        trackBgVideo.pause();
      }
      if (lyricsBgVideo && !lyricsBgVideo.paused) {
        lyricsBgVideo.pause();
      }

      window.dispatchEvent(new CustomEvent('neptune:gamemode', { detail: { enabled: true } }));

      if (notify) {
        showNotification(tG('gameMode.onToast'));
      }
    } else {
      document.body.classList.remove('game-mode-active');

      if (bgVideo && bgVideo.paused) {
        bgVideo.play().catch(() => {});
      }

      window.dispatchEvent(new CustomEvent('neptune:gamemode', { detail: { enabled: false } }));

      if (notify) {
        showNotification(tG('gameMode.offToast'));
      }
    }
  }

  function showNotification(text) {
    if (typeof window.showToast === 'function') {
      window.showToast(text);
      return;
    }
    const toast = document.createElement('div');
    toast.className = 'toast toast-info';
    toast.textContent = text;
    const container = document.getElementById('toast-container') || document.body;
    container.appendChild(toast);
    setTimeout(() => {
      toast.classList.add('toast-exit');
      setTimeout(() => toast.remove(), 300);
    }, 2500);
  }

  window.__neptuneToggleGameMode = function () {
    const gameToggle = document.getElementById('game-mode-toggle');
    const nextState = !manualEnabled;
    if (gameToggle) gameToggle.checked = nextState;
    setManual(nextState, true);
    window.neptune?.setSettings?.({ gameModeEnabled: nextState });
  };

  window.__neptuneIsGameMode = function () {
    return isGameModeActive;
  };

  window.__neptuneGameModeState = function () {
    return { active: isGameModeActive, manual: manualEnabled, auto: autoDetected };
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initGameMode);
  } else {
    initGameMode();
  }
})();
