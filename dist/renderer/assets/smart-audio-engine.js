/**
 * Neptune Music - Akıllı DJ Geçişi ve Boşluksuz Çalma (Smart Silence Skip & DJ Engine)
 * Şarkı başındaki ve sonundaki sessizliği otomatik tespit edip atlar.
 */

(function () {
  let silenceSkipEnabled = true;
  let crossfadeEnabled = false;
  let crossfadeSeconds = 4;
  let gaplessEnabled = true;
  let isSkippingLeadIn = false;
  let trailingSilenceCounter = 0;
  let isFadingOut = false;

  function initSmartAudioEngine() {
    const silenceToggle = document.getElementById('silence-skip-toggle');
    const crossfadeToggle = document.getElementById('crossfade-toggle');
    const crossfadeSlider = document.getElementById('crossfade-duration-slider');

    if (window.neptune?.getSettings) {
      window.neptune.getSettings().then((settings) => {
        if (!settings) return;
        silenceSkipEnabled = Boolean(settings.silenceSkipEnabled ?? true);
        crossfadeEnabled = Boolean(settings.crossfade ?? false);
        crossfadeSeconds = Number(settings.crossfadeSeconds ?? 4);
        gaplessEnabled = Boolean(settings.gaplessPlayback ?? true);

        if (silenceToggle) silenceToggle.checked = silenceSkipEnabled;
        if (crossfadeToggle) crossfadeToggle.checked = crossfadeEnabled;
        if (crossfadeSlider) crossfadeSlider.value = crossfadeSeconds;
      }).catch((err) => {
        console.warn('[smart-audio] Ayarlar alınamadı:', err);
      });
    }

    if (silenceToggle) {
      silenceToggle.addEventListener('change', () => {
        silenceSkipEnabled = silenceToggle.checked;
        window.neptune?.setSettings?.({ silenceSkipEnabled });
      });
    }

    if (crossfadeToggle) {
      crossfadeToggle.addEventListener('change', () => {
        crossfadeEnabled = crossfadeToggle.checked;
        window.neptune?.setSettings?.({ crossfade: crossfadeEnabled });
      });
    }

    if (crossfadeSlider) {
      crossfadeSlider.addEventListener('input', () => {
        crossfadeSeconds = Number(crossfadeSlider.value);
        window.neptune?.setSettings?.({ crossfadeSeconds });
      });
    }

    setupAudioSilenceDetector();
    setupCrossfadeEngine();
    setupNextTrackPreVerifier();
  }

  // Akıllı ve Dengeli Karışık Çalma (Smart Balanced Shuffle)
  function balancedShuffle(tracks, currentIndex = 0) {
    if (!Array.isArray(tracks) || tracks.length <= 2) return tracks ? [...tracks] : [];
    const current = tracks[currentIndex];
    const rest = tracks.filter((_, idx) => idx !== currentIndex);

    // Sanatçıya göre grupla
    const groups = new Map();
    for (const track of rest) {
      const artist = (track.artist || 'Unknown').trim().toLowerCase();
      if (!groups.has(artist)) groups.set(artist, []);
      groups.get(artist).push(track);
    }

    // Her grubu kendi içinde karıştır
    for (const list of groups.values()) {
      for (let i = list.length - 1; i > 0; i--) {
        const j = Math.floor(Math.random() * (i + 1));
        [list[i], list[j]] = [list[j], list[i]];
      }
    }

    // Grupları büyüklüğe göre sırala
    const sortedGroups = Array.from(groups.values()).sort((a, b) => b.length - a.length);
    const result = [];
    let lastArtist = current ? (current.artist || '').trim().toLowerCase() : null;

    while (sortedGroups.some((g) => g.length > 0)) {
      let chosenGroup = null;
      // Son çalan sanatçıyla aynı olmayan en büyük grubu seç
      for (const group of sortedGroups) {
        if (group.length > 0) {
          const grpArtist = (group[0].artist || '').trim().toLowerCase();
          if (grpArtist !== lastArtist) {
            chosenGroup = group;
            break;
          }
        }
      }
      // Eğer başka sanatçı kalmadıysa mecburen mevcut gruptan al
      if (!chosenGroup) {
        chosenGroup = sortedGroups.find((g) => g.length > 0);
      }
      if (chosenGroup && chosenGroup.length > 0) {
        const picked = chosenGroup.shift();
        result.push(picked);
        lastArtist = (picked.artist || '').trim().toLowerCase();
      }
      sortedGroups.sort((a, b) => b.length - a.length);
    }

    return current ? [current, ...result] : result;
  }

  if (typeof window !== 'undefined') {
    window.__neptuneBalancedShuffle = balancedShuffle;
  }

  function fadeAudioNode(targetGain, durationSec) {
    const node = window.__neptuneAudioNodes?.preMasterNode || window.__neptuneAudioNodes?.preMaster || window.__neptuneAudioNodes?.gainNode;
    const ctx = window.__neptuneAudioCtx || window.__neptuneAudioContext;
    if (node && node.gain && ctx && ctx.state === 'running') {
      const now = ctx.currentTime;
      node.gain.cancelScheduledValues(now);
      node.gain.setValueAtTime(node.gain.value, now);
      node.gain.linearRampToValueAtTime(Math.max(0.0001, targetGain), now + Math.max(0.05, durationSec));
    }
  }

  function setupCrossfadeEngine() {
    const audioEl = document.getElementById('audio-el') || document.querySelector('audio');
    if (!audioEl) return;

    audioEl.addEventListener('play', () => {
      if (crossfadeEnabled && crossfadeSeconds > 0) {
        fadeAudioNode(1.0, Math.min(crossfadeSeconds, 3.0));
      } else {
        fadeAudioNode(1.0, 0.05);
      }
      isFadingOut = false;
    });

    audioEl.addEventListener('timeupdate', () => {
      if (!crossfadeEnabled || crossfadeSeconds <= 0 || isFadingOut) return;
      if (!audioEl.duration || audioEl.duration <= crossfadeSeconds * 2) return;

      const timeLeft = audioEl.duration - audioEl.currentTime;
      if (timeLeft <= crossfadeSeconds && !isFadingOut) {
        isFadingOut = true;
        fadeAudioNode(0.001, crossfadeSeconds);
      }
    });

    // Kullanıcı elle "sonraki" butonuna bastığında pıtırtıyı önleyen mikro-fade
    const nextBtn = document.getElementById('next-btn');
    if (nextBtn) {
      nextBtn.addEventListener('click', () => {
        fadeAudioNode(0.001, 0.15);
      }, { capture: true });
    }
  }

  function isPluginSilenceTrimmerActive() {
    if (typeof window === 'undefined') return false;
    if (window.__neptuneSilenceTrimmerActive) return true;
    if (typeof document !== 'undefined' && document.getElementById('xaeonn-trim-pill')) return true;
    if (window.NeptunePluginAPI?.isPluginActive && window.NeptunePluginAPI.isPluginActive('silence-trimmer')) return true;
    if (window.NeptunePluginAPI?.getActivePlugins && typeof window.NeptunePluginAPI.getActivePlugins === 'function') {
      try {
        const active = window.NeptunePluginAPI.getActivePlugins();
        if (Array.isArray(active) && active.includes('silence-trimmer')) return true;
      } catch {}
    }
    return false;
  }

  function setupAudioSilenceDetector() {
    const audioEl = document.getElementById('audio-el') || document.querySelector('audio');
    if (!audioEl) return;

    let checkTimeout = null;
    let freqData = new Uint8Array(128);

    function scheduleNextCheck() {
      if (checkTimeout) clearTimeout(checkTimeout);
      if (!silenceSkipEnabled || audioEl.paused || audioEl.ended) return;

      let delay = 150;
      if (audioEl.duration && audioEl.currentTime >= 4.0 && audioEl.currentTime < audioEl.duration - 6.0) {
        delay = 500; // Sarki govdesinde CPU uyandirma frekansini dusur
      }
      checkTimeout = setTimeout(() => {
        checkSilenceState();
        scheduleNextCheck();
      }, delay);
    }

    audioEl.addEventListener('play', () => {
      if (!silenceSkipEnabled) return;
      isSkippingLeadIn = true;
      trailingSilenceCounter = 0;
      scheduleNextCheck();
    });

    audioEl.addEventListener('pause', () => {
      if (checkTimeout) clearTimeout(checkTimeout);
    });

    audioEl.addEventListener('ended', () => {
      if (checkTimeout) clearTimeout(checkTimeout);
      isSkippingLeadIn = false;
    });

    function checkSilenceState() {
      if (!silenceSkipEnabled || audioEl.paused || audioEl.ended) return;
      if (isPluginSilenceTrimmerActive()) {
        // Sessizlik Kesici (silence-trimmer) eklentisi devredeyken iki mekanizmanın
        // currentTime üzerinde çekişmesini (jitter/yarış durumu) önlemek için atla.
        isSkippingLeadIn = false;
        trailingSilenceCounter = 0;
        return;
      }

      const analyser = window.__neptuneAudioNodes?.analyser;
      if (!analyser) return;

      const binCount = analyser.frequencyBinCount || 128;
      if (freqData.length !== binCount) {
        freqData = new Uint8Array(binCount);
      }
      analyser.getByteFrequencyData(freqData);
      let sum = 0;
      for (let i = 0; i < freqData.length; i++) {
        sum += freqData[i];
      }
      const avgVolume = sum / freqData.length;

      // 1. Şarkı Başı Sessizlik Atlama (Lead-in Silence Skip)
      if (isSkippingLeadIn) {
        if (audioEl.currentTime < 4.0) {
          if (avgVolume < 2.5) {
            // Sessiz alan, hızlıca 0.35s ileri sararak ses girişini yakala
            audioEl.currentTime = Math.min(audioEl.currentTime + 0.35, 4.0);
          } else {
            // Ses başladı, arama bitti
            isSkippingLeadIn = false;
          }
        } else {
          isSkippingLeadIn = false;
        }
      }

      // 2. Şarkı Sonu Sessizlik Atlama (Trailing Silence Skip)
      if (audioEl.duration && audioEl.duration > 25 && audioEl.currentTime > audioEl.duration - 6) {
        if (avgVolume < 2.0) {
          trailingSilenceCounter++;
          // Yaklaşık 1.2 saniye boyunca mutlak sessizlik varsa sonraki şarkıya geç
          if (trailingSilenceCounter >= 8) {
            trailingSilenceCounter = 0;
            const nextBtn = document.getElementById('next-btn');
            if (nextBtn) {
              nextBtn.click();
            }
          }
        } else {
          trailingSilenceCounter = 0;
        }
      }
    }
  }

  // 3. Şarkı bitimine 8 saniye kala sonraki şarkının SSD dostu ve hızlı ön kontrolü
  function setupNextTrackPreVerifier() {
    const audioEl = document.getElementById('audio-el') || document.querySelector('audio');
    if (!audioEl) return;

    let checked8s = false;
    audioEl.addEventListener('play', () => {
      checked8s = false;
    });

    audioEl.addEventListener('timeupdate', () => {
      if (!audioEl.duration || audioEl.duration <= 8) return;
      const timeLeft = audioEl.duration - audioEl.currentTime;
      if (timeLeft <= 8.0 && !checked8s) {
        checked8s = true;
        if (typeof window !== 'undefined' && window.__neptuneVerifyNextTrackFastSSD) {
          window.__neptuneVerifyNextTrackFastSSD();
        }
      } else if (timeLeft > 8.0 && checked8s) {
        checked8s = false;
      }
    });
  }

  if (typeof document !== 'undefined') {
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', initSmartAudioEngine);
    } else {
      initSmartAudioEngine();
    }
  }

  if (typeof module !== 'undefined' && module.exports) {
    module.exports = { balancedShuffle, fadeAudioNode, isPluginSilenceTrimmerActive };
  }
})();

