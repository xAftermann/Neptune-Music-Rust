(() => {
  if (!window.neptune?.onAppError) return;
  const nav = document.querySelector('.sidebar .nav');
  const main = document.querySelector('.main');
  if (!nav || !main) return;

  const button = document.createElement('button');
  button.id = 'nav-errors';
  button.className = 'nav-item';
  button.hidden = true;
  button.style.setProperty('display', 'none', 'important');
  button.innerHTML = '<svg class="nav-icon" viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><line x1="12" y1="8" x2="12" y2="12"/><line x1="12" y1="16" x2="12.01" y2="16"/></svg><span class="nav-error-label">Hata Bildirimi</span>';
  nav.appendChild(button);

  const view = document.createElement('section');
  view.id = 'view-errors';
  view.className = 'content';
  view.hidden = true;
  view.style.setProperty('display', 'none', 'important');
  view.innerHTML = '<div class="view-header"><h2>Bu Oturumdaki Hatalar</h2><button id="clear-session-errors" class="folder-btn">Temizle</button></div><p class="settings-hint">Program tamamen kapatılıp açıldığında otomatik sıfırlanır.</p><div id="session-error-list"></div>';
  main.appendChild(view);

  const dict = {
    tr: { nav: 'Hata Bildirimi', title: 'Bu Oturumdaki Hatalar', clear: 'Temizle', hint: 'Program tamamen kapatılıp açıldığında otomatik sıfırlanır.', details: 'Teknik ayrıntı', copy: 'Metni Kopyala', copied: 'Kopyalandı' },
    en: { nav: 'Error Reports', title: 'Session Errors', clear: 'Clear', hint: 'Automatically resets when the program is restarted.', details: 'Technical details', copy: 'Copy Text', copied: 'Copied' },
    hu: { nav: 'Hibajelentések', title: 'Munkamenet hibái', clear: 'Törlés', hint: 'A program újraindításakor automatikusan visszaáll.', details: 'Technikai részletek', copy: 'Szöveg másolása', copied: 'Másolva' },
    ru: { nav: 'Отчеты об ошибках', title: 'Ошибки сеанса', clear: 'Очистить', hint: 'Автоматически сбрасывается при перезапуске программы.', details: 'Технические подробности', copy: 'Копировать текст', copied: 'Скопировано' }
  };

  function getLang() {
    return document.documentElement.lang || 'tr';
  }

  function updateTexts() {
    const t = dict[getLang()] || dict.tr;
    const label = button.querySelector('.nav-error-label');
    if (label) label.textContent = t.nav;
    const h2 = view.querySelector('.view-header h2');
    if (h2) h2.textContent = t.title;
    const clr = view.querySelector('#clear-session-errors');
    if (clr) clr.textContent = t.clear;
    const hnt = view.querySelector('.settings-hint');
    if (hnt) hnt.textContent = t.hint;
  }

  function getLocalizedDetailsText() {
    const t = dict[getLang()] || dict.tr;
    return t.details;
  }

  try {
    const observer = new MutationObserver(updateTexts);
    observer.observe(document.documentElement, { attributes: true, attributeFilter: ['lang'] });
  } catch {}
  updateTexts();

  nav.addEventListener('click', (event) => {
    const clickedNav = event.target.closest('.nav-item');
    if (clickedNav && clickedNav.id !== 'nav-errors') {
      view.hidden = true;
      view.style.setProperty('display', 'none', 'important');
      button.classList.remove('active');
      document.querySelectorAll('.main > section.content').forEach((section) => {
        if (section.id !== 'view-errors') {
          section.style.removeProperty('display');
        }
      });
      const targetView = clickedNav.dataset.view;
      if (targetView) {
        const targetSection = document.getElementById(`view-${targetView}`);
        if (targetSection) {
          targetSection.hidden = false;
          targetSection.style.removeProperty('display');
        }
      }
    }
  });

  const list = view.querySelector('#session-error-list');
  const errors = [];

  function render() {
    const hasErrors = errors.length > 0;
    button.hidden = !hasErrors;
    if (!hasErrors) {
      button.style.setProperty('display', 'none', 'important');
      view.hidden = true;
      view.style.setProperty('display', 'none', 'important');
      if (button.classList.contains('active')) {
        button.classList.remove('active');
        const homeBtn = document.querySelector('.nav-item[data-view="home"]');
        if (homeBtn) homeBtn.click();
      }
    } else {
      button.style.removeProperty('display');
    }
    button.classList.toggle('error-pulse', hasErrors);
    list.innerHTML = '';
    for (const error of errors) {
      const card = document.createElement('div');
      card.className = 'error-card';
      const source = document.createElement('span');
      source.className = 'error-source';
      source.textContent = error.source;
      const time = document.createElement('span');
      time.className = 'error-time';
      time.textContent = new Date(error.time).toLocaleTimeString();
      const message = document.createElement('div');
      message.className = 'error-message';
      const friendly = window.neptune.describeError?.(error.source, error.message) || error.message;
      message.textContent = friendly;
      card.append(source, time, message);
      if (friendly !== error.message) {
        const details = document.createElement('details');
        const summary = document.createElement('summary');
        summary.textContent = getLocalizedDetailsText();
        const raw = document.createElement('pre');
        raw.textContent = error.message;
        details.append(summary, raw);
        card.appendChild(details);
      }
      const copyBtn = document.createElement('button');
      copyBtn.className = 'error-copy-btn';
      const t = dict[getLang()] || dict.tr;
      copyBtn.textContent = t.copy;
      copyBtn.addEventListener('click', (ev) => {
        ev.stopPropagation();
        const fullMsg = `[${error.source}] ${error.message}`;
        navigator.clipboard.writeText(fullMsg).then(() => {
          copyBtn.textContent = t.copied;
          setTimeout(() => { copyBtn.textContent = t.copy; }, 2000);
        }).catch(() => {});
      });
      card.appendChild(copyBtn);
      list.appendChild(card);
    }
  }

  function add(error) {
    if (!errors.some((item) => item.id === error.id)) errors.unshift(error);
    render();
  }

  button.addEventListener('click', () => {
    if (errors.length === 0) return;
    document.querySelectorAll('.main > section.content').forEach((section) => {
      section.hidden = true;
      section.style.setProperty('display', 'none', 'important');
    });
    document.querySelectorAll('.sidebar .nav-item').forEach((item) => item.classList.remove('active'));
    view.hidden = false;
    view.style.removeProperty('display');
    button.classList.add('active');
    button.classList.remove('error-pulse');
  });

  view.querySelector('#clear-session-errors').addEventListener('click', async () => {
    await window.neptune.clearSessionErrors();
    errors.length = 0;
    render();
  });

  window.addEventListener('error', (event) => {
    if (event.target instanceof HTMLMediaElement) return;
    window.neptune.reportRendererError(event.error?.message || event.message);
  });

  window.addEventListener('unhandledrejection', (event) => {
    window.neptune.reportRendererError(event.reason?.message || event.reason);
  });

  window.neptune.onAppError(add);
  window.neptune.getSessionErrors().then((items) => {
    if (Array.isArray(items) && items.length > 0) {
      errors.push(...items);
    }
    render();
  });
})();
