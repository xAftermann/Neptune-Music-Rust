(() => {
  'use strict';

  const MIN_RATE = 0.5;
  const MAX_RATE = 2;
  const STEP = 0.05;
  const audio = document.getElementById('audio-el');
  const downButton = document.getElementById('playback-speed-down');
  const upButton = document.getElementById('playback-speed-up');
  const valueOutput = document.getElementById('playback-speed-value');
  const aiButton = document.getElementById('playback-speed-ai');
  const globalSlider = document.getElementById('global-playback-rate');
  const globalOutput = document.getElementById('global-playback-rate-value');
  const smartToggle = document.getElementById('smart-playback-rate-toggle');
  const smartAlwaysToggle = document.getElementById('smart-playback-rate-always-toggle');
  const modeInputs = Array.from(document.querySelectorAll('input[name="playback-rate-mode"]'));
  if (!audio || !downButton || !upButton || !valueOutput || !window.neptune) return;

  let appSettings = { playbackRate: 1, playbackRateMode: 'perTrack', smartPlaybackRate: false, smartPlaybackRateAlways: false };
  let currentTrack = null;
  let currentRate = 1;
  let recommendedRate = 1;
  let applying = false;
  let trackLoadGeneration = 0;

  function normalizeRate(value) {
    const rate = Math.round(Number(value) / STEP) * STEP;
    return Math.max(MIN_RATE, Math.min(MAX_RATE, Number.isFinite(rate) ? rate : 1));
  }

  function formatRate(value) {
    return `${normalizeRate(value).toFixed(2).replace(/0+$/, '').replace(/\.$/, '')}×`;
  }

  function refreshControl() {
    valueOutput.textContent = formatRate(currentRate);
    downButton.disabled = currentRate <= MIN_RATE;
    upButton.disabled = currentRate >= MAX_RATE;
    valueOutput.classList.toggle('is-modified', currentRate !== 1);
    if (globalSlider) globalSlider.value = String(appSettings.playbackRate || 1);
    if (globalOutput) globalOutput.textContent = formatRate(appSettings.playbackRate || 1);
    aiButton.hidden = !appSettings.smartPlaybackRate || !currentTrack;
    aiButton.textContent = `AI ${formatRate(recommendedRate)}`;
    aiButton.classList.toggle('on', !!appSettings.smartPlaybackRateAlways && currentRate === recommendedRate);
  }

  function refreshSettingsUi() {
    modeInputs.forEach((input) => { input.checked = input.value === appSettings.playbackRateMode; });
    if (smartToggle) smartToggle.checked = !!appSettings.smartPlaybackRate;
    if (smartAlwaysToggle) {
      smartAlwaysToggle.checked = !!appSettings.smartPlaybackRateAlways;
      smartAlwaysToggle.disabled = !appSettings.smartPlaybackRate;
      smartAlwaysToggle.closest('.format-option')?.classList.toggle('is-disabled', !appSettings.smartPlaybackRate);
    }
    document.querySelector('.speed-global-row')?.classList.toggle('is-disabled', appSettings.playbackRateMode !== 'global');
    if (globalSlider) globalSlider.disabled = appSettings.playbackRateMode !== 'global';
    refreshControl();
  }

  function updateAccessibleText(language) {
    const lang = language || (window.__neptuneGetLang ? window.__neptuneGetLang() : 'tr');
    const dict = {
      tr: {
        title: 'Oynatma Hızı', hint: 'Hız tercihlerinin yalnızca seçtiğin şarkıya mı, yoksa bütün şarkılara mı uygulanacağını belirle.',
        trackTitle: 'Şarkıya Özel Hız (Önerilen)', trackDesc: 'Her şarkı kendi hızını hatırlar ve yeniden çaldığında aynı hız kullanılır.',
        globalTitle: 'Tüm Şarkılarda Aynı Hız', globalDesc: 'Seçtiğin tek hız bütün şarkılarda kullanılır.', globalLabel: 'Genel Oynatma Hızı',
        smartTitle: 'Akıllı Hız Önerileri', smartDesc: 'Tercihlerinden ve parçanın özelliklerinden hızlı, yerel bir hız önerisi üretir. Varsayılan olarak kapalıdır.',
        alwaysTitle: 'Akıllı Öneriyi Otomatik Uygula', alwaysDesc: 'Her şarkı başladığında önerilen hızı kendiliğinden kullanır.', speed: 'Oynatma hızı', slower: 'Hızı azalt', faster: 'Hızı artır', ai: 'Akıllı hız önerisini uygula'
      },
      en: {
        title: 'Playback Speed', hint: 'Choose whether speed is remembered per song or applied to every song.',
        trackTitle: 'Per-song Speed (Recommended)', trackDesc: 'Each song remembers its own speed for the next time it plays.',
        globalTitle: 'Same Speed for Every Song', globalDesc: 'One selected speed is used for all songs.', globalLabel: 'Global Playback Speed',
        smartTitle: 'Smart Speed Suggestions', smartDesc: 'Creates a fast, local suggestion from your preferences and track signals. Off by default.',
        alwaysTitle: 'Apply Smart Suggestion Automatically', alwaysDesc: 'Uses the suggested speed whenever a song starts.', speed: 'Playback speed', slower: 'Decrease speed', faster: 'Increase speed', ai: 'Apply smart speed suggestion'
      },
      hu: {
        title: 'Lejátszási sebesség', hint: 'Állítsd be, hogy a sebesség dalonként külön vagy minden dalra egységesen legyen érvényes.',
        trackTitle: 'Dalonkénti sebesség (Ajánlott)', trackDesc: 'Minden dal megjegyzi a saját sebességét a következő lejátszáshoz.',
        globalTitle: 'Azonos sebesség minden dalnál', globalDesc: 'Egyetlen kiválasztott sebesség érvényes az összes dalra.', globalLabel: 'Általános lejátszási sebesség',
        smartTitle: 'Intelligens sebességajánlások', smartDesc: 'A preferenciáid és a dal jellemzői alapján gyors helyi sebességajánlást készít. Alapértelmezés szerint kikapcsolva.',
        alwaysTitle: 'Intelligens ajánlás automatikus alkalmazása', alwaysDesc: 'Minden dal indulásakor automatikusan az ajánlott sebességet használja.', speed: 'Lejátszási sebesség', slower: 'Sebesség csökkentése', faster: 'Sebesség növelése', ai: 'Intelligens sebességajánlás alkalmazása'
      },
      ru: {
        title: 'Скорость воспроизведения', hint: 'Выберите, будет ли скорость сохраняться отдельно для каждой песни или применяться ко всем трекам.',
        trackTitle: 'Индивидуальная скорость для песни (Рекомендуется)', trackDesc: 'Каждая песня запоминает свою скорость для следующего воспроизведения.',
        globalTitle: 'Одинаковая скорость для всех песен', globalDesc: 'Выбранная скорость используется для всех песен.', globalLabel: 'Общая скорость воспроизведения',
        smartTitle: 'Умные рекомендации скорости', smartDesc: 'Создаёт быструю локальную рекомендацию скорости на основе ваших предпочтений и параметров трека. По умолчанию выключено.',
        alwaysTitle: 'Автоматически применять умную рекомендацию', alwaysDesc: 'Использует рекомендованную скорость при запуске каждой песни.', speed: 'Скорость воспроизведения', slower: 'Уменьшить скорость', faster: 'Увеличить скорость', ai: 'Применить умную рекомендацию скорости'
      }
    };
    const texts = dict[lang] || dict.tr;
    const assign = (id, value) => { const element = document.getElementById(id); if (element) element.textContent = value; };
    assign('speed-settings-title', texts.title); assign('speed-settings-hint', texts.hint);
    assign('speed-mode-track-title', texts.trackTitle); assign('speed-mode-track-desc', texts.trackDesc);
    assign('speed-mode-global-title', texts.globalTitle); assign('speed-mode-global-desc', texts.globalDesc);
    assign('speed-global-label', texts.globalLabel); assign('smart-speed-title', texts.smartTitle); assign('smart-speed-desc', texts.smartDesc);
    assign('smart-speed-always-title', texts.alwaysTitle); assign('smart-speed-always-desc', texts.alwaysDesc);
    document.querySelector('.playback-speed-wrap')?.setAttribute('title', texts.speed);
    downButton.setAttribute('aria-label', texts.slower); upButton.setAttribute('aria-label', texts.faster); aiButton.title = texts.ai;
  }
  window.addEventListener('neptune:language-changed', (ev) => updateAccessibleText(ev?.detail?.lang));

  function applyRate(value, { notify = false, isManual = false, fromFx = false, persist = false } = {}) {
    if (!isManual && !fromFx && window.__neptuneAudioFx?.getFixedRate) {
      const fixed = window.__neptuneAudioFx.getFixedRate();
      if (typeof fixed === 'number' && fixed > 0) value = fixed;
    }
    currentRate = normalizeRate(value);
    applying = true;
    const preserve = window.__neptuneAudioFx?.getPreservePitch ? window.__neptuneAudioFx.getPreservePitch() : true;
    audio.preservesPitch = preserve;
    audio.webkitPreservesPitch = preserve;
    audio.playbackRate = currentRate;
    audio.defaultPlaybackRate = currentRate;
    applying = false;
    refreshControl();
    if (!fromFx && window.__neptuneAudioFx?.syncRate) {
      window.__neptuneAudioFx.syncRate(currentRate);
    }
    if (persist) {
      persistManualRate(currentRate).catch(() => {});
    }
    if (notify) audio.dispatchEvent(new Event('seeked'));
  }
  window.__neptuneApplyPlaybackRate = applyRate;

  async function persistManualRate(rate) {
    if (appSettings.playbackRateMode === 'perTrack' && currentTrack?.id) {
      await window.neptune.setTrackPlaybackRate(currentTrack.id, rate);
    } else {
      appSettings.playbackRate = rate;
      await window.neptune.setSettings({ playbackRate: rate });
    }
  }

  async function setManualRate(value) {
    const rate = normalizeRate(value);
    if (window.__neptuneAudioFx?.setCustomRate) {
      window.__neptuneAudioFx.setCustomRate(rate);
    }
    applyRate(rate, { isManual: true });
    try { await persistManualRate(rate); } catch (error) { console.warn('[speed] hız kaydedilemedi:', error); }
    audio.dispatchEvent(new Event('seeked'));
  }

  async function loadRateForTrack(track) {
    const generation = ++trackLoadGeneration;
    currentTrack = track || null;
    recommendedRate = currentTrack ? normalizeRate(await window.neptune.recommendTrackPlaybackRate(currentTrack)) : 1;
    if (generation !== trackLoadGeneration) return;
    let rate = appSettings.playbackRate || 1;
    if (appSettings.smartPlaybackRate && appSettings.smartPlaybackRateAlways && currentTrack) {
      rate = recommendedRate;
    } else if (appSettings.playbackRateMode === 'perTrack') {
      const saved = currentTrack?.id ? await window.neptune.getTrackPlaybackRate(currentTrack.id) : null;
      if (generation !== trackLoadGeneration) return;
      rate = saved ?? 1;
    }
    applyRate(rate, { notify: true });
  }

  downButton.addEventListener('click', () => setManualRate(currentRate - STEP));
  upButton.addEventListener('click', () => setManualRate(currentRate + STEP));
  aiButton.addEventListener('click', () => setManualRate(recommendedRate));
  audio.addEventListener('ratechange', () => {
    if (!applying && Math.abs(audio.playbackRate - currentRate) > 0.001) {
      if (window.__neptuneAudioFx?.isFxActive?.()) {
        const preserve = window.__neptuneAudioFx.getPreservePitch();
        audio.preservesPitch = preserve;
        audio.webkitPreservesPitch = preserve;
        return;
      }
      applyRate(currentRate);
    }
  });
  window.addEventListener('neptune:trackchange', (event) => loadRateForTrack(event.detail).catch(console.warn));

  modeInputs.forEach((input) => input.addEventListener('change', async () => {
    if (!input.checked) return;
    appSettings.playbackRateMode = input.value;
    await window.neptune.setSettings({ playbackRateMode: input.value });
    refreshSettingsUi();
    await loadRateForTrack(currentTrack);
  }));
  globalSlider?.addEventListener('input', () => { appSettings.playbackRate = normalizeRate(globalSlider.value); refreshControl(); });
  globalSlider?.addEventListener('change', async () => {
    appSettings.playbackRate = normalizeRate(globalSlider.value);
    await window.neptune.setSettings({ playbackRate: appSettings.playbackRate });
    if (appSettings.playbackRateMode === 'global' && !appSettings.smartPlaybackRateAlways) applyRate(appSettings.playbackRate, { notify: true });
  });
  smartToggle?.addEventListener('change', async () => {
    appSettings.smartPlaybackRate = smartToggle.checked;
    if (!smartToggle.checked) appSettings.smartPlaybackRateAlways = false;
    await window.neptune.setSettings({ smartPlaybackRate: appSettings.smartPlaybackRate, smartPlaybackRateAlways: appSettings.smartPlaybackRateAlways });
    refreshSettingsUi();
    await loadRateForTrack(currentTrack);
  });
  smartAlwaysToggle?.addEventListener('change', async () => {
    appSettings.smartPlaybackRateAlways = smartAlwaysToggle.checked;
    await window.neptune.setSettings({ smartPlaybackRateAlways: appSettings.smartPlaybackRateAlways });
    refreshSettingsUi();
    await loadRateForTrack(currentTrack);
  });

  window.neptune.onApiCommand?.(({ action, payload }) => { if (action === 'setPlaybackRate') setManualRate(payload?.rate); });
  window.neptune.onSettingsChanged?.((settings) => {
    appSettings = { ...appSettings, ...settings };
    updateAccessibleText(appSettings.language);
    refreshSettingsUi();
    loadRateForTrack(currentTrack).catch(console.warn);
  });

  window.neptune.getSettings().then((settings) => {
    appSettings = { ...appSettings, ...settings };
    updateAccessibleText(appSettings.language);
    refreshSettingsUi();
    loadRateForTrack(window.__neptuneCurrentTrack || null).catch(console.warn);
  }).catch(() => applyRate(1));
})();
