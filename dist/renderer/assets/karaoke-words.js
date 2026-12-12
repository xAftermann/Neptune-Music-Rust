(() => {
  const audio = document.getElementById('audio-el');
  const current = document.getElementById('karaoke-line-current');
  if (!audio || !current) return;
  let lines = [];
  let loadVersion = 0;
  window.neptune.onMiniPlayerUpdate(async (track) => {
    const version = ++loadVersion;
    lines = [];
    if (!track?.id) return;
    try {
      const loaded = await window.neptune.getEditableLyrics(track.id);
      if (version === loadVersion) lines = Array.isArray(loaded) ? loaded : [];
    } catch { /* söz düzenlemesi yoksa normal karaoke görünümü kalır */ }
  });
  function render() {
    if (document.getElementById('karaoke-overlay')?.hidden || !lines.length) return;
    const now = typeof window.__neptuneGetEffectiveLyricsTimeMs === 'function'
      ? window.__neptuneGetEffectiveLyricsTimeMs()
      : audio.currentTime * 1000;
    let active = null;
    for (const line of lines) { if (line.startMs <= now) active = line; else break; }
    if (!active?.words?.length) return;
    const existing = current.dataset.wordLine;
    const key = `${active.startMs}:${active.text}`;
    if (existing !== key || current.textContent.trim() !== active.words.map((word) => word.text).join(' ').trim()) {
      current.replaceChildren(...active.words.flatMap((word, index) => {
        const span = document.createElement('span'); span.textContent = word.text;
        span.dataset.start = String(word.startMs); span.dataset.end = String(word.endMs);
        return index ? [document.createTextNode(' '), span] : [span];
      }));
      current.dataset.wordLine = key;
    }
    for (const span of current.querySelectorAll('span[data-start]')) {
      const start = Number(span.dataset.start); const end = Number(span.dataset.end);
      const progress = Math.max(0, Math.min(1, (now - start) / Math.max(1, end - start)));
      span.style.color = progress >= 1 ? '#42b8ff' : progress > 0 ? 'transparent' : '';
      span.style.backgroundImage = progress > 0 && progress < 1 ? `linear-gradient(90deg, #42b8ff ${progress * 100}%, #fff ${progress * 100}%)` : '';
      span.style.backgroundClip = progress > 0 && progress < 1 ? 'text' : '';
    }
  }
  audio.addEventListener('timeupdate', render);
  document.getElementById('karaoke-overlay')?.addEventListener('click', render);
})();
