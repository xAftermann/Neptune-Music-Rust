// Beta Merkezi: şarkı başlığı, sanatçı ve kapak düzenleyici.
(() => {
  const tx = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const esc = (v) => String(v ?? '').replace(/[<>&"]/g, (c) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;' }[c]));
  let adding = false;
  let timer = null;
  const add = async () => {
    const grid = document.querySelector('#view-beta-center .beta-grid');
    if (!grid || adding) return;
    if (document.getElementById('metadata-editor-card')) { clearInterval(timer); return; }
    // Önceden kitaplık yüklenirken ikinci bir zamanlayıcı turu aynı kartı iki kez ekleyebiliyordu.
    adding = true;
    const card = document.createElement('div');
    card.id = 'metadata-editor-card';
    card.className = 'beta-card';
    card.innerHTML = `<h3 data-i18n="meta.title">${esc(tx('meta.title'))}</h3><select id="meta-track" data-i18n-aria="meta.selectAria" aria-label="${esc(tx('meta.selectAria'))}"></select>`
      + `<input id="meta-title" data-i18n-placeholder="meta.titlePh" placeholder="${esc(tx('meta.titlePh'))}">`
      + `<input id="meta-artist" data-i18n-placeholder="meta.artistPh" placeholder="${esc(tx('meta.artistPh'))}">`
      + `<input id="meta-cover" data-i18n-placeholder="meta.coverPh" placeholder="${esc(tx('meta.coverPh'))}">`
      + `<div class="beta-actions"><button class="folder-btn" id="meta-load" data-i18n="meta.load">${esc(tx('meta.load'))}</button><button class="folder-btn" id="meta-save" data-i18n="meta.save">${esc(tx('meta.save'))}</button></div><div class="beta-output" id="meta-status"></div>`;
    grid.appendChild(card);
    const select = card.querySelector('#meta-track');
    const status = card.querySelector('#meta-status');
    const field = (id) => card.querySelector('#meta-' + id);
    let tracks = [];
    const fill = () => {
      const track = tracks.find((t) => t.id === select.value);
      field('title').value = track?.title || '';
      field('artist').value = track?.artist || '';
      field('cover').value = track?.cover || '';
      status.textContent = '';
    };
    const refresh = async () => {
      const previous = select.value;
      tracks = await window.neptune.getLibrary();
      select.replaceChildren(...tracks.map((track) => {
        const option = document.createElement('option');
        option.value = track.id;
        option.textContent = `${track.title} — ${track.artist}`;
        return option;
      }));
      if (tracks.some((t) => t.id === previous)) select.value = previous;
    };
    try {
      await refresh();
      fill();
    } catch (error) {
      status.textContent = error?.message || String(error);
    } finally {
      adding = false;
    }
    // Seçim değişince alanlar kendiliğinden dolar; "Yükle" düğmesi elle yenilemek için kalır.
    select.onchange = fill;
    field('load').onclick = fill;
    field('save').onclick = async () => {
      if (!select.value) return;
      const btn = field('save');
      btn.disabled = true;
      try {
        await window.neptune.updateTrackMetadata(select.value, { title: field('title').value, artist: field('artist').value, cover: field('cover').value });
        window.dispatchEvent(new CustomEvent('neptune:library-refresh'));
        window.dispatchEvent(new CustomEvent('neptune:playlists-refresh'));
        await refresh();
        status.textContent = tx('meta.saved');
      } catch (error) {
        status.textContent = error?.message || String(error);
      } finally {
        btn.disabled = false;
      }
    };
    window.neptune.onLibraryChanged?.(() => { refresh().catch(() => {}); });
  };
  timer = setInterval(add, 1000);
})();
