(() => {
  'use strict';

  const stealthBtn = document.getElementById('obs-stealth-btn');
  const modal = document.getElementById('obs-guard-modal');
  const modalTitle = document.getElementById('obs-guard-modal-title');
  const modalDesc = document.getElementById('obs-guard-modal-desc');
  const btnShow = document.getElementById('obs-guard-show-btn');
  const btnHide = document.getElementById('obs-guard-hide-btn');

  if (!stealthBtn) return;

  const I18N = {
    tr: {
      toggleTitle: 'Video Kaydından Gizle (OBS Koruması)',
      toggleActiveTitle: 'Videodan Gizlendi (OBS Koruması: Açık - Görünür yapmak için tıkla)',
      promptTitle: 'Video Kayıt Aracı Algılandı',
      promptMessage: '{recorder} çalışıyor. Videoda gözükelim mi?',
      btnShow: 'Evet, Gözüksün',
      btnHide: 'Hayır, Gizle',
      toastHidden: 'OBS / Video kaydı gizleme modu etkinleştirildi. Uygulama kayıtta görünmeyecek.',
      toastVisible: 'OBS / Video kaydı gizleme modu kapatıldı. Uygulama videoda tekrar görünür.'
    },
    en: {
      toggleTitle: 'Hide from Video Recording (OBS Protection)',
      toggleActiveTitle: 'Hidden from Video (OBS Protection: Active - Click to show)',
      promptTitle: 'Video Recording Tool Detected',
      promptMessage: '{recorder} is running. Should we be visible in the video?',
      btnShow: 'Yes, Show in Video',
      btnHide: 'No, Hide from Video',
      toastHidden: 'OBS / Video recording stealth mode enabled. The app will not appear in recordings.',
      toastVisible: 'OBS / Video recording stealth mode disabled. The app is visible in recordings again.'
    },
    hu: {
      toggleTitle: 'Elrejtés videófelvételről (OBS-védelem)',
      toggleActiveTitle: 'Elrejtve a videóról (OBS-védelem: Aktív - Kattints a megjelenítéshez)',
      promptTitle: 'Videófelvételi program észlelve',
      promptMessage: '{recorder} fut. Látszódjunk a videóban?',
      btnShow: 'Igen, látszódjon',
      btnHide: 'Nem, rejtsd el',
      toastHidden: 'OBS / Videófelvétel elrejtési mód bekapcsolva. Az alkalmazás nem fog látszódni a felvételen.',
      toastVisible: 'OBS / Videófelvétel elrejtési mód kikapcsolva. Az alkalmazás újra látható a videóban.'
    },
    ru: {
      toggleTitle: 'Скрыть с видеозаписи (Защита OBS)',
      toggleActiveTitle: 'Скрыто с видео (Защита OBS: Активна - Нажмите, чтобы показать)',
      promptTitle: 'Обнаружена программа видеозаписи',
      promptMessage: '{recorder} запущена. Показывать приложение на видео?',
      btnShow: 'Да, показывать',
      btnHide: 'Нет, скрыть',
      toastHidden: 'Режим скрытия от OBS и видеозаписи включен. Приложение не будет видно на записи.',
      toastVisible: 'Режим скрытия от OBS и видеозаписи выключен. Приложение снова видно на видео.'
    }
  };

  function getActiveLang() {
    const stored = (localStorage.getItem('language') || '').trim().toLowerCase();
    if (I18N[stored]) return stored;
    const nav = String(navigator.language || 'en').toLowerCase();
    const prefix = nav.split(/[-_]/)[0];
    if (prefix === 'tr' || prefix === 'az') return 'tr';
    if (prefix === 'hu') return 'hu';
    if (prefix === 'ru') return 'ru';
    return 'en';
  }

  function t(key, vars = {}) {
    const lang = getActiveLang();
    const dict = I18N[lang] || I18N.en;
    let text = dict[key] || I18N.en[key] || key;
    for (const [k, v] of Object.entries(vars)) {
      text = text.replace(`{${k}}`, String(v));
    }
    return text;
  }

  function showToast(message) {
    const container = document.getElementById('toast-container');
    if (!container) return;
    const el = document.createElement('div');
    el.className = 'toast toast-success visible';
    el.textContent = message;
    container.appendChild(el);
    setTimeout(() => {
      el.classList.remove('visible');
      setTimeout(() => el.remove(), 260);
    }, 3000);
  }

  let isHidden = false;
  let lastRecorderName = 'OBS Studio';

  function applyStealthState(hidden) {
    isHidden = Boolean(hidden);
    stealthBtn.classList.toggle('obs-stealth-active', isHidden);
    stealthBtn.setAttribute('aria-pressed', String(isHidden));
    stealthBtn.title = isHidden ? t('toggleActiveTitle') : t('toggleTitle');
    const slot = stealthBtn.closest('.obs-stealth-slot');
    if (slot) {
      slot.classList.toggle('obs-stealth-active', isHidden);
    }
  }

  function openRecorderPrompt(recorderName) {
    if (!modal) return;
    lastRecorderName = recorderName || 'OBS Studio';
    if (modalTitle) modalTitle.textContent = t('promptTitle');
    if (modalDesc) modalDesc.textContent = t('promptMessage', { recorder: lastRecorderName });
    if (btnShow) btnShow.textContent = t('btnShow');
    if (btnHide) btnHide.textContent = t('btnHide');
    modal.hidden = false;
    requestAnimationFrame(() => {
      modal.classList.add('obs-guard-modal-visible');
    });
  }

  function closeRecorderPrompt() {
    if (!modal) return;
    modal.classList.remove('obs-guard-modal-visible');
    setTimeout(() => {
      modal.hidden = true;
    }, 220);
  }

  async function setProtection(nextHidden, withToast = true) {
    try {
      const state = await window.neptune?.setCaptureProtection?.(Boolean(nextHidden));
      applyStealthState(state ? state.hidden : Boolean(nextHidden));
      if (withToast) {
        showToast(isHidden ? t('toastHidden') : t('toastVisible'));
      }
    } catch {
      applyStealthState(Boolean(nextHidden));
    }
  }

  stealthBtn.addEventListener('click', () => {
    setProtection(!isHidden, true);
  });

  if (btnShow) {
    btnShow.addEventListener('click', () => {
      closeRecorderPrompt();
      setProtection(false, false);
    });
  }

  if (btnHide) {
    btnHide.addEventListener('click', () => {
      closeRecorderPrompt();
      setProtection(true, true);
    });
  }

  if (modal) {
    modal.addEventListener('click', (e) => {
      if (e.target === modal) {
        closeRecorderPrompt();
      }
    });
  }

  window.neptune?.onCaptureProtectionChanged?.((state) => {
    if (state && typeof state.hidden === 'boolean') {
      applyStealthState(state.hidden);
    }
  });

  window.neptune?.onRecorderDetected?.((payload) => {
    if (isHidden) return;
    const recName = payload?.primaryRecorder || (Array.isArray(payload?.recorders) && payload.recorders[0]) || 'OBS Studio';
    openRecorderPrompt(recName);
  });

  // Dil degistiginde basliklari guncelle
  const onLangChange = () => {
    setTimeout(() => {
      applyStealthState(isHidden);
      if (modal && !modal.hidden) {
        openRecorderPrompt(lastRecorderName);
      }
    }, 50);
  };
  document.getElementById('setting-language')?.addEventListener('change', onLangChange);
  document.getElementById('language-options')?.addEventListener('change', onLangChange);

  // Baslangicta varsayilan durumu (gorunur / hidden = false) senkronize et
  (async () => {
    try {
      const initial = await window.neptune?.getCaptureProtectionState?.();
      applyStealthState(Boolean(initial?.hidden));
    } catch {
      applyStealthState(false);
    }
  })();
})();
