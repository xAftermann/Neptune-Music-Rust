(() => {
  'use strict';

  const volumeBar = document.getElementById('volume-bar');
  const muteBtn = document.getElementById('mute-btn');
  const volumeControls = document.querySelector('.volume-controls');
  const audio = document.getElementById('audio-el');

  if (!volumeBar || !volumeControls || !audio) return;

  // Wrapper ve ok katmani destegi
  let wrapper = volumeBar.closest('.volume-bar-wrapper');
  if (!wrapper) {
    wrapper = document.createElement('div');
    wrapper.className = 'volume-bar-wrapper';
    volumeBar.parentNode.insertBefore(wrapper, volumeBar);
    wrapper.appendChild(volumeBar);
  }
  let trackArrowsOverlay = wrapper.querySelector('.volume-track-arrows-overlay');
  if (!trackArrowsOverlay) {
    trackArrowsOverlay = document.createElement('div');
    trackArrowsOverlay.className = 'volume-track-arrows-overlay';
    trackArrowsOverlay.setAttribute('aria-hidden', 'true');
    wrapper.appendChild(trackArrowsOverlay);
  }

  // Create badge element if not present
  let badge = document.getElementById('volume-indicator-badge');
  if (!badge) {
    badge = document.createElement('div');
    badge.id = 'volume-indicator-badge';
    badge.className = 'volume-indicator-badge';
    volumeControls.appendChild(badge);
  }

  let hideTimeout = null;
  let interactionTimer = null;

  function isCurrentlyPlaying() {
    return Boolean(audio && !audio.paused && !audio.ended && (audio.currentTime > 0 || audio.src));
  }

  function schedulePausedFade(delay = 2000) {
    if (interactionTimer) clearTimeout(interactionTimer);
    interactionTimer = setTimeout(() => {
      if (!isCurrentlyPlaying()) {
        volumeControls.classList.add('vol-paused');
      }
    }, delay);
  }

  function updatePlaybackState() {
    if (isCurrentlyPlaying()) {
      if (interactionTimer) clearTimeout(interactionTimer);
      volumeControls.classList.remove('vol-paused');
    } else {
      schedulePausedFade(1200);
    }
  }

  function getVolumeColor(vol, isMuted) {
    if (isMuted || vol <= 0) {
      return {
        color: '#15181e', // pitch black obsidian
        glow: 'rgba(0, 0, 0, 0)',
        textColor: '#64748b',
        label: '',
        isBloodRed: false,
        isMasmavi: false,
        isMuted: true
      };
    }

    let r, g, b;
    if (vol <= 30) {
      // Yeşil bölge (1 - 30%)
      const t = vol / 30;
      r = Math.round(16 + (34 - 16) * t);
      g = Math.round(185 + (220 - 185) * t);
      b = Math.round(100 - 35 * t);
    } else if (vol <= 60) {
      // Yeşil -> Sarı / Kehribar (31 - 60%)
      const t = (vol - 30) / 30;
      r = Math.round(34 + (245 - 34) * t);
      g = Math.round(220 - (220 - 158) * t);
      b = Math.round(65 - 55 * t);
    } else if (vol <= 85) {
      // Sarı -> Turuncu / Mercan (61 - 85%)
      const t = (vol - 60) / 25;
      r = Math.round(245 + (240 - 245) * t);
      g = Math.round(158 - (158 - 45) * t);
      b = Math.round(10 + (30 - 10) * t);
    } else if (vol < 100) {
      // 86 - 99%: Kan kırmızısı (Blood Red / Crimson)
      const t = (vol - 85) / 14;
      r = Math.round(230 - (230 - 165) * t);
      g = Math.round(25 - 25 * t);
      b = Math.round(35 - 35 * t);
    } else {
      // %100: Masmavi (Electric Cyan Blue)
      return {
        color: '#00d4ff',
        glow: 'rgba(0, 212, 255, 0.9)',
        textColor: '#38bdf8',
        label: '100%',
        isBloodRed: false,
        isMasmavi: true,
        isMuted: false
      };
    }

    const hex = `rgb(${r}, ${g}, ${b})`;
    const glow = `rgba(${r}, ${g}, ${b}, ${0.35 + (vol / 100) * 0.45})`;

    return {
      color: hex,
      glow: glow,
      textColor: vol >= 85 ? '#ff4d4d' : vol <= 30 ? '#4ade80' : '#fbbf24',
      label: `${Math.round(vol)}%`,
      isBloodRed: vol >= 85,
      isMasmavi: false,
      isMuted: false
    };
  }

  let prevVol = volumeBar ? Number(volumeBar.value) : 80;
  let muteRampId = null;
  let muteClassTimer = null;

  function cancelMuteRamp() {
    if (muteRampId !== null) {
      cancelAnimationFrame(muteRampId);
      muteRampId = null;
    }
  }

  function triggerMegaphoneToggleAnim(isMuting) {
    if (muteClassTimer) clearTimeout(muteClassTimer);
    volumeControls.classList.remove('vol-muting-anim', 'vol-unmuting-anim');
    if (muteBtn) muteBtn.classList.remove('vol-muting-anim', 'vol-unmuting-anim');
    void volumeControls.offsetWidth;
    const animClass = isMuting ? 'vol-muting-anim' : 'vol-unmuting-anim';
    volumeControls.classList.add(animClass);
    if (muteBtn) muteBtn.classList.add(animClass);
    muteClassTimer = setTimeout(() => {
      volumeControls.classList.remove('vol-muting-anim', 'vol-unmuting-anim');
      if (muteBtn) muteBtn.classList.remove('vol-muting-anim', 'vol-unmuting-anim');
    }, 480);
  }

  function animateMuteToggle(toMuted, targetVol = 0, fromVolOverride = null) {
    cancelMuteRamp();
    if (interactionTimer) clearTimeout(interactionTimer);
    volumeControls.classList.remove('vol-paused');

    const startVol = fromVolOverride !== null
      ? Number(fromVolOverride)
      : Number(volumeBar.value);
    const endVol = toMuted ? 0 : Math.max(1, Math.min(100, Number(targetVol) || 80));
    const duration = toMuted ? 300 : 340;
    const startTime = performance.now();

    triggerMegaphoneToggleAnim(toMuted);

    function step(now) {
      const elapsed = Math.max(0, now - startTime);
      const progress = Math.min(1, elapsed / duration);
      // Yumusak akustik gecis eğrisi (cubic ease-out)
      const eased = 1 - Math.pow(1 - progress, 3);
      const currentVol = startVol + (endVol - startVol) * eased;
      const roundedVol = progress >= 1 ? endVol : Math.round(currentVol);

      volumeBar.value = String(roundedVol);
      audio.volume = Math.max(0, Math.min(1, currentVol / 100));

      if (progress < 1) {
        updateVisuals(true, { ramping: true, toMuted });
        muteRampId = requestAnimationFrame(step);
      } else {
        muteRampId = null;
        volumeBar.value = String(endVol);
        audio.volume = Math.max(0, Math.min(1, endVol / 100));
        updateVisuals(!toMuted);
        if (!isCurrentlyPlaying()) {
          schedulePausedFade(2500);
        }
      }
    }

    muteRampId = requestAnimationFrame(step);
  }

  function updateVisuals(showBadge = false, opts = {}) {
    const vol = Number(volumeBar.value);
    const isRampingMute = Boolean(opts && opts.ramping && opts.toMuted && vol > 0);
    const isMuted = isRampingMute
      ? (audio.muted || vol === 0)
      : (audio.muted || vol === 0 || muteBtn.classList.contains('on'));

    const info = getVolumeColor(vol, isMuted);

    volumeControls.style.setProperty('--vol-color', info.color);
    volumeControls.style.setProperty('--vol-glow', info.glow);
    volumeControls.style.setProperty('--vol-percent', `${vol}%`);

    volumeBar.style.setProperty('--vol-color', info.color);
    volumeBar.style.setProperty('--vol-glow', info.glow);
    volumeBar.style.setProperty('--vol-percent', `${vol}%`);

    if (wrapper) {
      wrapper.style.setProperty('--vol-color', info.color);
      wrapper.style.setProperty('--vol-glow', info.glow);
      wrapper.style.setProperty('--vol-percent', `${vol}%`);
    }

    updatePlaybackState();

    // Kademeli ses dalgasi seviyeleri (kisildikca azalir, 0'da yok olur)
    let waveLevel = 0;
    if (!info.isMuted && vol > 0) {
      if (vol <= 33) waveLevel = 1;
      else if (vol <= 66) waveLevel = 2;
      else if (vol < 95) waveLevel = 3;
      else waveLevel = 4; // %95+ oklar
    }

    volumeControls.classList.toggle('vol-muted', info.isMuted);
    volumeControls.classList.toggle('vol-level-0', waveLevel === 0);
    volumeControls.classList.toggle('vol-level-1', waveLevel === 1);
    volumeControls.classList.toggle('vol-level-2', waveLevel === 2);
    volumeControls.classList.toggle('vol-level-3', waveLevel === 3);

    volumeControls.classList.toggle('vol-blood-red', info.isBloodRed && !info.isMuted);
    volumeControls.classList.toggle('vol-masmavi', info.isMasmavi && !info.isMuted);

    // %75 asildiginda ses cubugunun icinden yavasca akan beyaz oklar
    const hasTrackArrows = vol > 75 && !info.isMuted;
    volumeControls.classList.toggle('vol-track-arrows', hasTrackArrows);

    // %95 ve uzeri seviyede simge yanindaki akan oklar aktiflesir
    const hasArrows = vol >= 95 && !info.isMuted;
    volumeControls.classList.toggle('vol-max-arrows-active', hasArrows);

    // %100 seviyesine ilk geciste hoparlor sekme/itme efekti
    const isNow100 = (vol === 100 && !info.isMuted);
    if (isNow100 && prevVol < 100) {
      const cone = document.querySelector('#volume-icon .vol-cone');
      if (cone) {
        cone.classList.remove('vol-cone-kick');
        void cone.offsetWidth; // reflow tetikle
        cone.classList.add('vol-cone-kick');
        setTimeout(() => cone.classList.remove('vol-cone-kick'), 260);
      }
    }
    prevVol = vol;

    if (showBadge && !info.isMuted && vol > 0 && info.label) {
      badge.textContent = info.label;
      badge.style.setProperty('--vol-color', info.color);
      badge.style.setProperty('--vol-glow', info.glow);
      badge.classList.add('visible');
      if (hideTimeout) clearTimeout(hideTimeout);
      hideTimeout = setTimeout(() => {
        badge.classList.remove('visible');
      }, 1400);
    } else if (!opts || !opts.ramping) {
      badge.classList.remove('visible');
    }
  }

  // Event Listeners
  function onVolumeInteraction() {
    if (interactionTimer) clearTimeout(interactionTimer);
    volumeControls.classList.remove('vol-paused');
    updateVisuals(true);
    if (!isCurrentlyPlaying()) {
      schedulePausedFade(2500);
    }
  }

  volumeBar.addEventListener('input', onVolumeInteraction);
  volumeBar.addEventListener('change', onVolumeInteraction);
  volumeControls.addEventListener('mouseenter', () => {
    if (muteRampId !== null) return;
    onVolumeInteraction();
  });

  audio.addEventListener('volumechange', () => {
    if (muteRampId !== null) return;
    const targetVal = Math.round(audio.volume * 100);
    if (Math.abs(Number(volumeBar.value) - targetVal) > 1 && !audio.muted) {
      volumeBar.value = String(targetVal);
    }
    updateVisuals(false);
  });

  muteBtn.addEventListener('click', () => {
    if (muteRampId !== null) return;
    setTimeout(() => {
      if (muteRampId === null) onVolumeInteraction();
    }, 60);
  });

  // Mouse wheel volume scrolling
  volumeControls.addEventListener('wheel', (e) => {
    e.preventDefault();
    cancelMuteRamp();
    const current = Number(volumeBar.value);
    const step = e.deltaY < 0 ? 5 : -5;
    const next = Math.max(0, Math.min(100, current + step));
    if (next !== current) {
      volumeBar.value = String(next);
      audio.volume = next / 100;
      audio.muted = false;
      volumeBar.dispatchEvent(new Event('input'));
      onVolumeInteraction();
    }
  }, { passive: false });

  // Şarkı başladığında animasyonu canlandır, durduğunda 0.85s içinde zarifçe sönsün
  audio.addEventListener('play', () => {
    if (interactionTimer) clearTimeout(interactionTimer);
    volumeControls.classList.remove('vol-paused');
  });
  audio.addEventListener('playing', () => {
    if (interactionTimer) clearTimeout(interactionTimer);
    volumeControls.classList.remove('vol-paused');
  });
  audio.addEventListener('pause', () => {
    schedulePausedFade(1000);
  });
  audio.addEventListener('ended', () => {
    schedulePausedFade(1000);
  });

  // Expose global helpers
  window.__neptuneUpdateVolumeVisuals = updateVisuals;
  window.__neptuneAnimateMuteToggle = animateMuteToggle;
  window.__neptuneCancelMuteRamp = cancelMuteRamp;

  // Initial render
  updateVisuals(false);
})();
