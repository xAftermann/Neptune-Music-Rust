(() => {
  const listView = document.getElementById('playlist-list-view');
  if (!listView) return;
  const t = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const panel = document.createElement('div');
  panel.className = 'beta-card';
  panel.style.margin = '18px 0';
  panel.innerHTML = '<h3 data-i18n="playlistSync.title">Çalma Listesini Eşitle</h3><p data-i18n="playlistSync.hint">Yeni şarkılar eklenir. Uzak listeden kaldırılanlar ancak sen seçersen buradan kaldırılır; kütüphanedeki dosyalar korunur.</p><select data-list></select><div class="beta-actions"><input data-source type="url" aria-label="Spotify veya YouTube liste bağlantısı" data-i18n-aria="playlistSync.sourceAria" placeholder="Eski liste için kaynak bağlantısı" data-i18n-placeholder="playlistSync.placeholder"><button class="folder-btn" data-link data-i18n="playlistSync.linkBtn">Kaynağı Bağla</button></div><button class="folder-btn" data-preview data-i18n="playlistSync.previewBtn">Değişiklikleri Göster</button><div data-results></div>';
  listView.appendChild(panel);
  if (typeof window.__neptuneApplyTranslations === 'function') window.__neptuneApplyTranslations();
  const select = panel.querySelector('[data-list]');
  select.setAttribute('aria-label', t('playlistSync.selectAria')); select.setAttribute('data-i18n-aria', 'playlistSync.selectAria');
  const output = panel.querySelector('[data-results]');
  let preview = null;
  async function refresh() {
    const playlists = await window.neptune.getPlaylists();
    const previous = select.value;
    select.replaceChildren(...playlists.map((item) => {
      const option = document.createElement('option'); option.value = item.id; option.textContent = `${item.importSource ? '↻ ' : ''}${item.name}`; return option;
    }));
    if (playlists.some((item) => item.id === previous)) select.value = previous;
  }
  document.querySelector('.nav-item[data-view="playlists"]')?.addEventListener('click', refresh);
  panel.querySelector('[data-link]').addEventListener('click', async () => {
    try {
      if (!select.value) throw new Error(t('playlistSync.pickFirst'));
      await window.neptune.linkPlaylistSource(select.value, panel.querySelector('[data-source]').value);
      await refresh(); output.textContent = t('playlistSync.linked');
    } catch (error) { output.textContent = error.message; }
  });
  panel.querySelector('[data-preview]').addEventListener('click', async () => {
    output.textContent = t('playlistSync.comparing'); preview = null;
    try {
      await refresh();
      if (!select.value) { output.textContent = t('playlistSync.noImported'); return; }
      preview = await window.neptune.previewPlaylistSync(select.value);
      output.replaceChildren();
      const summary = document.createElement('p');
      summary.textContent = t('playlistSync.summary', { added: preview.added.length, removed: preview.removed.length, same: preview.unchanged });
      output.appendChild(summary);
      for (const track of preview.added) {
        const row = document.createElement('div'); row.textContent = `+ ${track.artist} — ${track.title}`; output.appendChild(row);
      }
      for (const track of preview.removed) {
        const label = document.createElement('label'); label.style.display = 'block';
        const input = document.createElement('input'); input.type = 'checkbox'; input.value = track.id; input.dataset.remove = '1';
        label.append(input, ' ' + t('playlistSync.removeFrom', { name: `${track.artist} — ${track.title}` })); output.appendChild(label);
      }
      const apply = document.createElement('button'); apply.className = 'folder-btn'; apply.textContent = t('playlistSync.apply');
      apply.onclick = async () => {
        apply.disabled = true; apply.textContent = t('playlistSync.syncing');
        try {
          const removeIds = [...output.querySelectorAll('input[data-remove]:checked')].map((input) => input.value);
          await window.neptune.applyPlaylistSync(preview.id, removeIds);
          document.querySelector('.nav-item[data-view="playlists"]')?.click();
          output.textContent = t('playlistSync.done');
        } catch (error) { apply.disabled = false; apply.textContent = t('playlistSync.retry'); output.prepend(document.createTextNode(`${error.message}\n`)); }
      };
      output.appendChild(apply);
    } catch (error) { output.textContent = error.message; }
  });
  refresh().catch(() => {});
})();
