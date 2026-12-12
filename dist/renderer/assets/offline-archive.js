(() => {
  const tx = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const esc = (v) => String(v ?? '').replace(/[<>&"]/g, (c) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;' }[c]));
  const timer = setInterval(() => {
    const grid = document.querySelector('#view-beta-center .beta-grid');
    if (!grid || document.getElementById('offline-archive-card')) return;
    clearInterval(timer);
    const card = document.createElement('div'); card.id = 'offline-archive-card'; card.className = 'beta-card';
    card.innerHTML = `<h3 data-i18n="offline.title">${esc(tx('offline.title'))}</h3><p data-i18n="offline.hint">${esc(tx('offline.hint'))}</p><select data-list></select><button class="folder-btn" data-pin data-i18n="offline.pin">${esc(tx('offline.pin'))}</button><div><label><span data-i18n="offline.cap">${esc(tx('offline.cap'))}</span> <input data-cap type="number" min="1" max="500" step="1" style="width:75px"></label></div><label><input type="checkbox" data-auto> <span data-i18n="offline.auto">${esc(tx('offline.auto'))}</span></label><div class="beta-actions"><button class="folder-btn" data-save data-i18n="offline.save">${esc(tx('offline.save'))}</button><button class="folder-btn" data-repair data-i18n="offline.repair">${esc(tx('offline.repair'))}</button><button class="folder-btn" data-refresh data-i18n="offline.refresh">${esc(tx('offline.refresh'))}</button></div><div class="beta-output" data-status></div>`;
    grid.appendChild(card);
    const select = card.querySelector('[data-list]');
    select.setAttribute('aria-label', tx('offline.selectAria'));
    select.setAttribute('data-i18n-aria', 'offline.selectAria');
    const output = card.querySelector('[data-status]');
    let state = null;
    async function refresh() {
      const [playlists, current] = await Promise.all([window.neptune.getPlaylists(), window.neptune.getOfflineArchiveStatus()]);
      state = current;
      const previous = select.value;
      select.replaceChildren(...playlists.map((playlist) => {
        const option = document.createElement('option'); option.value = playlist.id;
        option.textContent = `${current.pinnedIds.includes(playlist.id) ? tx('offline.pinnedTag') + ' ' : ''}${playlist.name}`; return option;
      }));
      if (playlists.some((playlist) => playlist.id === previous)) select.value = previous;
      card.querySelector('[data-cap]').value = current.capGb;
      card.querySelector('[data-auto]').checked = current.autoRepair;
      output.textContent = `${tx('offline.usage', { used: (current.usedBytes / 1024 ** 3).toFixed(2), cap: current.capGb })}\n${tx('offline.counts', { pinned: current.pinnedIds.length, missing: current.missing.length })}`;
      for (const track of current.missing.slice(0, 30)) output.append(document.createTextNode(`\n• ${track.artist} — ${track.title}${track.source === 'local' ? ' ' + tx('offline.reimport') : ''}`));
    }
    card.querySelector('[data-pin]').onclick = async () => {
      if (!select.value) return;
      try { await window.neptune.setOfflinePlaylistPinned(select.value, !state.pinnedIds.includes(select.value)); await refresh(); }
      catch (error) { output.textContent = error?.message || String(error); }
    };
    card.querySelector('[data-save]').onclick = async () => {
      try { await window.neptune.setOfflineArchiveOptions({ capGb: Number(card.querySelector('[data-cap]').value), autoRepair: card.querySelector('[data-auto]').checked }); await refresh(); }
      catch (error) { output.textContent = error?.message || String(error); }
    };
    card.querySelector('[data-repair]').onclick = async () => {
      output.textContent = tx('offline.repairing');
      try { await window.neptune.repairOfflineArchive(); await refresh(); }
      catch (error) { output.textContent = error?.message || String(error); }
    };
    card.querySelector('[data-refresh]').onclick = () => refresh().catch((error) => { output.textContent = error?.message || String(error); });
    refresh().catch((error) => { output.textContent = error?.message || String(error); });
    window.addEventListener('neptune:language-changed', () => { refresh().catch(() => {}); });
  }, 500);
})();
