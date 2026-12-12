'use strict';

/**
 * Neptune Music - Akilli Arka Plan GPU Tasarrufu Yoneticisi (Background GPU Saver Manager)
 * Ayarlar > Ekstra Ozellikler icerisindeki acma/kapatma dugmesini dogrudan dinler,
 * arka plan video, gorsellestirici ve animasyon katmanlarina aninda yayin (broadcast) yapar.
 */
(function () {
  let isGpuSaverActive = true;

  function updateState(enabled, fromUser = false) {
    isGpuSaverActive = Boolean(enabled);
    window.__neptuneBackgroundGpuSaver = isGpuSaverActive;

    const toggle = document.getElementById('background-gpu-saver-toggle');
    if (toggle && toggle.checked !== isGpuSaverActive) {
      toggle.checked = isGpuSaverActive;
    }

    if (!isGpuSaverActive && window.__neptuneWindowDormant === true) {
      // Simge durumunda veya tepsideyken ayar kapatilsa da uyku surer; pencere acilinca uygulanir.
      window.dispatchEvent(new CustomEvent('neptune:gpu-saver', { detail: { enabled: false } }));
    } else if (!isGpuSaverActive) {
      // Optimizasyon devre disi: Arka plan idle sinifini derhal kaldir
      document.body.classList.remove('app-background-idle');

      const bgVideo = document.getElementById('bg-video');
      const trackBgVideo = document.getElementById('track-bg-video');
      const lyricsBgVideo = document.getElementById('lyrics-bg-video');
      const audio = document.getElementById('audio-el');

      if (bgVideo && bgVideo.paused) {
        bgVideo.play().catch(() => {});
      }
      if (trackBgVideo && trackBgVideo.paused && audio && !audio.paused) {
        trackBgVideo.play().catch(() => {});
      }
      if (lyricsBgVideo && lyricsBgVideo.paused && audio && !audio.paused) {
        lyricsBgVideo.play().catch(() => {});
      }

      if (typeof window?.dispatchEvent === 'function' && typeof CustomEvent === 'function') {
        window.dispatchEvent(new CustomEvent('neptune:gpu-saver', { detail: { enabled: false } }));
      }
    } else {
      if (typeof window?.dispatchEvent === 'function' && typeof CustomEvent === 'function') {
        window.dispatchEvent(new CustomEvent('neptune:gpu-saver', { detail: { enabled: true } }));
      }

      if (window.neptune?.getOcclusionState) {
        window.neptune.getOcclusionState().then((state) => {
          if (state && state.occluded) {
            document.body.classList.add('app-background-idle');
          }
        }).catch(() => {});
      }
    }

    if (fromUser && window.neptune?.setSettings) {
      window.neptune.setSettings({ backgroundGpuSaver: isGpuSaverActive });
    }
  }

  function initGpuSaver() {
    const toggle = document.getElementById('background-gpu-saver-toggle');

    if (window.neptune?.getSettings) {
      window.neptune.getSettings().then((s) => {
        const val = s?.backgroundGpuSaver !== false;
        updateState(val, false);
      }).catch(() => {});
    }

    if (toggle) {
      toggle.addEventListener('change', () => {
        updateState(toggle.checked, true);
      });
    }

    if (window.neptune?.onGpuSaverChanged) {
      window.neptune.onGpuSaverChanged((data) => {
        if (data && typeof data.enabled === 'boolean') {
          updateState(data.enabled, false);
        }
      });
    }
  }

  // Simge durumu ve tepsi uykusu: sessiz (dekor) videolar durdurulur, uyurken baslatilmak istenirse
  // engellenir ve pencere acilinca kaldigi yerden devam eder. Sesli videolara dokunulmaz.
  const pausedForDormancy = new Set();
  const isDecorVideo = (video) => video instanceof HTMLVideoElement && video.muted;

  function setDormant(dormant) {
    window.__neptuneWindowDormant = dormant;
    if (dormant) {
      document.body.classList.add('app-background-idle');
      document.querySelectorAll('video').forEach((video) => {
        if (isDecorVideo(video) && !video.paused) {
          pausedForDormancy.add(video);
          video.pause();
        }
      });
    } else {
      pausedForDormancy.forEach((video) => {
        if (video.isConnected) video.play().catch(() => {});
      });
      pausedForDormancy.clear();
    }
    window.dispatchEvent(new CustomEvent('neptune:dormant', { detail: { dormant } }));
  }

  document.addEventListener('play', (event) => {
    if (window.__neptuneWindowDormant === true && isDecorVideo(event.target)) {
      pausedForDormancy.add(event.target);
      event.target.pause();
    }
  }, true);

  function onWindowState(data) {
    if (data && typeof data.dormant === 'boolean' && data.dormant !== Boolean(setDormant.last)) {
      setDormant.last = data.dormant;
      setDormant(data.dormant);
    }
  }
  if (window.neptune?.onVisibilityChanged) window.neptune.onVisibilityChanged(onWindowState);
  if (window.neptune?.onOcclusionChanged) window.neptune.onOcclusionChanged(onWindowState);

  window.__neptuneIsGpuSaverEnabled = () => isGpuSaverActive;
  window.__neptuneUpdateGpuSaver = updateState;

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initGpuSaver);
  } else {
    initGpuSaver();
  }
})();
