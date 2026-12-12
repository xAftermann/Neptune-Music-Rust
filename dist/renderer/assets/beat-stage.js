/**
 * Ritim Sahnesi (Beat Stage) — Arayuz Denetleyicisi, Ayar Senkronizasyonu ve Yasam Dongusu:
 * Sol alt kompakt sahne yuvasi (#beat-stage-slot), genisletilmis konser sahnesi paneli
 * (#beat-stage-popover), arka plan beatmap on-isitma (pre-warm), Ayarlar baglantilari,
 * GPU Tasarrufu (__neptuneBackgroundGpuSaver / onOcclusionChanged) ve Oyun Modu entegrasyonu.
 */
(function () {
  'use strict';

  const EngineClass = window.__NeptuneBeatStageEngine;
  const RendererClass = window.__NeptuneBeatStageRenderer;
  if (!EngineClass || !RendererClass) return;

  const engine = new EngineClass();
  const stageRenderer = new RendererClass();

  const slot = document.getElementById('beat-stage-slot');
  const compactCanvas = document.getElementById('beat-stage-compact-canvas');
  const bpmBadge = document.getElementById('beat-stage-bpm-badge');

  const popover = document.getElementById('beat-stage-popover');
  const expandedCanvas = document.getElementById('beat-stage-expanded-canvas');
  const closeBtn = document.getElementById('beat-stage-close-btn');
  const sectionPill = document.getElementById('beat-stage-section-pill');
  const genrePill = document.getElementById('beat-stage-genre-pill');
  const panelBpm = document.getElementById('beat-stage-panel-bpm');
  const syncIndicator = document.getElementById('beat-stage-sync-indicator');
  const chipsContainer = document.getElementById('beat-stage-instrument-chips');
  const quickStyleSelect = document.getElementById('beat-stage-quick-style');

  // Ayarlar paneli elemanlari
  const settingEnabled = document.getElementById('beat-stage-enabled-toggle');
  const settingStyle = document.getElementById('beat-stage-style-select');
  const settingAi = document.getElementById('beat-stage-ai-toggle');
  const settingSensitivity = document.getElementById('beat-stage-sensitivity-slider');
  const settingSensitivityVal = document.getElementById('beat-stage-sensitivity-value');
  const settingShowBpm = document.getElementById('beat-stage-show-bpm-toggle');
  const preloadAiBtn = document.getElementById('beat-stage-preload-ai-btn');
  const clearCacheBtn = document.getElementById('beat-stage-clear-cache-btn');
  const aiStatusText = document.getElementById('beat-stage-ai-status');

  const audioEl = document.getElementById('audio-el') || document.querySelector('audio');

  let cfg = {
    beatStageEnabled: true,
    beatStageStyle: 'auto',
    beatStageAi: false,
    beatStageSensitivity: 1.0,
    beatStageShowBpm: true
  };

  let isExpanded = false;
  let isOccluded = false;
  let rafId = null;
  let lastFrameMs = 0;
  let lastRenderMs = 0;
  let pausedAtMs = 0;
  let activeTrackId = null;
  let prewarmedTrackId = null;
  let lastUiSyncSignature = '';
  let lastBpmText = '';

  function t(key, fallback) {
    if (typeof window.__neptuneT === 'function') {
      const val = window.__neptuneT(key);
      if (val && val !== key) return val;
    }
    return fallback || key;
  }

  function setupHiDpiCanvas(canvas, cssW, cssH) {
    if (!canvas) return null;
    const dpr = Math.min(2, Math.max(1, window.devicePixelRatio || 1));
    const targetW = Math.round(cssW * dpr);
    const targetH = Math.round(cssH * dpr);
    if (canvas.width !== targetW || canvas.height !== targetH) {
      canvas.width = targetW;
      canvas.height = targetH;
    }
    const ctx = canvas.getContext('2d');
    if (ctx) {
      ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    }
    return ctx;
  }

  function checkReducedMotion() {
    try {
      stageRenderer.reducedMotion = Boolean(window.matchMedia?.('(prefers-reduced-motion: reduce)')?.matches);
    } catch {
      stageRenderer.reducedMotion = false;
    }
  }

  function shouldSuspendLoop() {
    if (!cfg.beatStageEnabled) return true;
    if (document.body?.classList.contains('game-mode-active')) return true;
    // Simge durumu ve tepside her zaman durur; GPU tasarrufu ayarı yalnızca örtüşmeyi etkiler.
    if (window.__neptuneWindowDormant === true) return true;
    // Kullanici Arka Plan GPU Tasarrufunu kapattiysa (__neptuneBackgroundGpuSaver === false) arka planda durdurma
    if (window.__neptuneBackgroundGpuSaver === false) {
      return false;
    }
    if (isOccluded || document.hidden || document.body?.classList.contains('app-background-idle')) {
      return true;
    }
    return false;
  }

  function stopLoop() {
    if (rafId !== null) {
      cancelAnimationFrame(rafId);
      rafId = null;
    }
  }

  function ensureLoop() {
    if (shouldSuspendLoop()) {
      stopLoop();
      return;
    }
    if (rafId === null) {
      lastFrameMs = performance.now();
      rafId = requestAnimationFrame(tick);
    }
  }

  function formatSectionLabel(sec) {
    const map = {
      idle: t('beatStage.section.idle', 'HAZIR'),
      intro: t('beatStage.section.intro', 'GİRİŞ'),
      verse: t('beatStage.section.verse', 'KITA'),
      chorus: t('beatStage.section.chorus', 'NAKARAT'),
      drop: t('beatStage.section.drop', 'DROP'),
      solo: t('beatStage.section.solo', 'GİTAR SOLO'),
      breakdown: t('beatStage.section.breakdown', 'KÖPRÜ'),
      outro: t('beatStage.section.outro', 'ÇIKIŞ')
    };
    return map[sec] || map.verse;
  }

  function formatGenreLabel(genre) {
    const map = {
      rock: t('beatStage.genre.rock', 'ROCK / METAL'),
      electronic: t('beatStage.genre.electronic', 'ELEKTRONİK'),
      hiphop: t('beatStage.genre.hiphop', 'HIP-HOP'),
      acoustic: t('beatStage.genre.acoustic', 'AKUSTİK')
    };
    return map[genre] || map.rock;
  }

  function formatInstrumentLabel(inst) {
    const map = {
      electric_guitar: t('beatStage.inst.electric_guitar', 'Elektro Gitar'),
      acoustic_guitar: t('beatStage.inst.acoustic_guitar', 'Akustik Gitar'),
      drums: t('beatStage.inst.drums', 'Akustik Davul'),
      cajon: t('beatStage.inst.cajon', 'Cajon & Perküsyon'),
      bass: t('beatStage.inst.bass', 'Bas Gitar'),
      synth: t('beatStage.inst.synth', 'Synthesizer'),
      turntable: t('beatStage.inst.turntable', 'DJ Pikap & Pad')
    };
    return map[inst] || inst;
  }

  function updateHudBadges(st) {
    const bpmRounded = st.playing || st.hasBeatmap ? `${Math.round(st.bpm)} BPM` : '— BPM';
    if (bpmBadge) {
      bpmBadge.hidden = !cfg.beatStageShowBpm;
      if (cfg.beatStageShowBpm && bpmRounded !== lastBpmText) {
        bpmBadge.textContent = bpmRounded;
        lastBpmText = bpmRounded;
      }
    }

    if (!isExpanded) return;

    if (panelBpm && panelBpm.textContent !== bpmRounded) {
      panelBpm.textContent = bpmRounded;
    }

    const activeGenre = stageRenderer.resolveActiveGenre(st);
    const sig = `${st.section}|${activeGenre}|${st.hasBeatmap}|${st.aiClassified}|${(st.instruments || []).join(',')}|${window.__neptuneGetLang?.() || 'tr'}`;
    if (sig === lastUiSyncSignature) return;
    lastUiSyncSignature = sig;

    if (sectionPill) {
      sectionPill.textContent = formatSectionLabel(st.playing ? st.section : 'idle');
      sectionPill.classList.toggle('is-peak', st.playing && (st.section === 'chorus' || st.section === 'drop' || st.section === 'solo'));
    }

    if (genrePill) {
      genrePill.textContent = formatGenreLabel(activeGenre);
    }

    if (syncIndicator) {
      syncIndicator.classList.remove('is-beatmap', 'is-ai');
      if (st.aiClassified) {
        syncIndicator.textContent = t('beatStage.sync.ai', 'AI + HARİTA');
        syncIndicator.classList.add('is-ai');
      } else if (st.hasBeatmap) {
        syncIndicator.textContent = t('beatStage.sync.beatmap', 'TAM SENKRON');
        syncIndicator.classList.add('is-beatmap');
      } else {
        syncIndicator.textContent = t('beatStage.sync.live', 'CANLI DSP');
      }
    }

    if (chipsContainer) {
      let instList = st.instruments || ['electric_guitar', 'drums', 'bass'];
      if (cfg.beatStageStyle !== 'auto') {
        if (cfg.beatStageStyle === 'rock') instList = ['electric_guitar', 'drums', 'bass'];
        else if (cfg.beatStageStyle === 'electronic') instList = ['turntable', 'drums', 'synth', 'bass'];
        else if (cfg.beatStageStyle === 'hiphop') instList = ['turntable', 'drums', 'bass'];
        else if (cfg.beatStageStyle === 'acoustic') instList = ['acoustic_guitar', 'cajon', 'bass'];
      }
      chipsContainer.innerHTML = instList
        .map((id) => `<span class="beat-stage-chip">${formatInstrumentLabel(id)}</span>`)
        .join('');
    }
  }

  function tick(nowMs) {
    if (shouldSuspendLoop()) {
      rafId = null;
      return;
    }

    rafId = requestAnimationFrame(tick);

    const playing = Boolean(audioEl && !audioEl.paused && !audioEl.ended);
    if (!playing) {
      if (pausedAtMs === 0) pausedAtMs = nowMs;
    } else {
      pausedAtMs = 0;
    }

    // Hedef kare araligi: genisletilmis sahnede 60 FPS (15ms), kompakt sahnede 30 FPS (32ms), duraklatildiginda 8 FPS (120ms)
    const sincePaused = pausedAtMs > 0 ? nowMs - pausedAtMs : 0;
    const minIntervalMs = playing
      ? (isExpanded ? 15 : 32)
      : (sincePaused < 850 ? 32 : 120);

    if (nowMs - lastRenderMs < minIntervalMs) return;
    const dtSec = Math.min(0.1, Math.max(0.005, (nowMs - lastFrameMs) / 1000));
    lastFrameMs = nowMs;
    lastRenderMs = nowMs;

    const st = engine.step(audioEl, nowMs, dtSec);
    updateHudBadges(st);

    if (compactCanvas && slot && !slot.hidden) {
      const cw = compactCanvas.clientWidth || 152;
      const ch = compactCanvas.clientHeight || 52;
      const cCtx = setupHiDpiCanvas(compactCanvas, cw, ch);
      stageRenderer.render(cCtx, cw, ch, st, dtSec, false);
    }

    if (isExpanded && expandedCanvas && popover && !popover.hidden) {
      const ew = expandedCanvas.clientWidth || 392;
      const eh = expandedCanvas.clientHeight || 216;
      const eCtx = setupHiDpiCanvas(expandedCanvas, ew, eh);
      stageRenderer.render(eCtx, ew, eh, st, dtSec, true);
    }
  }

  async function requestBeatmapForCurrentTrack(forceRefresh = false) {
    const cur = typeof window.__neptuneGetCurrentTrack === 'function'
      ? window.__neptuneGetCurrentTrack()
      : window.__neptuneCurrentTrack;

    const trackId = cur?.id || null;
    if (!trackId) {
      activeTrackId = null;
      engine.setBeatmap(null, null);
      return;
    }

    if (!forceRefresh && trackId === activeTrackId && engine.beatmapTrackId === trackId && engine.beatmap) {
      return;
    }

    activeTrackId = trackId;
    engine.onSeekOrTrackChange();
    engine.setBeatmap(trackId, null);

    // Kutuphane tur ipucu varsa harita gelene kadar kullan
    const hintText = `${cur.title || ''} ${cur.artist || ''} ${cur.genre || ''}`.toLowerCase();
    if (/edm|techno|house|synth|remix|phonk|dubstep|club/.test(hintText)) {
      engine.state.genre = 'electronic';
      engine.state.instruments = ['turntable', 'drums', 'synth', 'bass'];
    } else if (/rap|hip[\s-]?hop|trap|drill|808/.test(hintText)) {
      engine.state.genre = 'hiphop';
      engine.state.instruments = ['turntable', 'drums', 'bass'];
    } else if (/acoustic|akustik|unplugged|piano|lofi|lo-fi|jazz|folk/.test(hintText)) {
      engine.state.genre = 'acoustic';
      engine.state.instruments = ['acoustic_guitar', 'cajon', 'bass'];
    } else {
      engine.state.genre = 'rock';
      engine.state.instruments = ['electric_guitar', 'drums', 'bass'];
    }
    lastUiSyncSignature = '';

    if (!cfg.beatStageEnabled || !window.neptune?.getBeatmap) return;

    try {
      const bm = await window.neptune.getBeatmap(trackId, { useAi: cfg.beatStageAi });
      if (bm && activeTrackId === trackId) {
        engine.setBeatmap(trackId, bm);
        window.__neptuneActiveBeatmap = { trackId, sections: Array.isArray(bm.sections) ? bm.sections : [] };
        window.dispatchEvent(new CustomEvent('neptune:beatmap', { detail: { trackId, beatmap: bm } }));
        lastUiSyncSignature = '';
      }
    } catch {
      // Hata durumunda Katman A canli DSP kesintisiz devam eder
    }
  }

  function maybePrewarmNextTrack() {
    if (!cfg.beatStageEnabled || !audioEl || !window.neptune?.getBeatmap) return;
    const dur = audioEl.duration;
    if (!Number.isFinite(dur) || dur <= 15) return;
    const remaining = dur - audioEl.currentTime;
    if (remaining > 9 || remaining < 0.5) return;

    const queue = window.__neptuneGetQueue?.();
    const nextIdx = window.__neptuneGetNextIndex?.();
    const nextTrack = Array.isArray(queue) && Number.isInteger(nextIdx) ? queue[nextIdx] : null;
    if (!nextTrack?.id || nextTrack.id === prewarmedTrackId || nextTrack.id === activeTrackId) return;

    prewarmedTrackId = nextTrack.id;
    window.neptune.getBeatmap(nextTrack.id, { useAi: cfg.beatStageAi }).catch(() => {});
  }

  function positionPopover() {
    if (!popover || !slot) return;
    const rect = slot.getBoundingClientRect();
    const left = Math.max(12, Math.min(window.innerWidth - 428, rect.left - 16));
    popover.style.left = `${Math.round(left)}px`;
  }

  function setExpanded(open) {
    isExpanded = Boolean(open && cfg.beatStageEnabled);
    if (popover) {
      popover.hidden = !isExpanded;
      if (isExpanded) positionPopover();
    }
    if (slot) {
      slot.classList.toggle('is-expanded', isExpanded);
      slot.setAttribute('aria-expanded', isExpanded ? 'true' : 'false');
    }
    lastUiSyncSignature = '';
    ensureLoop();
  }

  function applySettings(s) {
    if (!s || typeof s !== 'object') return;
    if (typeof s.beatStageEnabled === 'boolean') cfg.beatStageEnabled = s.beatStageEnabled;
    if (['auto', 'rock', 'electronic', 'hiphop', 'acoustic'].includes(s.beatStageStyle)) {
      cfg.beatStageStyle = s.beatStageStyle;
    }
    if (typeof s.beatStageAi === 'boolean') cfg.beatStageAi = s.beatStageAi;
    if (typeof s.beatStageSensitivity === 'number') cfg.beatStageSensitivity = s.beatStageSensitivity;
    if (typeof s.beatStageShowBpm === 'boolean') cfg.beatStageShowBpm = s.beatStageShowBpm;

    stageRenderer.styleOverride = cfg.beatStageStyle;
    engine.setSensitivity(cfg.beatStageSensitivity);

    if (slot) slot.hidden = !cfg.beatStageEnabled;
    if (!cfg.beatStageEnabled) {
      setExpanded(false);
      stopLoop();
      engine.detachAnalyser();
    } else {
      ensureLoop();
    }

    // Ayarlar form elemanlarini guncelle
    if (settingEnabled) settingEnabled.checked = cfg.beatStageEnabled;
    if (settingStyle) settingStyle.value = cfg.beatStageStyle;
    if (quickStyleSelect) quickStyleSelect.value = cfg.beatStageStyle;
    if (settingAi) settingAi.checked = cfg.beatStageAi;
    if (settingSensitivity) settingSensitivity.value = String(cfg.beatStageSensitivity);
    if (settingSensitivityVal) settingSensitivityVal.textContent = `${cfg.beatStageSensitivity.toFixed(2)}x`;
    if (settingShowBpm) settingShowBpm.checked = cfg.beatStageShowBpm;
    if (bpmBadge) bpmBadge.hidden = !cfg.beatStageShowBpm;

    lastUiSyncSignature = '';
  }

  async function refreshAiModelStatus() {
    if (!aiStatusText || !window.neptune?.getDiagnostics) return;
    try {
      const diag = await window.neptune.getDiagnostics();
      const rhythmModel = diag?.models?.rhythm;
      if (rhythmModel?.ready) {
        const mb = Math.max(1, Math.round((rhythmModel.bytes || 0) / (1024 * 1024)));
        aiStatusText.textContent = `${t('beatStage.aiReady', 'Model hazır')} (${mb} MB)`;
      } else {
        aiStatusText.textContent = t('beatStage.aiNotDownloaded', 'Model henüz indirilmedi (~95 MB)');
      }
    } catch {
      aiStatusText.textContent = '';
    }
  }

  // --- Olay Dinleyicileri ---
  if (slot) {
    slot.addEventListener('click', (e) => {
      e.stopPropagation();
      setExpanded(!isExpanded);
    });
    slot.addEventListener('keydown', (e) => {
      if (e.key === 'Enter' || e.key === ' ') {
        e.preventDefault();
        setExpanded(!isExpanded);
      }
    });
  }

  if (closeBtn) {
    closeBtn.addEventListener('click', () => setExpanded(false));
  }

  if (typeof document?.addEventListener === 'function') {
    document.addEventListener('click', (e) => {
      if (!isExpanded || !popover) return;
      if (!popover.contains(e.target) && !slot?.contains(e.target)) {
        setExpanded(false);
      }
    });
    document.addEventListener('keydown', (e) => {
      if (e.key === 'Escape' && isExpanded) {
        setExpanded(false);
      }
    });
    document.addEventListener('visibilitychange', () => {
      if (shouldSuspendLoop()) stopLoop();
      else ensureLoop();
    });
  }

  if (typeof window?.addEventListener === 'function') {
    window.addEventListener('resize', () => {
      if (isExpanded) positionPopover();
    });
    window.addEventListener('neptune:gpu-saver', () => {
      if (shouldSuspendLoop()) stopLoop();
      else ensureLoop();
    });
  }

  // Pencere ortusme ve gorunurluk dinleyicileri
  if (window.neptune?.onOcclusionChanged) {
    window.neptune.onOcclusionChanged((data) => {
      isOccluded = Boolean(data?.occluded);
      if (shouldSuspendLoop()) stopLoop();
      else ensureLoop();
    });
  }
  if (window.neptune?.onVisibilityChanged) {
    window.neptune.onVisibilityChanged((data) => {
      isOccluded = Boolean(data?.hidden || data?.occluded);
      if (shouldSuspendLoop()) stopLoop();
      else ensureLoop();
    });
  }
  if (window.neptune?.onBeatmapReady) {
    window.neptune.onBeatmapReady((data) => {
      if (data?.trackId && data.trackId === activeTrackId && data.beatmap) {
        engine.setBeatmap(data.trackId, data.beatmap);
        lastUiSyncSignature = '';
      }
    });
  }

  // Ses elemani olaylari
  if (audioEl) {
    audioEl.addEventListener('play', () => {
      requestBeatmapForCurrentTrack(false);
      ensureLoop();
    });
    audioEl.addEventListener('loadedmetadata', () => {
      requestBeatmapForCurrentTrack(false);
    });
    audioEl.addEventListener('seeked', () => {
      engine.onSeekOrTrackChange();
    });
    audioEl.addEventListener('ratechange', () => {
      lastUiSyncSignature = '';
    });
    audioEl.addEventListener('timeupdate', () => {
      const cur = window.__neptuneGetCurrentTrack?.() || window.__neptuneCurrentTrack;
      if (cur?.id && cur.id !== activeTrackId) {
        requestBeatmapForCurrentTrack(false);
      }
      maybePrewarmNextTrack();
    });
  }

  // Ayar kontrolleri baglama
  settingEnabled?.addEventListener('change', () => {
    const val = settingEnabled.checked;
    applySettings({ beatStageEnabled: val });
    window.neptune?.setSettings?.({ beatStageEnabled: val });
    if (val) requestBeatmapForCurrentTrack(false);
  });

  const handleStyleChange = (val) => {
    applySettings({ beatStageStyle: val });
    window.neptune?.setSettings?.({ beatStageStyle: val });
  };
  settingStyle?.addEventListener('change', () => handleStyleChange(settingStyle.value));
  quickStyleSelect?.addEventListener('change', () => handleStyleChange(quickStyleSelect.value));

  settingAi?.addEventListener('change', () => {
    const val = settingAi.checked;
    applySettings({ beatStageAi: val });
    window.neptune?.setSettings?.({ beatStageAi: val });
    if (val) requestBeatmapForCurrentTrack(true);
  });

  settingSensitivity?.addEventListener('input', () => {
    const val = Number(settingSensitivity.value);
    if (settingSensitivityVal) settingSensitivityVal.textContent = `${val.toFixed(2)}x`;
    engine.setSensitivity(val);
  });
  settingSensitivity?.addEventListener('change', () => {
    const val = Number(settingSensitivity.value);
    applySettings({ beatStageSensitivity: val });
    window.neptune?.setSettings?.({ beatStageSensitivity: val });
  });

  settingShowBpm?.addEventListener('change', () => {
    const val = settingShowBpm.checked;
    applySettings({ beatStageShowBpm: val });
    window.neptune?.setSettings?.({ beatStageShowBpm: val });
  });

  preloadAiBtn?.addEventListener('click', async () => {
    if (!window.neptune?.preloadRhythmModel) return;
    preloadAiBtn.disabled = true;
    if (aiStatusText) aiStatusText.textContent = t('beatStage.aiDownloading', 'AI modeli indiriliyor...');
    try {
      await window.neptune.preloadRhythmModel();
      await refreshAiModelStatus();
      requestBeatmapForCurrentTrack(true);
    } catch (err) {
      if (aiStatusText) aiStatusText.textContent = String(err?.message || t('beatStage.aiError', 'Model indirilemedi.'));
    } finally {
      preloadAiBtn.disabled = false;
    }
  });

  clearCacheBtn?.addEventListener('click', async () => {
    if (!window.neptune?.clearBeatmapCache) return;
    clearCacheBtn.disabled = true;
    try {
      await window.neptune.clearBeatmapCache();
      engine.setBeatmap(null, null);
      requestBeatmapForCurrentTrack(true);
    } finally {
      clearCacheBtn.disabled = false;
    }
  });

  // Dil değişince model durumu seçilen dilde yeniden yazılır.
  window.addEventListener('neptune:language-changed', () => { refreshAiModelStatus(); });

  // Baslangic yuklemesi
  checkReducedMotion();
  if (window.neptune?.getSettings) {
    window.neptune.getSettings().then((s) => {
      applySettings(s);
      refreshAiModelStatus();
      requestBeatmapForCurrentTrack(false);
    }).catch(() => {});
  }
  if (window.neptune?.onSettingsChanged) {
    window.neptune.onSettingsChanged((s) => {
      applySettings(s);
    });
  }

  ensureLoop();

  window.__neptuneBeatStage = {
    engine,
    renderer: stageRenderer,
    setExpanded,
    refreshBeatmap: () => requestBeatmapForCurrentTrack(true)
  };
})();
