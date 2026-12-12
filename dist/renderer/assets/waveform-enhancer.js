(() => {
  'use strict';

  const canvas = document.getElementById('waveform-canvas');
  const seekBar = document.getElementById('seek-bar');
  const audio = document.getElementById('audio-el');
  const seekWrap = document.querySelector('.seek-track-wrap');

  if (!canvas || !seekBar || !audio || !seekWrap) return;

  const BAR_COUNT = 110;
  let activePeaks = null;
  let activeSections = [];
  let currentTrackId = null;
  let hoverPercent = null;
  let isHovering = false;
  let animFrameId = null;
  const abLoop = { state: 'off', a: null, b: null };
  const abBtn = document.getElementById('ab-loop-btn');

  const SECTION_COLORS = {
    intro: 'rgba(148, 163, 184, 0.55)',
    verse: 'rgba(66, 184, 255, 0.5)',
    bridge: 'rgba(167, 139, 250, 0.65)',
    chorus: 'rgba(251, 191, 36, 0.8)',
    drop: 'rgba(244, 63, 94, 0.85)',
    outro: 'rgba(148, 163, 184, 0.45)'
  };
  const SECTION_LABELS = {
    intro: 'Giriş',
    verse: 'Verse',
    bridge: 'Köprü',
    chorus: 'Nakarat',
    drop: 'Drop',
    outro: 'Çıkış'
  };

  function getSectionAtTime(sec) {
    if (!Array.isArray(activeSections) || !activeSections.length) return null;
    for (let i = 0; i < activeSections.length; i++) {
      const s = activeSections[i];
      if (typeof s?.start === 'number' && typeof s?.end === 'number' && sec >= s.start && sec <= s.end) {
        return s;
      }
    }
    return null;
  }

  function updateAbButton() {
    if (!abBtn) return;
    if (abLoop.state === 'a') {
      abBtn.textContent = 'A..';
      abBtn.classList.add('active');
    } else if (abLoop.state === 'active') {
      abBtn.textContent = 'A-B';
      abBtn.classList.add('active');
    } else {
      abBtn.textContent = 'A-B';
      abBtn.classList.remove('active');
    }
  }

  function resetAbLoop() {
    abLoop.state = 'off';
    abLoop.a = null;
    abLoop.b = null;
    updateAbButton();
  }

  if (abBtn) {
    abBtn.addEventListener('click', () => {
      if (!audio.duration) return;
      if (abLoop.state === 'off') {
        abLoop.a = audio.currentTime || 0;
        abLoop.b = null;
        abLoop.state = 'a';
      } else if (abLoop.state === 'a') {
        const cur = audio.currentTime || 0;
        if (cur > abLoop.a + 0.5) {
          abLoop.b = cur;
          abLoop.state = 'active';
        } else {
          abLoop.a = cur;
        }
      } else {
        resetAbLoop();
      }
      updateAbButton();
      queueDraw();
    });

    abBtn.addEventListener('contextmenu', (e) => {
      e.preventDefault();
      if (!Array.isArray(activeSections) || !activeSections.length) return;
      const target = activeSections.find((s) => /chorus|drop/i.test(String(s?.type || s?.label || '')));
      if (target && typeof target.start === 'number' && typeof target.end === 'number' && target.end > target.start + 1) {
        abLoop.a = target.start;
        abLoop.b = target.end;
        abLoop.state = 'active';
        audio.currentTime = target.start;
        updateAbButton();
        queueDraw();
      }
    });
  }

  // Format seconds to mm:ss
  function formatTime(sec) {
    if (!Number.isFinite(sec) || sec < 0) return '0:00';
    const m = Math.floor(sec / 60);
    const s = Math.floor(sec % 60);
    return `${m}:${s < 10 ? '0' : ''}${s}`;
  }

  const esc = (s) => String(s || '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));

  function getLyricAtTime(sec) {
    let lines = null;
    if (typeof window.__neptuneGetCurrentLyrics === 'function') {
      try { lines = window.__neptuneGetCurrentLyrics(); } catch { lines = null; }
    }
    if (!Array.isArray(lines) || lines.length === 0) {
      if (Array.isArray(window.__neptuneParsedLyrics) && window.__neptuneParsedLyrics.length > 0) {
        lines = window.__neptuneParsedLyrics;
      }
    }
    if (!Array.isArray(lines) || lines.length === 0) return null;

    const targetMs = sec * 1000;
    let match = null;
    for (let i = 0; i < lines.length; i++) {
      const line = lines[i];
      if (typeof line?.startMs === 'number' && line.startMs <= targetMs) {
        match = line;
      } else if (typeof line?.startMs === 'number' && line.startMs > targetMs) {
        break;
      }
    }
    const text = match?.text ? String(match.text).trim() : null;
    return text && text.length > 0 ? text : null;
  }

  // Deterministic aesthetic fallback waveform based on track seed
  function generateFallbackPeaks(seedString, count = BAR_COUNT) {
    let hash = 0;
    for (let i = 0; i < seedString.length; i++) {
      hash = (hash << 5) - hash + seedString.charCodeAt(i);
      hash |= 0;
    }
    const rnd = () => {
      hash = Math.imul(hash ^ (hash >>> 15), 1 | hash);
      hash ^= hash + Math.imul(hash ^ (hash >>> 7), 61 | hash) ^ hash;
      return ((hash ^ (hash >>> 14)) >>> 0) / 4294967296;
    };

    const peaks = new Float32Array(count);
    let prev = 0.25;
    for (let i = 0; i < count; i++) {
      const progress = i / count;
      // Macro structure: intro quiet (0-10%), buildup (10-30%), drop (30-55%), breakdown (55-65%), drop 2 (65-88%), outro (88-100%)
      let envelope = 0.6;
      if (progress < 0.1) envelope = 0.2 + progress * 4;
      else if (progress >= 0.3 && progress <= 0.55) envelope = 0.85;
      else if (progress > 0.55 && progress <= 0.65) envelope = 0.45;
      else if (progress > 0.65 && progress <= 0.88) envelope = 0.9;
      else if (progress > 0.88) envelope = 0.9 - (progress - 0.88) * 6;

      const noise = rnd() * 0.4 - 0.2;
      const target = Math.max(0.12, Math.min(0.98, envelope + noise));
      prev = prev * 0.5 + target * 0.5;
      peaks[i] = prev;
    }
    return peaks;
  }

  // Create floating time tooltip
  const tooltip = document.createElement('div');
  tooltip.id = 'waveform-scrub-tooltip';
  tooltip.className = 'waveform-scrub-tooltip';
  tooltip.hidden = true;
  document.body.appendChild(tooltip);

  function drawWaveform() {
    const ctx = canvas.getContext('2d');
    const dpr = window.devicePixelRatio || 1;
    const rect = canvas.getBoundingClientRect();
    const w = rect.width;
    const h = rect.height;

    if (w <= 0 || h <= 0) return;

    if (canvas.width !== Math.round(w * dpr) || canvas.height !== Math.round(h * dpr)) {
      canvas.width = Math.round(w * dpr);
      canvas.height = Math.round(h * dpr);
    }

    ctx.save();
    ctx.scale(dpr, dpr);
    ctx.clearRect(0, 0, w, h);

    const peaks = activePeaks || generateFallbackPeaks(currentTrackId || 'default_seed');
    const totalBars = peaks.length;
    const barWidth = Math.max(1.5, (w / totalBars) * 0.68);
    const barSpacing = w / totalBars;

    const currentProgress = audio.duration ? Math.min(1, Math.max(0, audio.currentTime / audio.duration)) : 0;
    const currentBarIdx = Math.floor(currentProgress * totalBars);
    const hoverBarIdx = (isHovering && hoverPercent !== null) ? Math.floor(hoverPercent * totalBars) : -1;

    // Gradient for played progress
    const playedGrad = ctx.createLinearGradient(0, 0, 0, h);
    playedGrad.addColorStop(0, '#75d6ff');
    playedGrad.addColorStop(1, '#2ba8f5');

    const hoverGrad = 'rgba(66, 184, 255, 0.45)';
    const unplayedColor = 'rgba(255, 255, 255, 0.22)';

    for (let i = 0; i < totalBars; i++) {
      const peak = peaks[i];
      // SoundCloud style: 75% above baseline, 25% below
      const barH = Math.max(3, peak * (h - 2));
      const x = i * barSpacing;
      const y = (h - barH) / 2;
      const radius = Math.min(barWidth / 2, 2);

      let fill = unplayedColor;
      if (i <= currentBarIdx) {
        fill = playedGrad;
      } else if (isHovering && hoverBarIdx > currentBarIdx && i <= hoverBarIdx) {
        fill = hoverGrad;
      }

      ctx.fillStyle = fill;
      // Draw rounded capsule
      ctx.beginPath();
      if (ctx.roundRect) {
        ctx.roundRect(x, y, barWidth, barH, radius);
      } else {
        ctx.rect(x, y, barWidth, barH);
      }
      ctx.fill();
    }

    // Draw section strip along the bottom edge
    if (Array.isArray(activeSections) && activeSections.length && audio.duration > 0) {
      for (let i = 0; i < activeSections.length; i++) {
        const sec = activeSections[i];
        const sx = Math.max(0, Math.min(w, (sec.start / audio.duration) * w));
        const ex = Math.max(sx, Math.min(w, (sec.end / audio.duration) * w));
        const key = String(sec.type || sec.label || '').toLowerCase();
        ctx.fillStyle = SECTION_COLORS[key] || 'rgba(148, 163, 184, 0.35)';
        ctx.fillRect(sx, h - 3, Math.max(2, ex - sx - 1), 2.5);
      }
    }

    // Draw A-B loop region and markers
    if (audio.duration > 0 && abLoop.a !== null) {
      const ax = Math.max(0, Math.min(w, (abLoop.a / audio.duration) * w));
      if (abLoop.state === 'active' && abLoop.b !== null) {
        const bx = Math.max(ax, Math.min(w, (abLoop.b / audio.duration) * w));
        ctx.fillStyle = 'rgba(66, 184, 255, 0.16)';
        ctx.fillRect(ax, 0, bx - ax, h);
        ctx.fillStyle = '#42b8ff';
        ctx.fillRect(bx - 1, 0, 2, h);
      }
      ctx.fillStyle = '#42b8ff';
      ctx.fillRect(ax - 1, 0, 2, h);
    }

    // Draw hover scrub needle
    if (isHovering && hoverPercent !== null) {
      const needleX = hoverPercent * w;
      ctx.fillStyle = 'rgba(255, 255, 255, 0.85)';
      ctx.fillRect(needleX - 0.5, 0, 1.5, h);
    }

    ctx.restore();
  }

  function queueDraw() {
    if (!animFrameId) {
      animFrameId = requestAnimationFrame(() => {
        animFrameId = null;
        drawWaveform();
      });
    }
  }

  async function loadWaveform(track) {
    resetAbLoop();
    if (!track) {
      activePeaks = null;
      activeSections = [];
      currentTrackId = null;
      queueDraw();
      return;
    }

    currentTrackId = track.id || track.title || 'neptune';
    activePeaks = generateFallbackPeaks(currentTrackId);
    const cachedBm = window.__neptuneActiveBeatmap;
    activeSections = (cachedBm && cachedBm.trackId === track.id && Array.isArray(cachedBm.sections)) ? cachedBm.sections : [];
    queueDraw();

    if (window.neptune?.getWaveform && track.id) {
      try {
        const rawPeaks = await window.neptune.getWaveform(track.id);
        if (Array.isArray(rawPeaks) && rawPeaks.length > 0) {
          // Downsample or interpolate to BAR_COUNT
          const res = new Float32Array(BAR_COUNT);
          const step = rawPeaks.length / BAR_COUNT;
          for (let i = 0; i < BAR_COUNT; i++) {
            const idx = Math.floor(i * step);
            res[i] = Math.max(0.1, Number(rawPeaks[idx]) || 0.1);
          }
          activePeaks = res;
          queueDraw();
        }
      } catch (e) {
        // Fallback remains active
      }
    }
  }

  // Hover & scrub interactions
  seekWrap.addEventListener('mousemove', (e) => {
    const rect = seekWrap.getBoundingClientRect();
    const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
    hoverPercent = ratio;
    isHovering = true;

    if (audio.duration) {
      const targetSec = ratio * audio.duration;
      const formattedTime = formatTime(targetSec);
      const secObj = getSectionAtTime(targetSec);
      const secKey = String(secObj?.type || secObj?.label || '').toLowerCase();
      const secLabel = SECTION_LABELS[secKey] || (secObj?.label ? String(secObj.label) : '');
      const lyricText = getLyricAtTime(targetSec);

      if (lyricText || secLabel) {
        tooltip.classList.add('has-lyric');
        const tag = secLabel ? `<span class="waveform-tooltip-text" style="color:#75d6ff;">[${esc(secLabel)}]</span> ` : '';
        const lyr = lyricText ? `<span class="waveform-tooltip-sep">·</span><span class="waveform-tooltip-text">${esc(lyricText)}</span>` : '';
        tooltip.innerHTML = `<span class="waveform-tooltip-time">${formattedTime}</span> ${tag}${lyr}`;
      } else {
        tooltip.classList.remove('has-lyric');
        tooltip.textContent = formattedTime;
      }

      const tooltipWidth = tooltip.offsetWidth || 140;
      let leftPos = e.clientX;
      const halfWidth = tooltipWidth / 2;
      if (leftPos - halfWidth < 12) leftPos = halfWidth + 12;
      if (leftPos + halfWidth > window.innerWidth - 12) leftPos = window.innerWidth - halfWidth - 12;

      tooltip.style.left = `${leftPos}px`;
      tooltip.style.top = `${rect.top - (lyricText ? 36 : 28)}px`;
      tooltip.hidden = false;
    }
    queueDraw();
  });

  seekWrap.addEventListener('mouseleave', () => {
    isHovering = false;
    hoverPercent = null;
    tooltip.hidden = true;
    queueDraw();
  });

  // Re-draw on audio progress & enforce A-B loop
  audio.addEventListener('timeupdate', () => {
    if (abLoop.state === 'active' && abLoop.a !== null && abLoop.b !== null && audio.currentTime >= abLoop.b) {
      audio.currentTime = abLoop.a;
    }
    queueDraw();
  });
  audio.addEventListener('seeking', queueDraw);
  audio.addEventListener('seeked', queueDraw);
  audio.addEventListener('loadedmetadata', queueDraw);
  window.addEventListener('resize', queueDraw);

  window.addEventListener('neptune:beatmap', (event) => {
    const d = event?.detail;
    if (d && d.trackId && d.trackId === currentTrackId) {
      activeSections = Array.isArray(d.beatmap?.sections) ? d.beatmap.sections : [];
      queueDraw();
    }
  });

  window.addEventListener('neptune:trackchange', (event) => {
    loadWaveform(event.detail);
  });

  // Expose global API
  window.__neptuneWaveformEnhancer = {
    loadWaveform,
    refresh: queueDraw
  };

  if (window.__neptuneCurrentTrack) {
    loadWaveform(window.__neptuneCurrentTrack);
  }
})();
