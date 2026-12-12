(() => {
  const grid = document.getElementById('history-grid');
  if (!grid) return;
  const menu = document.createElement('div');
  menu.className = 'history-actions-menu';
  menu.hidden = true;
  document.body.appendChild(menu);
  let selectedTrack = null;
  const tH = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const close = () => { menu.hidden = true; selectedTrack = null; };
  const button = (label, action) => {
    const item = document.createElement('button');
    item.type = 'button';
    item.textContent = label;
    item.addEventListener('click', async () => { await action(); close(); });
    menu.appendChild(item);
  };
  const open = async (card, x, y) => {
    const entries = await window.neptune.getHistory();
    const index = Array.from(grid.children).indexOf(card);
    selectedTrack = entries[index]?.track;
    if (!selectedTrack) return;
    menu.replaceChildren();
    const track = selectedTrack;
    button(tH('history.remove'), async () => {
      await window.neptune.removeHistoryEntry(track.id);
      card.remove();
      if (!grid.children.length) document.getElementById('history-section').hidden = true;
    });
    const heading = document.createElement('div');
    heading.className = 'history-actions-heading';
    heading.textContent = tH('history.addToPlaylist');
    menu.appendChild(heading);
    const lists = await window.neptune.getPlaylists();
    if (!lists.length) {
      const empty = document.createElement('div');
      empty.className = 'history-actions-empty';
      empty.textContent = tH('history.noPlaylists');
      menu.appendChild(empty);
    }
    for (const playlist of lists) button(playlist.name, async () => {
      await window.neptune.addTrackToPlaylist(playlist.id, track);
      window.dispatchEvent(new CustomEvent('neptune:playlists-refresh', { detail: { playlistId: playlist.id, track } }));
      document.dispatchEvent(new CustomEvent('neptune:history-playlist-added', { detail: playlist.name }));
    });
    menu.hidden = false;
    menu.style.left = `${Math.max(8, Math.min(x, innerWidth - menu.offsetWidth - 8))}px`;
    menu.style.top = `${Math.max(8, Math.min(y, innerHeight - menu.offsetHeight - 8))}px`;
  };
  grid.addEventListener('contextmenu', (event) => {
    const card = event.target.closest('.track-card');
    if (!card) return;
    event.preventDefault();
    open(card, event.clientX, event.clientY).catch(() => close());
  });
  document.addEventListener('click', (event) => { if (!menu.contains(event.target)) close(); });
  document.addEventListener('keydown', (event) => { if (event.key === 'Escape') close(); });
  document.addEventListener('neptune:history-playlist-added', (event) => {
    const toast = document.createElement('div');
    toast.className = 'history-actions-toast';
    toast.textContent = tH('history.added', { name: event.detail });
    document.body.appendChild(toast);
    setTimeout(() => toast.remove(), 2200);
  });
})();
