(() => {
  const audio = document.getElementById('audio-el');
  if (!audio || !window.neptune?.onStreamDownloaded) return;

  window.neptune.onStreamDownloaded(({ tempId, track }) => {
    const current = window.__neptuneCurrentTrack;
    if (!track?.filePath || !current) return;
    if (current.id !== tempId && current.id !== track.id) return;

    const position = Number.isFinite(audio.currentTime) ? audio.currentTime : 0;
    const wasPlaying = !audio.paused;
    Object.assign(current, track, { streaming: false });
    window.__neptuneCurrentTrack = current;

    audio.removeAttribute('crossorigin');
    audio.src = window.neptune.toFileUrl(track.filePath);
    audio.load();
    audio.addEventListener('loadedmetadata', () => {
      if (position > 0 && Number.isFinite(audio.duration)) {
        audio.currentTime = Math.min(position, Math.max(0, audio.duration - 0.1));
      }
      if (wasPlaying) audio.play().catch(() => {});
    }, { once: true });
  });

  // 5A: Kesintisiz (gapless) gecis icin son 8 saniyede on tamponlama tetikleyicisi
  let prebufferTriggered = false;
  let prebufferAudioNode = null;
  audio.addEventListener('timeupdate', () => {
    if (!audio.duration || audio.duration < 20) return;
    if (audio.currentTime > audio.duration - 8) {
      if (!prebufferTriggered) {
        prebufferTriggered = true;
        if (typeof window.dispatchEvent === 'function' && typeof CustomEvent === 'function') {
          window.dispatchEvent(new CustomEvent('neptune:prebuffer-next', {
            detail: { currentTime: audio.currentTime, duration: audio.duration }
          }));
        }
      }
    } else {
      prebufferTriggered = false;
    }
  });

  if (typeof window.addEventListener === 'function') {
    window.addEventListener('neptune:prebuffer-next', () => {
      try {
        if (typeof window.__neptuneGetNextIndex !== 'function' || typeof window.__neptuneGetQueue !== 'function') return;
        const nextIdx = window.__neptuneGetNextIndex();
        const queue = window.__neptuneGetQueue();
        if (nextIdx === null || !queue || !queue[nextIdx]) return;
        const nextTrack = queue[nextIdx];
        if (nextTrack?.filePath && window.neptune?.toFileUrl) {
          if (!prebufferAudioNode && typeof document.createElement === 'function') {
            prebufferAudioNode = document.createElement('audio');
            prebufferAudioNode.preload = 'metadata';
          }
          if (prebufferAudioNode) prebufferAudioNode.src = window.neptune.toFileUrl(nextTrack.filePath);
        }
        if (nextTrack?.id && !nextTrack.waveform && window.neptune?.getWaveform) {
          window.neptune.getWaveform(nextTrack.id).catch(() => {});
        }
        if (nextTrack?.cover && typeof Image === 'function') {
          const img = new Image();
          img.src = nextTrack.cover;
        }
      } catch {}
    });
  }
})();
