/**
 * Neptune Music - Canlı Ses Reaktif Spektrum Görselleştirici (Audio Visualizer)
 * Web Audio AnalyserNode üzerinden anlık frekans ve zaman verilerini okuyarak
 * alt oynatıcı çubuğunda (player-bar) neon spektrum, akışkan dalga veya dairesel görselleştirme çizer.
 * Stiller: 'bars' (çubuklar), 'wave' (akışkan dalga), 'circular' (dairesel radyal)
 * Performans: Duraklatıldığında, kapatıldığında, arka plandayken veya Oyun Modu açıkken döngü tamamen durur.
 */

(function () {
  let canvas = null;
  let ctx = null;
  let animationFrameId = null;
  let isRunning = false;

  let visualizerEnabled = true;
  let visualizerStyle = 'bars'; // 'bars' | 'circular' | 'wave'

  const BAR_COUNT = 36;
  const currentHeights = new Float32Array(BAR_COUNT);
  let freqData = new Uint8Array(128);
  let timeData = new Uint8Array(128);
  let isDecaying = false;
  let decayFactor = 1.0;

  async function loadInitialSettings() {
    const toggleEl = document.getElementById('visualizer-toggle');
    const selectEl = document.getElementById('visualizer-style-select');

    try {
      if (window.neptune?.getSettings) {
        const s = await window.neptune.getSettings();
        if (typeof s?.visualizerEnabled === 'boolean') visualizerEnabled = s.visualizerEnabled;
        if (['bars', 'circular', 'wave'].includes(s?.visualizerStyle)) visualizerStyle = s.visualizerStyle;
      }
    } catch (e) {
      // Varsayılan ayarlarla devam edilir
    }

    if (toggleEl) {
      toggleEl.checked = visualizerEnabled;
      toggleEl.addEventListener('change', () => {
        visualizerEnabled = toggleEl.checked;
        if (window.neptune?.setSettings) {
          window.neptune.setSettings({ visualizerEnabled });
        }
        updateVisualizerState();
      });
    }

    if (selectEl) {
      selectEl.value = visualizerStyle;
      selectEl.addEventListener('change', () => {
        const style = selectEl.value;
        if (['bars', 'circular', 'wave'].includes(style)) {
          visualizerStyle = style;
          if (window.neptune?.setSettings) {
            window.neptune.setSettings({ visualizerStyle: style });
          }
        }
      });
    }

    updateVisualizerState();
  }

  function updateVisualizerState() {
    if (!canvas) return;
    if (!visualizerEnabled) {
      canvas.style.display = 'none';
      stopLoop();
      clearCanvas();
    } else {
      canvas.style.display = '';
      const audioEl = document.getElementById('audio-el') || document.querySelector('audio');
      if (audioEl && !audioEl.paused && !document.body.classList.contains('game-mode-active')) {
        startLoop();
      }
    }
  }

  function initVisualizer() {
    canvas = document.getElementById('audio-visualizer-canvas');
    if (!canvas) return;

    ctx = canvas.getContext('2d');
    resizeCanvas();
    window.addEventListener('resize', resizeCanvas);

    const audioEl = document.getElementById('audio-el') || document.querySelector('audio');
    if (audioEl) {
      audioEl.addEventListener('play', () => {
        if (visualizerEnabled) startLoop();
      });
      audioEl.addEventListener('pause', handleAudioPause);
      audioEl.addEventListener('ended', handleAudioPause);
    }

    // Oyun modu olayını dinle
    window.addEventListener('neptune:gamemode', (e) => {
      if (e.detail?.enabled) {
        stopLoop(true);
      } else {
        if (audioEl && !audioEl.paused && visualizerEnabled) {
          startLoop();
        }
      }
    });

    const handleVisualizerVisibility = (isHidden) => {
      if (window.__neptuneWindowDormant === true) {
        stopLoop(true);
        return;
      }
      if (window.__neptuneBackgroundGpuSaver === false) {
        if (audioEl && !audioEl.paused && visualizerEnabled && !document.body.classList.contains('game-mode-active')) {
          startLoop();
        }
        return;
      }
      if (isHidden) {
        stopLoop(true);
      } else if (audioEl && !audioEl.paused && visualizerEnabled && !document.body.classList.contains('game-mode-active')) {
        startLoop();
      }
    };

    if (typeof window?.addEventListener === 'function') {
      window.addEventListener('neptune:gpu-saver', (ev) => {
        if (ev.detail && ev.detail.enabled === false) {
          handleVisualizerVisibility(false);
        }
      });
    }

    document.addEventListener('visibilitychange', () => {
      handleVisualizerVisibility(document.hidden);
    });

    if (window.neptune?.onVisibilityChanged) {
      window.neptune.onVisibilityChanged((data) => {
        handleVisualizerVisibility(Boolean(data?.hidden || data?.occluded));
      });
    }
    if (window.neptune?.onOcclusionChanged) {
      window.neptune.onOcclusionChanged((data) => {
        handleVisualizerVisibility(Boolean(data?.occluded));
      });
    }

    loadInitialSettings();
  }

  function resizeCanvas() {
    if (!canvas) return;
    const rect = canvas.getBoundingClientRect();
    const dpr = window.devicePixelRatio || 1;
    canvas.width = (rect.width || 800) * dpr;
    canvas.height = (rect.height || 48) * dpr;
  }

  function startLoop() {
    if (!visualizerEnabled) return;
    if (window.__neptuneWindowDormant === true) return;
    if (document.body.classList.contains('game-mode-active')) return;
    isDecaying = false;
    decayFactor = 1.0;
    if (isRunning) return;
    isRunning = true;
    renderFrame();
  }

  function handleAudioPause() {
    if (!isRunning || !visualizerEnabled) return;
    isDecaying = true;
    decayFactor = 1.0;
  }

  function stopLoop(immediate = false) {
    if (immediate) {
      isDecaying = false;
      isRunning = false;
      if (animationFrameId) {
        cancelAnimationFrame(animationFrameId);
        animationFrameId = null;
      }
      clearCanvas();
    } else {
      handleAudioPause();
    }
  }

  function clearCanvas() {
    if (!ctx || !canvas) return;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
  }

  // 1. Çubuk Spektrum Stili (Bars)
  function drawBars(width, height, alphaScale = 1.0) {
    const barWidth = width / BAR_COUNT;
    const barSpacing = Math.max(2, barWidth * 0.28);
    const actualBarWidth = barWidth - barSpacing;

    for (let i = 0; i < BAR_COUNT; i++) {
      if (!isDecaying) {
        const norm = i / (BAR_COUNT - 1);
        const freqIndex = Math.min(
          Math.floor(Math.pow(norm, 1.45) * (freqData.length - 1)),
          freqData.length - 1
        );
        const rawValue = freqData[freqIndex] || 0;
        const targetHeight = (rawValue / 255) * (height * 0.88);

        if (targetHeight > currentHeights[i]) {
          currentHeights[i] = targetHeight;
        } else {
          currentHeights[i] = Math.max(0, currentHeights[i] * 0.86 - 0.5);
        }
      }

      const h = currentHeights[i];
      if (h <= 0.5) continue;

      const x = i * barWidth + barSpacing / 2;
      const y = height - h;

      const grad = ctx.createLinearGradient(0, height, 0, y);
      grad.addColorStop(0, `rgba(66, 184, 255, ${0.15 * alphaScale})`);
      grad.addColorStop(0.6, `rgba(66, 184, 255, ${0.45 * alphaScale})`);
      grad.addColorStop(1, `rgba(168, 85, 247, ${0.85 * alphaScale})`);

      ctx.fillStyle = grad;

      const radius = Math.min(actualBarWidth / 2, 3);
      ctx.beginPath();
      ctx.moveTo(x, height);
      ctx.lineTo(x, y + radius);
      ctx.quadraticCurveTo(x, y, x + radius, y);
      ctx.lineTo(x + actualBarWidth - radius, y);
      ctx.quadraticCurveTo(x + actualBarWidth, y, x + actualBarWidth, y + radius);
      ctx.lineTo(x + actualBarWidth, height);
      ctx.closePath();
      ctx.fill();
    }
  }

  // 2. Akışkan Sinüs / Dalga Formu Stili (Wave)
  function drawWave(width, height, analyser) {
    if (!timeData || timeData.length !== analyser.fftSize) {
      timeData = new Uint8Array(analyser.fftSize);
    }
    analyser.getByteTimeDomainData(timeData);

    const sliceWidth = width / (timeData.length - 1);
    ctx.lineWidth = 2.5;

    // Arka plan yumuşak dolgusu
    const fillGrad = ctx.createLinearGradient(0, 0, 0, height);
    fillGrad.addColorStop(0, 'rgba(168, 85, 247, 0.25)');
    fillGrad.addColorStop(0.5, 'rgba(66, 184, 255, 0.12)');
    fillGrad.addColorStop(1, 'rgba(66, 184, 255, 0.0)');

    ctx.beginPath();
    ctx.moveTo(0, height);

    for (let i = 0; i < timeData.length; i++) {
      const v = timeData[i] / 128.0;
      const y = (v * height) / 2;
      const x = i * sliceWidth;

      if (i === 0) {
        ctx.lineTo(x, y);
      } else {
        ctx.lineTo(x, y);
      }
    }
    ctx.lineTo(width, height);
    ctx.closePath();
    ctx.fillStyle = fillGrad;
    ctx.fill();

    // Üst parlayan neon çizgi
    const strokeGrad = ctx.createLinearGradient(0, 0, width, 0);
    strokeGrad.addColorStop(0, '#42b8ff');
    strokeGrad.addColorStop(0.5, '#a855f7');
    strokeGrad.addColorStop(1, '#38bdf8');

    ctx.beginPath();
    for (let i = 0; i < timeData.length; i++) {
      const v = timeData[i] / 128.0;
      const y = (v * height) / 2;
      const x = i * sliceWidth;

      if (i === 0) {
        ctx.moveTo(x, y);
      } else {
        ctx.lineTo(x, y);
      }
    }
    ctx.strokeStyle = strokeGrad;
    ctx.shadowColor = 'rgba(66, 184, 255, 0.6)';
    ctx.shadowBlur = 6;
    ctx.stroke();
    ctx.shadowBlur = 0;
  }

  // 3. Dairesel Radyal Titreşim Stili (Circular)
  function drawCircular(width, height) {
    const centerX = width / 2;
    const centerY = height / 2;
    const baseRadius = Math.min(width, height) * 0.22;
    const totalRays = 48;
    const step = (Math.PI * 2) / totalRays;

    const ringGrad = ctx.createLinearGradient(centerX - baseRadius, 0, centerX + baseRadius, 0);
    ringGrad.addColorStop(0, '#42b8ff');
    ringGrad.addColorStop(1, '#a855f7');

    // Merkez halka
    ctx.beginPath();
    ctx.arc(centerX, centerY, baseRadius, 0, Math.PI * 2);
    ctx.strokeStyle = 'rgba(66, 184, 255, 0.4)';
    ctx.lineWidth = 1.5;
    ctx.stroke();

    // Radyal frekans ışınları
    for (let i = 0; i < totalRays; i++) {
      const angle = i * step;
      const norm = i < totalRays / 2 ? i / (totalRays / 2) : (totalRays - i) / (totalRays / 2);
      const freqIndex = Math.min(
        Math.floor(Math.pow(norm, 1.3) * (freqData.length - 1)),
        freqData.length - 1
      );
      const rawValue = freqData[freqIndex] || 0;
      const rayLen = (rawValue / 255) * (height * 0.45);

      const x1 = centerX + Math.cos(angle) * baseRadius;
      const y1 = centerY + Math.sin(angle) * baseRadius;
      const x2 = centerX + Math.cos(angle) * (baseRadius + rayLen);
      const y2 = centerY + Math.sin(angle) * (baseRadius + rayLen);

      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(x2, y2);
      ctx.strokeStyle = ringGrad;
      ctx.lineWidth = 2;
      ctx.lineCap = 'round';
      ctx.stroke();
    }
  }

  function renderFrame() {
    if (!isRunning || !visualizerEnabled) return;

    const analyser = window.__neptuneAudioNodes?.analyser;
    if (!ctx || !canvas) {
      animationFrameId = requestAnimationFrame(renderFrame);
      return;
    }

    if (isDecaying) {
      decayFactor *= 0.88;
      for (let i = 0; i < BAR_COUNT; i++) {
        currentHeights[i] = Math.max(0, currentHeights[i] * 0.88 - 0.4);
      }

      const isStillVisible = currentHeights.some((h) => h > 0.6);
      if (!isStillVisible || decayFactor < 0.04) {
        isDecaying = false;
        isRunning = false;
        clearCanvas();
        if (animationFrameId) {
          cancelAnimationFrame(animationFrameId);
          animationFrameId = null;
        }
        return;
      }
    } else {
      if (!analyser) {
        animationFrameId = requestAnimationFrame(renderFrame);
        return;
      }
      const binCount = analyser.frequencyBinCount || 128;
      if (!freqData || freqData.length !== binCount) {
        freqData = new Uint8Array(binCount);
      }
      analyser.getByteFrequencyData(freqData);
    }

    const width = canvas.width;
    const height = canvas.height;
    ctx.clearRect(0, 0, width, height);

    if (visualizerStyle === 'wave') {
      drawWave(width, height, analyser);
    } else if (visualizerStyle === 'circular') {
      drawCircular(width, height);
    } else {
      drawBars(width, height, isDecaying ? decayFactor : 1.0);
    }

    animationFrameId = requestAnimationFrame(renderFrame);
  }

  // Dışa açılan global fonksiyonlar
  window.__neptuneVisualizer = {
    setEnabled: (enabled) => {
      visualizerEnabled = Boolean(enabled);
      updateVisualizerState();
    },
    setStyle: (style) => {
      if (['bars', 'circular', 'wave'].includes(style)) {
        visualizerStyle = style;
      }
    },
    isEnabled: () => visualizerEnabled,
    getStyle: () => visualizerStyle
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initVisualizer);
  } else {
    initVisualizer();
  }
})();
