(() => {
  let info = null;
  let lines = [];
  let translated = [];
  let time = 0;
  let offsetMs = 0;
  let settings = {};
  let loadSequence = 0;
  const song = document.getElementById('song');
  const current = document.getElementById('current');
  const translation = document.getElementById('translation');
  const next = document.getElementById('next');

  function draw() {
    if (!info || !lines.length) return;
    const effectiveMs = Math.max(0, time * 1000 + offsetMs);
    let index = -1;
    for (let i = 0; i < lines.length; i += 1) {
      if ((lines[i].startMs || 0) <= effectiveMs) index = i;
      else break;
    }
    index = Math.max(0, index);
    song.textContent = `${info.title || ''} — ${info.artist || ''}`;
    const nextText = lines[index]?.text || '♪';
    const nextTranslation = settings.lyricsOverlayTranslate !== false ? (translated[index] || '') : '';
    if (current.textContent !== nextText || translation.textContent !== nextTranslation) {
      current.classList.add('is-changing');
      translation.classList.add('is-changing');
      setTimeout(() => {
        current.textContent = nextText;
        translation.textContent = nextTranslation;
        requestAnimationFrame(() => { current.classList.remove('is-changing'); translation.classList.remove('is-changing'); });
      }, 90);
    }
    next.textContent = lines[index + 1]?.text || '';
  }

  async function load(value) {
    if (!value) return;
    const sequence = ++loadSequence;
    info = value;
    time = value.currentTime || time;
    offsetMs = 0;
    song.textContent = `${value.title || ''} — ${value.artist || ''}`;
    current.textContent = 'Sözler hazırlanıyor…';
    if (value.id && window.neptune?.getLyricsOffset) {
      try {
        const saved = await window.neptune.getLyricsOffset(value.id);
        if (sequence !== loadSequence) return;
        if (typeof saved === 'number' && Number.isFinite(saved)) offsetMs = saved;
      } catch {}
    }
    lines = await window.neptune.getLyrics(value.title, value.artist, value.duration || null) || [];
    if (sequence !== loadSequence) return;
    if (!lines.length && settings.liveLyricsTranscription && value.filePath) {
      lines = await window.neptune.getOrTranscribeLyrics({ trackId: value.id, filePath: value.filePath, languageCode: settings.language || 'tr' }) || [];
      if (sequence !== loadSequence) return;
    }
    translated = [];
    if (settings.lyricsOverlayTranslate !== false && lines.length) {
      const result = await window.neptune.getOrTranslateLyrics({
        trackId: value.id,
        lines,
        provider: settings.lyricsOverlayTranslationProvider || 'local',
        sourceLang: settings.bilingualSourceLang || 'auto',
        targetLang: settings.bilingualTargetLang || 'auto'
      });
      if (sequence !== loadSequence) return;
      translated = result?.lines || [];
    }
    if (!lines.length) current.textContent = 'Söz bulunamadı';
    draw();
  }

  window.neptune.onMiniPlayerUpdate(load);
  window.neptune.onLyricsOverlayProgress((value) => { time = value || 0; draw(); });
  window.neptune.onLyricsPartial((payload) => {
    if (!info || payload?.trackId !== info.id || !Array.isArray(payload.lines)) return;
    lines = payload.lines;
    draw();
  });
  window.neptune.onLyricsTranslationPartial((payload) => {
    if (!info || payload?.trackId !== info.id || !Array.isArray(payload.lines)) return;
    translated = payload.lines.map((line) => line.translation || '');
    draw();
  });
  window.neptune.onLyricsOverlaySettings((value) => {
    const previous = `${settings.lyricsOverlayTranslate}:${settings.lyricsOverlayTranslationProvider}`;
    settings = value || {};
    document.documentElement.style.setProperty('--overlay-opacity', String((settings.lyricsOverlayOpacity ?? 35) / 100));
    const changed = previous !== `${settings.lyricsOverlayTranslate}:${settings.lyricsOverlayTranslationProvider}`;
    if (changed && info) load(info); else draw();
  });
  window.neptune.onLyricsOverlayClear(() => {
    loadSequence += 1;
    info = null;
    lines = [];
    translated = [];
    current.textContent = 'Neptune Music';
    translation.textContent = '';
    next.textContent = '';
    song.textContent = '';
  });
})();
