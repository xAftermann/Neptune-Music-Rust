(() => {
  const tx = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const esc = (v) => String(v ?? '').replace(/[<>&"]/g, (c) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;' }[c]));
  const timer = setInterval(async () => {
    const grid = document.querySelector('#view-beta-center .beta-grid');
    if (!grid || document.getElementById('watched-folder-card')) return;
    clearInterval(timer);
    const card = document.createElement('div');
    card.id = 'watched-folder-card';
    card.className = 'beta-card';
    card.innerHTML = `<h3 data-i18n="watch.title">${esc(tx('watch.title'))}</h3><p data-i18n="watch.hint">${esc(tx('watch.hint'))}</p><div class="beta-actions"><button class="folder-btn" data-action="choose" data-i18n="watch.choose">${esc(tx('watch.choose'))}</button><button class="folder-btn" data-action="stop" data-i18n="watch.stop">${esc(tx('watch.stop'))}</button></div><div class="beta-output" data-status></div>`;
    grid.appendChild(card);
    const status = card.querySelector('[data-status]');
    const refresh = async () => { status.textContent = (await window.neptune.getWatchedFolder()) || tx('watch.none'); };
    card.addEventListener('click', async (event) => {
      const action = event.target?.dataset?.action;
      if (!action) return;
      try {
        if (action === 'choose') await window.neptune.chooseWatchedFolder();
        if (action === 'stop') await window.neptune.stopWatchedFolder();
        await refresh();
      } catch (error) { status.textContent = error?.message || String(error); }
    });
    window.addEventListener('neptune:language-changed', () => { refresh().catch(() => {}); });
    await refresh().catch((error) => { status.textContent = error?.message || String(error); });
  }, 500);
})();
