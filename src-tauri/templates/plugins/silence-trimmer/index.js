if (typeof window !== 'undefined') window.__neptuneSilenceTrimmerActive = true;
const audio = document.getElementById('audio-el') || document.querySelector('audio');
let pill = document.getElementById('xaeonn-trim-pill');
if (!pill) {
  pill = document.createElement('span');
  pill.id = 'xaeonn-trim-pill';
  pill.textContent = 'Auto-Trim';
  pill.title = 'Ayarları açmak için tıklayın';
  const host = document.querySelector('.player-toggles') || document.querySelector('.player-bar');
  if (host) context.mountUI(host, pill);
}

let cfg = (typeof context.getSettings === 'function') ? context.getSettings() : {};
let skipIntro = cfg.skipIntro !== false;
let trimOutro = cfg.trimOutro !== false;
let thresholdMode = cfg.threshold || 'normal';
let maxIntroSkip = Number(cfg.maxIntroSkip) || 15;
let outroWaitSec = Number(cfg.outroSilenceWait) || 2.0;

if (typeof context.onSettingsChange === 'function') {
  context.onSettingsChange((updated) => {
    cfg = updated || {};
    skipIntro = cfg.skipIntro !== false;
    trimOutro = cfg.trimOutro !== false;
    thresholdMode = cfg.threshold || 'normal';
    maxIntroSkip = Number(cfg.maxIntroSkip) || 15;
    outroWaitSec = Number(cfg.outroSilenceWait) || 2.0;
  });
}

if (pill) {
  pill.onclick = () => {
    if (typeof context.openSettings === 'function') {
      context.openSettings();
    } else {
      const openBtn = document.querySelector('.plugin-settings-btn[data-plugin-id="silence-trimmer"]');
      if (openBtn) openBtn.click();
    }
  };
}

let introDone = false;
let seekLock = false;
let seekCooldownTimer = null;
let consecutiveSilenceSec = 0;
let lastCheckTime = Date.now();
let lastTrackSrc = audio ? (audio.currentSrc || audio.src) : '';
let freqBuf = null;
let timeBuf = null;

function setPill(text, active) {
  if (!pill) return;
  pill.textContent = text;
  if (active) pill.classList.add('trimming');
  else pill.classList.remove('trimming');
}

function resetState() {
  introDone = false;
  seekLock = false;
  consecutiveSilenceSec = 0;
  lastCheckTime = Date.now();
  if (seekCooldownTimer) {
    clearTimeout(seekCooldownTimer);
    seekCooldownTimer = null;
  }
  setPill('Auto-Trim', false);
}

function getEnergyThreshold() {
  if (thresholdMode === 'high') return 0.7;
  if (thresholdMode === 'low') return 3.2;
  return 1.6;
}

function sampleEnergy() {
  const nodes = (typeof context.getAudioNodes === 'function') ? context.getAudioNodes() : window.__neptuneAudioNodes;
  const analyser = nodes && nodes.analyser;
  const ctx = (typeof context.getAudioContext === 'function') ? context.getAudioContext() : window.__neptuneAudioCtx;

  if (ctx && ctx.state === 'suspended') {
    ctx.resume().catch(() => {});
  }

  if (!analyser) return 999;

  if (!freqBuf || freqBuf.length !== analyser.frequencyBinCount) {
    freqBuf = new Uint8Array(analyser.frequencyBinCount);
  }
  analyser.getByteFrequencyData(freqBuf);

  let freqSum = 0;
  let activeBins = 0;
  for (let i = 0; i < freqBuf.length; i++) {
    const val = freqBuf[i];
    freqSum += val;
    if (val > 4) activeBins++;
  }
  const avgFreq = freqSum / freqBuf.length;

  if (!timeBuf || timeBuf.length !== analyser.fftSize) {
    timeBuf = new Uint8Array(analyser.fftSize);
  }
  analyser.getByteTimeDomainData(timeBuf);

  let maxPeak = 0;
  for (let i = 0; i < timeBuf.length; i++) {
    const dev = Math.abs(timeBuf[i] - 128);
    if (dev > maxPeak) maxPeak = dev;
  }

  if (avgFreq < 0.25 && maxPeak < 3 && activeBins === 0) return 0;
  return (avgFreq * 0.75) + (maxPeak * 0.25);
}

function checkAudio() {
  const el = document.getElementById('audio-el') || audio;
  if (!el || el.paused || el.seeking || seekLock || el.readyState < 2) {
    lastCheckTime = Date.now();
    return;
  }

  const curSrc = el.currentSrc || el.src;
  if (curSrc !== lastTrackSrc) {
    lastTrackSrc = curSrc;
    resetState();
  }

  const now = Date.now();
  const delta = Math.max(0.01, (now - lastCheckTime) / 1000);
  lastCheckTime = now;

  const dur = el.duration;
  const cur = el.currentTime;
  if (!Number.isFinite(dur) || dur < 8) return;

  // Enerji, ses seviyesi uygulandıktan sonra ölçülür. Ses kapalı ya da çok kısıkken her şey
  // sessiz görünür: şarkı başı 15 saniyeye kadar atlanır, sonu kesilip sonraki şarkıya geçilirdi.
  if (el.muted || el.volume < 0.05) {
    introDone = true;
    consecutiveSilenceSec = 0;
    return;
  }

  const energy = sampleEnergy();
  const threshold = getEnergyThreshold();
  const isSilent = energy < threshold;

  if (skipIntro && !introDone && cur < Math.min(maxIntroSkip, dur * 0.35)) {
    if (isSilent) {
      seekLock = true;
      const targetTime = Math.min(cur + 0.85, dur * 0.35);
      el.currentTime = targetTime;
      setPill('Boşluk Atlandı (+' + targetTime.toFixed(1) + 's)', true);

      seekCooldownTimer = setTimeout(() => {
        seekLock = false;
        seekCooldownTimer = null;
      }, 160);
      return;
    } else {
      introDone = true;
      setPill('Auto-Trim', true);
      setTimeout(() => setPill('Auto-Trim', false), 1200);
    }
  } else {
    introDone = true;
  }

  const remaining = dur - cur;
  if (trimOutro && remaining <= 20 && remaining > 0.4) {
    if (isSilent) {
      consecutiveSilenceSec += delta;
      if (consecutiveSilenceSec >= outroWaitSec) {
        consecutiveSilenceSec = 0;
        setPill('Sondaki Boşluk Kesildi', true);
        const nextBtn = document.getElementById('next-btn');
        if (nextBtn) nextBtn.click();
        else el.currentTime = dur;
      }
    } else {
      consecutiveSilenceSec = 0;
    }
  } else {
    consecutiveSilenceSec = 0;
  }
}

const intervalTimer = setInterval(checkAudio, 90);

context.on('track:start', () => {
  resetState();
});

context.onDeactivate(() => {
  clearInterval(intervalTimer);
  if (seekCooldownTimer) clearTimeout(seekCooldownTimer);
  if (pill && pill.parentNode) pill.remove();
  if (typeof window !== 'undefined') window.__neptuneSilenceTrimmerActive = false;
});
