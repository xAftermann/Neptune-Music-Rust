(() => {
  const tQ = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const timer = setInterval(() => {
    const grid = document.querySelector('#view-beta-center .beta-grid');
    if (!grid || document.getElementById('quality-card')) return;
    clearInterval(timer);
    const card = document.createElement('div'); card.id = 'quality-card'; card.className = 'beta-card';
    card.innerHTML = `<h3 data-i18n="quality.title">${tQ('quality.title')}</h3><select data-track data-i18n-aria="quality.selectAria"></select><button class="folder-btn" data-inspect data-i18n="quality.inspect">${tQ('quality.inspect')}</button><div class="beta-output" data-result></div>`;
    grid.appendChild(card);
    const select = card.querySelector('[data-track]');
    select.setAttribute('aria-label', tQ('quality.selectAria'));
    const result = card.querySelector('[data-result]');
    async function refresh() {
      const current = select.value;
      const tracks = await window.neptune.getLibrary();
      select.replaceChildren(...tracks.map((track) => {
        const option = document.createElement('option'); option.value = track.id;
        option.textContent = `${track.artist} — ${track.title}`; return option;
      }));
      if (tracks.some((track) => track.id === current)) select.value = current;
    }
    card.querySelector('[data-inspect]').onclick = async () => {
      try {
        if (!select.value) { result.textContent = tQ('quality.noTracks'); return; }
        result.textContent = tQ('quality.inspecting');
        const info = await window.neptune.getTrackQualityInfo(select.value);
        result.textContent = `Codec: ${info.codec || tQ('quality.unknown')} · ${info.sampleRate || '?'} Hz · ${tQ('quality.kbps', { n: info.bitRateKbps || '?' })} · ${info.sampleFormat || tQ('quality.unknownFormat')}\n${info.explanation || ''}`;
      } catch (error) { result.textContent = error?.message || String(error); }
    };
    window.neptune.onLibraryChanged(refresh);
    refresh().catch((error) => { result.textContent = error.message; });
  }, 500);
})();
