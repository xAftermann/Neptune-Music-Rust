(() => {
  const input = document.getElementById('search-input');
  const topbar = document.getElementById('topbar');
  if (!input || !topbar || !window.neptune?.searchAll) return;
  const box = document.createElement('div');
  box.id = 'search-suggestions';
  box.hidden = true;
  topbar.appendChild(box);
  let timer = null;
  let busy = 0;
  let bypass = false;
  const history = () => { try { return JSON.parse(localStorage.getItem('neptune-search-history') || '[]'); } catch { return []; } };
  const remember = (q) => { const list = [q, ...history().filter((x) => x !== q)].slice(0, 8); localStorage.setItem('neptune-search-history', JSON.stringify(list)); };
  const esc = (v) => String(v || '').replace(/[&<>"']/g, (c) => ({ '&':'&amp;', '<':'&lt;', '>':'&gt;', '"':'&quot;', "'":'&#39;' }[c]));
  const hide = () => { box.hidden = true; box.innerHTML = ''; };

  const clean = (s) => String(s || '').toLowerCase().replace(/[\s\-_.:,;'"!?()]+/g, '').trim();

  const getLibraryTracks = () => {
    if (typeof window.__neptuneGetLibraryTracks === 'function') {
      return window.__neptuneGetLibraryTracks() || [];
    }
    return [];
  };

  const findTrackInLibrary = (title, artist) => {
    const list = getLibraryTracks();
    if (!list.length) return null;
    const qTitle = clean(title);
    const qArtist = clean(artist);
    return list.find((t) => {
      const tTitle = clean(t.title);
      const tArtist = clean(t.artist);
      return (tTitle === qTitle && (!qArtist || tArtist.includes(qArtist) || qArtist.includes(tArtist))) ||
             (tTitle.includes(qTitle) && tArtist.includes(qArtist));
    });
  };

  const navigateToTrack = (trackId, play = false) => {
    hide();
    if (typeof window.__neptuneNavigateToTrack === 'function') {
      window.__neptuneNavigateToTrack(trackId, play);
      return;
    }
    const nav = document.querySelector('.nav-item[data-view="library"]');
    if (nav) nav.click();
    if (input) {
      input.value = '';
      input.dispatchEvent(new Event('input', { bubbles: true }));
    }
    setTimeout(() => {
      const card = document.querySelector(`#track-grid .track-card[data-track-id="${trackId}"]`);
      if (card) {
        card.scrollIntoView({ behavior: 'smooth', block: 'center' });
        card.classList.remove('card-highlight-pulse');
        void card.offsetWidth;
        card.classList.add('card-highlight-pulse');
        setTimeout(() => card.classList.remove('card-highlight-pulse'), 3200);
        if (play) {
          card.querySelector('.card-play-overlay')?.click() || card.dispatchEvent(new MouseEvent('dblclick'));
        }
      }
    }, 100);
  };

  const playIconSvg = '<svg viewBox="0 0 24 24" width="12" height="12" fill="currentColor"><path d="M8 5v14l11-7z"/></svg>';
  const libraryIconSvg = '<svg viewBox="0 0 24 24" width="12" height="12" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M4 19.5A2.5 2.5 0 0 1 6.5 17H20"/><path d="M6.5 2H20v20H6.5A2.5 2.5 0 0 1 4 19.5v-15A2.5 2.5 0 0 1 6.5 2z"/></svg>';

  const tS = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const render = (query, result) => {
    const rows = [];
    if (result.local?.length) {
      rows.push(`<div class="search-group-title">${esc(tS('search.groupLibrary'))}</div>`);
      result.local.forEach((t) => {
        rows.push(`
          <div class="search-suggestion is-library-item" data-action="navigate" data-track-id="${esc(t.id)}" data-query="${esc(t.title)}" title="${esc(tS('search.showInLibrary'))}">
            <div class="search-suggestion-info">
              <span class="search-suggestion-title">${esc(t.title)}</span>
              <span class="search-suggestion-meta">${esc(t.artist)} · ${esc(tS('search.savedInLibrary'))}</span>
            </div>
            <div class="search-suggestion-actions">
              <span class="search-suggestion-badge">${libraryIconSvg} ${esc(tS('search.inLibraryBadge'))}</span>
              <button class="search-suggestion-play-btn" data-track-id="${esc(t.id)}" title="${esc(tS('search.playFromLibrary'))}">${playIconSvg}</button>
            </div>
          </div>
        `);
      });
    }

    if (result.lyrics?.length) {
      rows.push(`<div class="search-group-title">${esc(tS('search.groupLyrics'))}</div>`);
      result.lyrics.slice(0, 3).forEach((t) => {
        const title = t.title || tS('search.lyricsMatch');
        const artist = t.artist || '';
        const inLib = findTrackInLibrary(title, artist);
        if (inLib) {
          rows.push(`
            <div class="search-suggestion is-library-item" data-action="navigate" data-track-id="${esc(inLib.id)}" data-query="${esc(title)}" title="${esc(tS('search.foundInLyricsInLibrary'))}">
              <div class="search-suggestion-info">
                <span class="search-suggestion-title">${esc(title)}</span>
                <span class="search-suggestion-meta">${esc(artist)} · ${esc(tS('search.foundInLyrics'))} · ${esc(tS('search.savedInLibrary'))}</span>
              </div>
              <div class="search-suggestion-actions">
                <span class="search-suggestion-badge">${libraryIconSvg} ${esc(tS('search.inLibraryBadge'))}</span>
                <button class="search-suggestion-play-btn" data-track-id="${esc(inLib.id)}" title="${esc(tS('search.playFromLibrary'))}">${playIconSvg}</button>
              </div>
            </div>
          `);
        } else {
          rows.push(`
            <div class="search-suggestion is-online-item" data-action="search" data-query="${esc(title + ' ' + artist)}" title="${esc(tS('search.searchDiscover'))}">
              <div class="search-suggestion-info">
                <span class="search-suggestion-title">${esc(title)}</span>
                <span class="search-suggestion-meta">${esc(artist)} · ${esc(tS('search.foundInLyrics'))}</span>
              </div>
              <div class="search-suggestion-actions">
                <span class="search-suggestion-badge">${esc(tS('search.discoverBadge'))}</span>
              </div>
            </div>
          `);
        }
      });
    }

    const recent = history().filter((x) => x.toLocaleLowerCase('tr-TR').includes(query.toLocaleLowerCase('tr-TR'))).slice(0, 3);
    if (!rows.length && recent.length) {
      rows.push('<div class="search-group-title">Son aramalar</div>');
      recent.forEach((q) => {
        rows.push(`
          <div class="search-suggestion is-recent-item" data-action="search" data-query="${esc(q)}">
            <div class="search-suggestion-info">
              <span class="search-suggestion-title">⌕ ${esc(q)}</span>
            </div>
          </div>
        `);
      });
    }

    box.innerHTML = rows.join('');
    box.hidden = !rows.length;

    box.querySelectorAll('.search-suggestion').forEach((item) => {
      // Çal butonuna tıklandıysa
      item.querySelector('.search-suggestion-play-btn')?.addEventListener('click', (ev) => {
        ev.stopPropagation();
        const trackId = ev.currentTarget.dataset.trackId;
        if (trackId) {
          navigateToTrack(trackId, true);
        }
      });

      // Satırın herhangi bir yerine tıklandıysa
      item.addEventListener('click', () => {
        const action = item.dataset.action;
        const trackId = item.dataset.trackId;
        const q = item.dataset.query;

        if (action === 'navigate' && trackId) {
          remember(q);
          navigateToTrack(trackId, false);
        } else {
          input.value = q;
          remember(input.value);
          hide();
          bypass = true;
          input.dispatchEvent(new Event('input', { bubbles: true }));
          bypass = false;
        }
      });
    });
  };

  input.addEventListener('input', () => {
    if (bypass) return;
    const query = input.value.trim();
    clearTimeout(timer);
    if (query.length < 2) { hide(); return; }
    timer = setTimeout(async () => {
      const token = ++busy;
      const result = await window.neptune.searchAll(query).catch(() => null);
      if (token === busy && result) render(query, result);
    }, 260);
  }, true);

  input.addEventListener('keydown', (event) => {
    if (event.key === 'Enter' && input.value.trim()) { remember(input.value.trim()); hide(); }
    if (event.key === 'Escape') hide();
  }, true);

  document.addEventListener('click', (event) => { if (!topbar.contains(event.target)) hide(); });
})();
