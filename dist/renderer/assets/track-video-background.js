(() => {
  const audio = document.getElementById('audio-el');
  const backgroundVideo = document.getElementById('bg-video');
  const backgroundImage = document.getElementById('bg-image');
  if (!audio || !backgroundVideo || !window.neptune) return;

  let activeVideoPath = null;
  // Ana arka plan yenileyicisi şarkıya özel videoyu ezmesin diye işaretlenir.
  const markTrackVideo = (on) => { if (backgroundVideo.dataset) backgroundVideo.dataset.trackVideo = on ? '1' : ''; };
  let currentAudioSource = null;
  let videoRequest = 0;
  let preferences = {};
  let preferencesPromise = null;

  function syncPlaybackRate() {
    backgroundVideo.playbackRate = activeVideoPath ? audio.playbackRate : 1;
    backgroundVideo.defaultPlaybackRate = backgroundVideo.playbackRate;
  }

  async function loadPreferences() {
    preferences = await window.neptune.getSettings();
    backgroundVideo.style.filter = `brightness(${(100 - (preferences.trackVideoDim ?? 55)) / 100}) blur(${preferences.trackVideoBlur ?? 0}px)`;
    return preferences;
  }

  function getDefaultVideoSrc() {
    if (preferences.backgroundPath && preferences.backgroundType === 'video') {
      return window.neptune.toFileUrl(preferences.backgroundPath);
    }
    const builtin = preferences.builtinBackground || 'video2';
    const num = builtin !== 'default' ? builtin.replace(/\D/g, '') : '';
    const key = num ? `video${num}` : 'default';
    if (window.__neptuneBackgroundUrls && window.__neptuneBackgroundUrls[key]) {
      return window.__neptuneBackgroundUrls[key];
    }
    return num ? `https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/background${num}.mp4` : 'https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/background.mp4';
  }

  function revertToDefaultVideo() {
    if (activeVideoPath !== null) {
      activeVideoPath = null;
      markTrackVideo(false);
      if (backgroundImage) backgroundImage.hidden = true;
      backgroundVideo.style.display = '';
      const defaultSrc = getDefaultVideoSrc();
      if (backgroundVideo.getAttribute('src') !== defaultSrc) {
        backgroundVideo.src = defaultSrc;
        backgroundVideo.loop = true;
        syncPlaybackRate();
      }
      if (!audio.paused && backgroundVideo.paused) backgroundVideo.play().catch(() => {});
    }
  }

  function addSettings() {
    const host = document.querySelector('#view-settings .settings-section');
    if (!host || document.getElementById('track-video-settings')) return;
    const panel = document.createElement('div');
    panel.id = 'track-video-settings';
    panel.className = 'settings-panel settings-section';
    panel.setAttribute('data-category', 'appearance');
    panel.setAttribute('data-keywords', 'sarki video arka plani kalici indir otomatik indir videodan videoya degistir gecis kalite karartma bulaniklik dusuk guc modu');
    panel.innerHTML = `<h3 data-i18n="trackVideo.title">Şarkı Video Arka Planı</h3>
      <label class="format-option"><input id="track-video-auto-download" type="checkbox"><div><strong data-i18n="trackVideo.autoDownloadName">Arka plan videolarını otomatik indir</strong><span data-i18n="trackVideo.autoDownloadDesc">Şarkılar eklenirken veya çalınırken arka plan videosunu otomatik indirir.</span></div></label>
      <label class="format-option"><input id="track-video-auto-switch" type="checkbox"><div><strong data-i18n="trackVideo.autoSwitchName">Şarkı değiştikçe videoyu değiştir</strong><span data-i18n="trackVideo.autoSwitchDesc">Kapalıyken şarkı videosuna geçiş yapılmaz; seçtiğin arka plan videosu veya resmi sabit kalır.</span></div></label>
      <input id="track-video-download" type="checkbox" style="display:none;" tabindex="-1" aria-hidden="true">
      <div class="appearance-row"><label data-i18n="trackVideo.quality">Video kalitesi</label><select id="track-video-quality"><option value="1080">1080p</option><option value="720">720p</option><option value="480">480p</option><option value="360">360p</option></select></div>
      <div class="appearance-row"><label data-i18n="trackVideo.dim">Karartma</label><input id="track-video-dim" type="range" min="0" max="90"></div>
      <div class="appearance-row"><label data-i18n="trackVideo.blur">Bulanıklık</label><input id="track-video-blur" type="range" min="0" max="20"></div>
      <label class="format-option"><input id="track-video-low-power" type="checkbox"><div><strong data-i18n="trackVideo.lowPowerName">Düşük güç modu</strong><span data-i18n="trackVideo.lowPowerDesc">Uygulama görünmüyorken videoyu durdurur.</span></div></label>`;
    panel.querySelector('#track-video-low-power').parentElement.insertAdjacentHTML('afterend', '<label class="format-option"><input id="lyrics-video-background" type="checkbox"><div><strong data-i18n="trackVideo.lyricsBgName">Sözlerde video arka planı</strong><span data-i18n="trackVideo.lyricsBgDesc">Sadece Sözler ekranında, parçanın videosunu arka plan olarak kullanır.</span></div></label>');
    host.parentElement.appendChild(panel);
    if (typeof window.__neptuneApplyTranslations === 'function') window.__neptuneApplyTranslations();
    const autoDownload = panel.querySelector('#track-video-auto-download');
    const autoSwitch = panel.querySelector('#track-video-auto-switch');
    const downloadCompat = panel.querySelector('#track-video-download');
    const quality = panel.querySelector('#track-video-quality');
    const dim = panel.querySelector('#track-video-dim');
    const blur = panel.querySelector('#track-video-blur');
    const lowPower = panel.querySelector('#track-video-low-power');
    const isAutoDownloadEnabled = preferences.trackVideoAutoDownload !== undefined
      ? preferences.trackVideoAutoDownload === true
      : (preferences.trackVideoDownload === true);
    autoDownload.checked = isAutoDownloadEnabled;
    downloadCompat.checked = isAutoDownloadEnabled;
    autoSwitch.checked = preferences.trackVideoAutoSwitch !== false;
    quality.value = preferences.trackVideoQuality || '1080';
    dim.value = preferences.trackVideoDim ?? 55;
    blur.value = preferences.trackVideoBlur ?? 0;
    lowPower.checked = preferences.trackVideoLowPower !== false;
    panel.querySelector('#lyrics-video-background').checked = preferences.lyricsVideoBackground !== false;
    const save = async (patch) => { preferences = await window.neptune.setSettings(patch); await loadPreferences(); };
    autoDownload.onchange = () => {
      downloadCompat.checked = autoDownload.checked;
      save({ trackVideoAutoDownload: autoDownload.checked, trackVideoDownload: autoDownload.checked });
    };
    autoSwitch.onchange = async () => {
      await save({ trackVideoAutoSwitch: autoSwitch.checked });
      if (!autoSwitch.checked) {
        revertToDefaultVideo();
      } else {
        activateTrackVideo().catch(console.warn);
      }
    };
    quality.onchange = () => save({ trackVideoQuality: quality.value });
    dim.onchange = () => save({ trackVideoDim: Number(dim.value) });
    blur.onchange = () => save({ trackVideoBlur: Number(blur.value) });
    lowPower.onchange = () => save({ trackVideoLowPower: lowPower.checked });
    panel.querySelector('#lyrics-video-background').onchange = (e) => save({ lyricsVideoBackground: e.target.checked });
  }

  function normalizeFileUrl(value) {
    try {
      return decodeURIComponent(new URL(value).pathname).replace(/^\/+([A-Za-z]:)/, '$1').replace(/\//g, '\\').toLowerCase();
    } catch {
      return '';
    }
  }

  async function currentTrack() {
    if (window.__neptuneCurrentTrack) return window.__neptuneCurrentTrack;
    const audioPath = normalizeFileUrl(audio.currentSrc || audio.src);
    if (!audioPath) return null;
    const tracks = await window.neptune.getLibrary();
    const playlists = await window.neptune.getPlaylists();
    const allTracks = [...tracks, ...playlists.flatMap((playlist) => playlist.tracks || [])];
    const samePath = (value) => value && value.replace(/\//g, '\\').toLowerCase() === audioPath;
    return allTracks.find((track) => samePath(track.filePath) || samePath(track.filePath8D)) || null;
  }

  async function activateTrackVideo() {
    const request = ++videoRequest;
    const audioSource = audio.currentSrc || audio.src;
    const stillCurrent = () => request === videoRequest && audioSource === (audio.currentSrc || audio.src);

    if (preferencesPromise) {
      await preferencesPromise;
    }

    if (preferences.backgroundVideo === false) {
      return;
    }

    // Videodan videoya geçiş kapatılmışsa şarkı videosuna geçme, varsayılan arka planda kal
    if (preferences.trackVideoAutoSwitch === false) {
      revertToDefaultVideo();
      return;
    }

    const track = await currentTrack();
    if (!stillCurrent()) return;

    // Arka plan videolarını otomatik indirme açık mı kontrol et
    const canAutoDownload = preferences.trackVideoAutoDownload !== undefined
      ? preferences.trackVideoAutoDownload === true
      : (preferences.trackVideoDownload === true);
    if (!track?.videoPath && track?.id && canAutoDownload) {
      const downloaded = await window.neptune.ensureTrackVideo(track.id);
      if (!stillCurrent()) return;
      if (downloaded) { track.videoPath = downloaded; }
    }

    if (!stillCurrent()) return;

    if (track?.videoPath) {
      const videoUrl = window.neptune.toFileUrl(track.videoPath);
      if (activeVideoPath !== track.videoPath) {
        activeVideoPath = track.videoPath;
        markTrackVideo(true);
        if (backgroundImage) backgroundImage.hidden = true;
        backgroundVideo.style.display = '';
        backgroundVideo.src = videoUrl;
        backgroundVideo.muted = true;
        backgroundVideo.loop = true;
      }
      if (Number.isFinite(audio.currentTime) && Math.abs(backgroundVideo.currentTime - audio.currentTime) > 1) {
        backgroundVideo.currentTime = audio.currentTime;
      }
      syncPlaybackRate();
      if (!audio.paused && backgroundVideo.paused) backgroundVideo.play().catch(() => {});
    } else {
      revertToDefaultVideo();
    }
  }

  audio.addEventListener('loadedmetadata', () => {
    currentAudioSource = audio.currentSrc || audio.src;
    activateTrackVideo().catch(console.warn);
  });

  audio.addEventListener('play', () => {
    const audioSource = audio.currentSrc || audio.src;
    // Eğer aynı parça devam ediyorsa (unpause), asla video gizlenmez veya kapak resmi açılmaz!
    if (audioSource && audioSource === currentAudioSource) {
      if (backgroundVideo.paused) {
        backgroundVideo.play().catch(() => {});
      }
      return;
    }
    currentAudioSource = audioSource;
    activateTrackVideo().catch(console.warn);
  });

  audio.addEventListener('pause', () => {
    if (activeVideoPath && !backgroundVideo.paused) {
      backgroundVideo.pause();
    }
  });

  audio.addEventListener('ratechange', syncPlaybackRate);
  audio.addEventListener('seeking', () => {
    if (activeVideoPath && Number.isFinite(audio.currentTime)) {
      backgroundVideo.currentTime = audio.currentTime;
    }
  });

  audio.addEventListener('ended', () => {
    videoRequest += 1;
    currentAudioSource = null;
    if (activeVideoPath !== null) {
      activeVideoPath = null;
      markTrackVideo(false);
      if (backgroundImage) backgroundImage.hidden = true;
      backgroundVideo.style.display = '';
      backgroundVideo.src = getDefaultVideoSrc();
      backgroundVideo.loop = true;
      syncPlaybackRate();
      backgroundVideo.play().catch(() => {});
    }
  });

  backgroundVideo.addEventListener('dblclick', () => backgroundVideo.requestFullscreen?.());

  // Arka plan video onbellek ve dinamik gecis entegrasyonu
  if (window.neptune?.getAllBackgroundVideoUrls) {
    window.neptune.getAllBackgroundVideoUrls().then((urls) => {
      if (urls && typeof urls === 'object') {
        window.__neptuneBackgroundUrls = urls;
        if (!activeVideoPath && backgroundVideo) {
          const target = getDefaultVideoSrc();
          if (target && backgroundVideo.getAttribute('src') !== target) {
            const curTime = backgroundVideo.currentTime || 0;
            backgroundVideo.src = target;
            try { backgroundVideo.currentTime = curTime; } catch {}
            if (!audio.paused && backgroundVideo.paused) backgroundVideo.play().catch(() => {});
          }
        }
      }
    }).catch(() => {});
  }

  window.neptune?.onBackgroundVideoReady?.((payload) => {
    if (!payload?.id || !payload?.url) return;
    if (!window.__neptuneBackgroundUrls) window.__neptuneBackgroundUrls = {};
    window.__neptuneBackgroundUrls[payload.id] = payload.url;
    const currentBuiltin = preferences.builtinBackground || 'default';
    if (currentBuiltin === payload.id && !activeVideoPath && backgroundVideo) {
      if (backgroundVideo.getAttribute('src') !== payload.url) {
        const curTime = backgroundVideo.currentTime || 0;
        backgroundVideo.src = payload.url;
        try { backgroundVideo.currentTime = curTime; } catch {}
        if (!audio.paused && backgroundVideo.paused) backgroundVideo.play().catch(() => {});
      }
    }
  });

  window.neptune?.onSettingsChanged?.((newSettings) => {
    if (!newSettings) return;
    preferences = { ...preferences, ...newSettings };
    if (preferences.trackVideoAutoSwitch === false) {
      revertToDefaultVideo();
    }
  });

  let videoPausedByOcclusion = false;
  const handleOcclusionState = (isHidden) => {
    if (window.__neptuneBackgroundGpuSaver === false || preferences.trackVideoLowPower === false) {
      if (videoPausedByOcclusion) {
        videoPausedByOcclusion = false;
        if (backgroundVideo && backgroundVideo.paused && (!audio.paused || !activeVideoPath)) {
          backgroundVideo.play().catch(() => {});
        }
      }
      return;
    }
    if (isHidden) {
      if (backgroundVideo && !backgroundVideo.paused) {
        videoPausedByOcclusion = true;
        backgroundVideo.pause();
      }
    } else {
      if (videoPausedByOcclusion && backgroundVideo) {
        videoPausedByOcclusion = false;
        if (!audio.paused || !activeVideoPath) {
          backgroundVideo.play().catch(() => {});
        }
      }
    }
  };

  if (typeof window?.addEventListener === 'function') {
    window.addEventListener('neptune:gpu-saver', (ev) => {
      handleOcclusionState(!ev.detail?.enabled);
    });
  }

  if (window.neptune?.onVisibilityChanged) {
    window.neptune.onVisibilityChanged((data) => {
      handleOcclusionState(Boolean(data?.hidden || data?.occluded));
    });
  }
  if (window.neptune?.onOcclusionChanged) {
    window.neptune.onOcclusionChanged((data) => {
      handleOcclusionState(Boolean(data?.occluded));
    });
  }
  document.addEventListener('visibilitychange', () => {
    handleOcclusionState(document.hidden);
  });

  preferencesPromise = loadPreferences();
  preferencesPromise.then(addSettings).catch(console.warn);
})();

