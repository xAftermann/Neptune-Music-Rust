(() => {
  'use strict';

  let enabled = true;
  let canvas = null;
  let ctx = null;
  let lastCoverSrc = '';

  function init() {
    canvas = document.createElement('canvas');
    canvas.width = 16;
    canvas.height = 16;
    ctx = canvas.getContext('2d', { willReadFrequently: true });

    // Başlangıç ayarını yükle
    const toggleEl = document.getElementById('chameleon-theme-toggle');
    if (window.neptune?.getSettings) {
      window.neptune.getSettings().then((s) => {
        enabled = s.chameleonThemeEnabled !== false;
        if (toggleEl) toggleEl.checked = enabled;
        if (enabled) scanCurrentCover();
      }).catch(() => {});
    }

    if (toggleEl) {
      toggleEl.addEventListener('change', () => {
        enabled = toggleEl.checked;
        if (window.neptune?.setSettings) {
          window.neptune.setSettings({ chameleonThemeEnabled: enabled });
        }
        if (!enabled) resetChameleonColors();
        else scanCurrentCover();
      });
    }

    if (window.neptune?.onSettingsChanged) {
      window.neptune.onSettingsChanged((s) => {
        if (typeof s.chameleonThemeEnabled === 'boolean') {
          enabled = s.chameleonThemeEnabled;
          if (!enabled) {
            resetChameleonColors();
          } else {
            scanCurrentCover();
          }
        }
      });
    }

    // Kapak resmi değişimlerini izle
    const coverObserver = new MutationObserver(() => {
      if (enabled) scanCurrentCover();
    });

    const coverImg = document.getElementById('player-cover') || document.getElementById('cover-img');
    if (coverImg) {
      coverObserver.observe(coverImg, { attributes: true, attributeFilter: ['src'] });
      coverImg.addEventListener('load', () => {
        if (enabled) scanCurrentCover();
      });
    }

    // Periyodik kontrol
    setInterval(() => {
      if (enabled) scanCurrentCover();
    }, 2000);
  }

  function scanCurrentCover() {
    if (!enabled) return;
    const coverImg = document.getElementById('player-cover') || document.getElementById('cover-img');
    if (!coverImg || !coverImg.src || coverImg.src === lastCoverSrc || coverImg.src.startsWith('data:image/svg')) return;

    // Resim tam yüklenmiş olmalı
    if (!coverImg.complete || coverImg.naturalWidth === 0) return;

    lastCoverSrc = coverImg.src;

    try {
      ctx.clearRect(0, 0, 16, 16);
      ctx.drawImage(coverImg, 0, 0, 16, 16);
      const imgData = ctx.getImageData(0, 0, 16, 16).data;

      let rTotal = 0, gTotal = 0, bTotal = 0;
      let count = 0;
      let maxScore = -1;
      let bestR = 66, bestG = 184, bestB = 255;

      for (let i = 0; i < imgData.length; i += 4) {
        const r = imgData[i];
        const g = imgData[i + 1];
        const b = imgData[i + 2];
        const a = imgData[i + 3];

        if (a < 128) continue;

        // Çok siyah veya çok beyaz pikselleri atla
        const brightness = (r * 299 + g * 587 + b * 114) / 1000;
        if (brightness < 35 || brightness > 230) continue;

        // Doygunluk hesapla
        const max = Math.max(r, g, b);
        const min = Math.min(r, g, b);
        const saturation = max === 0 ? 0 : (max - min) / max;

        // Doygun ve orta parlaklıktaki piksellere yüksek puan ver
        const score = saturation * 2 + (brightness / 255);
        if (score > maxScore) {
          maxScore = score;
          bestR = r;
          bestG = g;
          bestB = b;
        }

        rTotal += r;
        gTotal += g;
        bTotal += b;
        count++;
      }

      if (maxScore > 0) {
        applyChameleonColor(bestR, bestG, bestB);
      } else if (count > 0) {
        applyChameleonColor(Math.round(rTotal / count), Math.round(gTotal / count), Math.round(bTotal / count));
      }
    } catch {
      // CORS veya yerel dosya güvenlik kısıtında sessizce geç
    }
  }

  function applyChameleonColor(r, g, b) {
    // Parlaklığı ve okunabilirliği korumak için renk tonunu ayarla
    const primaryHex = `#${((1 << 24) + (r << 16) + (g << 8) + b).toString(16).slice(1)}`;
    const root = document.documentElement;

    root.style.setProperty('--chameleon-accent', primaryHex);
    root.style.setProperty('--chameleon-glow', `rgba(${r}, ${g}, ${b}, 0.38)`);
    root.style.setProperty('--chameleon-subtle', `rgba(${r}, ${g}, ${b}, 0.12)`);

    const aura = document.getElementById('ambient-aura');
    if (aura) {
      aura.style.background = `radial-gradient(ellipse at 50% 90%, rgba(${r}, ${g}, ${b}, 0.28) 0%, transparent 65%)`;
    }
  }

  function resetChameleonColors() {
    const root = document.documentElement;
    root.style.removeProperty('--chameleon-accent');
    root.style.removeProperty('--chameleon-glow');
    root.style.removeProperty('--chameleon-subtle');

    const aura = document.getElementById('ambient-aura');
    if (aura) {
      aura.style.background = '';
    }
  }

  window.__neptuneSetChameleonEnabled = (val) => {
    enabled = Boolean(val);
    if (!enabled) resetChameleonColors();
    else scanCurrentCover();
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
