(() => {
  const grid = document.getElementById('reco-grid');
  if (!grid) return;
  const enhance = () => {
    for (const card of grid.querySelectorAll('.track-card:not([data-feedback-ready])')) {
      card.dataset.feedbackReady = '1';
      const actions = card.querySelector('.card-actions');
      const title = card.querySelector('.t-title')?.textContent?.trim();
      const artist = card.querySelector('.t-artist')?.textContent?.trim();
      if (!actions || !title || !artist) continue;

      const subRow = document.createElement('div');
      subRow.className = 'reco-feedback-row';

      for (const [action, label, hint] of [
        ['block', 'ui.recoBlock', 'ui.recoBlockTitle'],
        ['reduceArtist', 'ui.recoReduce', 'ui.recoReduceTitle']
      ]) {
        const button = document.createElement('button');
        button.type = 'button';
        button.setAttribute('data-i18n', label);
        button.setAttribute('data-i18n-title', hint);
        button.textContent = window.__neptuneT ? window.__neptuneT(label) : label;
        button.className = 'folder-btn reco-feedback-btn';
        button.title = window.__neptuneT ? window.__neptuneT(hint) : hint;
        button.addEventListener('click', async (event) => {
          event.stopPropagation();
          button.disabled = true;
          try {
            await window.neptune.setRecommendationFeedback(action, title, artist);
            card.remove();
          } catch (error) {
            button.disabled = false;
            button.title = error.message;
          }
        });
        subRow.appendChild(button);
      }

      actions.appendChild(subRow);
    }
  };
  new MutationObserver(enhance).observe(grid, { childList: true });
  enhance();
})();
