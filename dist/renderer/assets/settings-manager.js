// Neptune Music - Ayarlar Arama ve Kategori Yöneticisi
(function () {
  'use strict';

  function normalizeText(text) {
    if (!text || typeof text !== 'string') return '';
    return text
      .toLowerCase()
      .replace(/[ıİ]/g, 'i')
      .replace(/[ğĞ]/g, 'g')
      .replace(/[üÜ]/g, 'u')
      .replace(/[şŞ]/g, 's')
      .replace(/[öÖ]/g, 'o')
      .replace(/[çÇ]/g, 'c')
      .trim();
  }

  function initSettingsManager() {
    const viewSettings = document.getElementById('view-settings');
    if (!viewSettings) return;

    const searchInput = document.getElementById('settings-search-input');
    const searchClearBtn = document.getElementById('settings-search-clear-btn');
    const searchSummary = document.getElementById('settings-search-summary');
    const searchSummaryText = document.getElementById('settings-search-summary-text');
    const emptyState = document.getElementById('settings-empty-results');
    const emptyResetBtn = document.getElementById('settings-empty-reset-btn');
    const categoryButtons = document.querySelectorAll('.settings-cat-btn');

    let currentCategory = 'all';
    let searchQuery = '';

    // Cache all settings panels and precompute searchable text
    const panels = Array.from(viewSettings.querySelectorAll('.settings-panel'));
    const panelData = panels.map((panel) => {
      const category = panel.getAttribute('data-category') || 'system';
      const titleEl = panel.querySelector('h3');
      const title = titleEl ? titleEl.textContent : '';
      const text = panel.textContent || '';
      const keywords = panel.getAttribute('data-keywords') || '';
      const searchBlob = normalizeText(`${title} ${text} ${keywords}`);

      return {
        element: panel,
        category,
        title,
        searchBlob
      };
    });

    function updateCounts() {
      const counts = { all: 0, audio: 0, appearance: 0, discord: 0, ai: 0, system: 0 };
      panelData.forEach((p) => {
        counts.all++;
        if (counts[p.category] !== undefined) {
          counts[p.category]++;
        }
      });

      Object.entries(counts).forEach(([cat, count]) => {
        const countBadge = document.getElementById(`count-${cat}`);
        if (countBadge) countBadge.textContent = String(count);
      });
    }

    function applyFilter() {
      const query = normalizeText(searchQuery);
      let visibleCount = 0;

      panelData.forEach(({ element, category, searchBlob }) => {
        const matchesCategory = currentCategory === 'all' || category === currentCategory;
        const matchesSearch = !query || searchBlob.includes(query);

        if (matchesCategory && matchesSearch) {
          element.classList.remove('settings-panel-hidden');
          visibleCount++;
        } else {
          element.classList.add('settings-panel-hidden');
        }
      });

      // Update clear button
      if (searchClearBtn) {
        searchClearBtn.hidden = !searchQuery;
      }

      // Update summary and empty state
      if (query) {
        if (searchSummary && searchSummaryText) {
          searchSummary.hidden = false;
          searchSummaryText.textContent = typeof window.__neptuneT === 'function'
            ? window.__neptuneT('settings.searchSummary', { count: visibleCount, query: searchQuery })
            : `${visibleCount} ayar bulundu (arama: "${searchQuery}")`;
        }
      } else {
        if (searchSummary) searchSummary.hidden = true;
      }

      if (emptyState) {
        emptyState.hidden = visibleCount > 0;
      }
    }

    window.addEventListener('neptune:language-changed', () => {
      panelData.forEach((p) => {
        const titleEl = p.element.querySelector('h3');
        p.title = titleEl ? titleEl.textContent : '';
        const text = p.element.textContent || '';
        const keywords = p.element.getAttribute('data-keywords') || '';
        p.searchBlob = normalizeText(`${p.title} ${text} ${keywords}`);
      });
      applyFilter();
    });

    // Category button events
    categoryButtons.forEach((btn) => {
      btn.addEventListener('click', () => {
        categoryButtons.forEach((b) => b.classList.remove('active'));
        btn.classList.add('active');
        currentCategory = btn.getAttribute('data-category') || 'all';
        applyFilter();
      });
    });

    // Search input events
    if (searchInput) {
      searchInput.addEventListener('input', (e) => {
        searchQuery = e.target.value;
        applyFilter();
      });

      searchInput.addEventListener('keydown', (e) => {
        if (e.key === 'Escape') {
          searchInput.value = '';
          searchQuery = '';
          applyFilter();
        }
      });
    }

    // Search clear event
    if (searchClearBtn) {
      searchClearBtn.addEventListener('click', () => {
        if (searchInput) {
          searchInput.value = '';
          searchInput.focus();
        }
        searchQuery = '';
        applyFilter();
      });
    }

    // Reset button in empty state
    if (emptyResetBtn) {
      emptyResetBtn.addEventListener('click', () => {
        if (searchInput) searchInput.value = '';
        searchQuery = '';
        currentCategory = 'all';
        categoryButtons.forEach((b) => {
          b.classList.toggle('active', b.getAttribute('data-category') === 'all');
        });
        applyFilter();
      });
    }

    // Global keyboard listener for search within settings
    document.addEventListener('keydown', (e) => {
      if ((e.ctrlKey && e.key.toLowerCase() === 'f') || (e.key === '/' && document.activeElement.tagName !== 'INPUT' && document.activeElement.tagName !== 'TEXTAREA')) {
        const isSettingsActive = !viewSettings.hidden;
        if (isSettingsActive && searchInput) {
          e.preventDefault();
          searchInput.focus();
          searchInput.select();
        }
      }
    });

    // Stem Splitter toggle listener
    const stemToggle = document.getElementById('ai-stem-splitter-toggle');
    if (stemToggle && window.neptune?.getSettings) {
      window.neptune.getSettings().then((s) => {
        stemToggle.checked = Boolean(s.aiStemSplitterEnabled);
      }).catch(() => {});
      stemToggle.addEventListener('change', () => {
        if (window.neptune?.setSettings) {
          window.neptune.setSettings({ aiStemSplitterEnabled: stemToggle.checked });
        }
      });
    }

    updateCounts();
    applyFilter();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initSettingsManager);
  } else {
    initSettingsManager();
  }
})();
