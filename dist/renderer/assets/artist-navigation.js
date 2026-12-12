(() => {
  const search = document.getElementById('search-input');
  const home = document.querySelector('.nav-item[data-view="home"]');
  if (!search || !home) return;

  document.addEventListener('click', (event) => {
    const artist = event.target.closest('.track-card .t-artist');
    if (!artist) return;
    const name = artist.textContent.trim();
    if (!name || name === '—') return;
    event.preventDefault();
    event.stopImmediatePropagation();
    home.click();
    search.value = name;
    search.dispatchEvent(new Event('input', { bubbles: true }));
    search.focus();
  }, true);
})();
