(() => {
  const init = () => {
    const audio = document.getElementById('audio-el');
    const playerBar = document.querySelector('.player-bar');
    const trackInfo = document.querySelector('.player-track-info');
    if (!audio || !playerBar) return;

    // Ambient Aura elemanını doğrula / ekle
    let aura = document.getElementById('ambient-aura');
    if (!aura) {
      aura = document.createElement('div');
      aura.id = 'ambient-aura';
      aura.className = 'ambient-aura';
      const overlay = document.querySelector('.bg-overlay');
      if (overlay && overlay.parentNode) {
        overlay.parentNode.insertBefore(aura, overlay.nextSibling);
      } else {
        document.body.prepend(aura);
      }
    }

    // Mini Equalizer elemanını ekle
    let eq = document.getElementById('mini-equalizer');
    if (!eq && trackInfo) {
      eq = document.createElement('div');
      eq.id = 'mini-equalizer';
      eq.className = 'mini-equalizer';
      eq.title = window.__neptuneT ? window.__neptuneT('ui.nowPlaying') : 'Oynatılıyor';
      eq.setAttribute('data-i18n-title', 'ui.nowPlaying');
      eq.innerHTML = '<span class="eq-bar"></span><span class="eq-bar"></span><span class="eq-bar"></span><span class="eq-bar"></span>';
      
      const playerText = trackInfo.querySelector('.player-text');
      if (playerText) {
        playerText.appendChild(eq);
      } else {
        trackInfo.appendChild(eq);
      }
    }

    const pauseSvg = '<path fill="currentColor" d="M6 5h4v14H6zM14 5h4v14h-4z"/>';
    const playSvg = '<path fill="currentColor" d="M8 5v14l11-7z"/>';

    const updateActiveCards = (isPlaying) => {
      const currentTrack = window.__neptuneCurrentTrack;
      const currentId = currentTrack?.id;

      document.querySelectorAll('.track-card').forEach((card) => {
        const isCurrent = Boolean(currentId && card.dataset.trackId === currentId);
        if (isCurrent) {
          card.classList.add('playing');
          card.classList.toggle('is-playing', isPlaying);
          card.classList.toggle('is-paused', !isPlaying);

          const overlayBtn = card.querySelector('.card-play-overlay');
          if (overlayBtn) {
            const svg = overlayBtn.querySelector('svg');
            if (svg) svg.innerHTML = isPlaying ? pauseSvg : playSvg;
            overlayBtn.setAttribute('title', window.__neptuneT ? window.__neptuneT(isPlaying ? 'ui.pause' : 'ui.play') : (isPlaying ? 'Duraklat' : 'Çal'));
          }
        } else if (card.classList.contains('playing')) {
          card.classList.remove('playing', 'is-playing', 'is-paused');
          const overlayBtn = card.querySelector('.card-play-overlay');
          if (overlayBtn) {
            const svg = overlayBtn.querySelector('svg');
            if (svg) svg.innerHTML = playSvg;
            overlayBtn.setAttribute('title', window.__neptuneT ? window.__neptuneT('ui.play') : 'Çal');
          }
        }
      });
    };

    const setPlaying = (isPlaying) => {
      if (isPlaying) {
        playerBar.classList.add('is-playing');
        document.body.classList.add('audio-playing');
        document.body.classList.remove('audio-paused');
      } else {
        playerBar.classList.remove('is-playing');
        document.body.classList.remove('audio-playing');
        document.body.classList.add('audio-paused');
      }
      updateActiveCards(isPlaying);
    };

    // Yalnızca kararlı oynatma durumlarında tetikle (emptied gibi ara olaylar state flapping ve siyah ekran yapmasın)
    audio.addEventListener('play', () => setPlaying(true));
    audio.addEventListener('playing', () => setPlaying(true));
    audio.addEventListener('pause', () => setPlaying(false));
    audio.addEventListener('ended', () => setPlaying(false));

    window.addEventListener('neptune:trackchange', () => {
      setTimeout(() => updateActiveCards(!audio.paused), 50);
    });

    // Calan sarkinin kartindaki butona basilirsa sarkiyi duraklat / devam ettir
    document.addEventListener('click', (ev) => {
      const overlayBtn = ev.target.closest('.card-play-overlay');
      if (!overlayBtn) return;
      const card = overlayBtn.closest('.track-card');
      const currentTrack = window.__neptuneCurrentTrack;
      if (card && currentTrack && card.dataset.trackId === currentTrack.id) {
        ev.stopPropagation();
        ev.preventDefault();
        if (audio.paused) {
          audio.play().catch(() => {});
        } else {
          audio.pause();
        }
      }
    }, true);

    const contentContainer = document.querySelector('.content') || document.body;
    // Liste yeniden çizilirken yüzlerce değişiklik art arda gelir; kartlar kare başına bir kez taranır.
    let cardsQueued = false;
    const cardsObserver = new MutationObserver(() => {
      if (cardsQueued) return;
      cardsQueued = true;
      requestAnimationFrame(() => {
        cardsQueued = false;
        updateActiveCards(!audio.paused);
      });
    });
    cardsObserver.observe(contentContainer, { childList: true, subtree: true });

    if (!audio.paused && audio.currentTime > 0) {
      setPlaying(true);
    } else if (window.__neptuneCurrentTrack || audio.currentTime > 0) {
      setPlaying(false);
    }

    // Uzun sarki basliklari icin yumusak kenar solmali kayan yazi (Smooth Fade Marquee)
    const playerTitle = document.getElementById('player-title');
    const playerText = document.querySelector('.player-text');

    const checkPlayerMarquee = () => {
      if (!playerTitle || !playerText) return;
      const isOverflowing = playerTitle.scrollWidth > playerText.clientWidth + 2;
      if (isOverflowing) {
        playerText.classList.add('marquee-active');
        playerTitle.classList.add('has-marquee');
        const overflowPx = playerTitle.scrollWidth - playerText.clientWidth;
        const dur = Math.max(7, Math.min(20, 5 + overflowPx * 0.07));
        playerTitle.style.setProperty('--marquee-duration', `${dur}s`);
        playerTitle.style.setProperty('--marquee-distance', `-${overflowPx + 16}px`);
      } else {
        playerText.classList.remove('marquee-active');
        playerTitle.classList.remove('has-marquee');
        playerTitle.style.removeProperty('--marquee-duration');
        playerTitle.style.removeProperty('--marquee-distance');
      }
    };

    if (playerTitle) {
      const titleObserver = new MutationObserver(() => {
        requestAnimationFrame(checkPlayerMarquee);
      });
      titleObserver.observe(playerTitle, { childList: true, characterData: true, subtree: true });
      window.addEventListener('resize', checkPlayerMarquee);
      window.addEventListener('neptune:trackchange', () => setTimeout(checkPlayerMarquee, 100));
      setTimeout(checkPlayerMarquee, 300);
    }

    // Sekmeler arası geçişlerde pürüzsüz animasyon tetikle
    document.querySelectorAll('.nav-item').forEach((btn) => {
      btn.addEventListener('click', () => {
        const viewName = btn.dataset.view;
        if (!viewName) return;
        const targetView = document.getElementById(`view-${viewName}`);
        if (targetView) {
          targetView.classList.remove('view-enter');
          void targetView.offsetWidth; // reflow tetikle
          targetView.classList.add('view-enter');
          setTimeout(() => targetView.classList.remove('view-enter'), 300);
        }
      });
    });

    // Arka planda veya sistem tepsisindeyken animasyonlari dondur (CPU/GPU tasarrufu)
    const handleBackgroundIdle = (hidden) => {
      if (window.__neptuneWindowDormant === true) {
        document.body.classList.add('app-background-idle');
        return;
      }
      if (window.__neptuneBackgroundGpuSaver === false) {
        document.body.classList.remove('app-background-idle');
        return;
      }
      if (hidden) {
        document.body.classList.add('app-background-idle');
      } else {
        document.body.classList.remove('app-background-idle');
      }
    };

    if (typeof window?.addEventListener === 'function') {
      window.addEventListener('neptune:gpu-saver', (ev) => {
        if (ev.detail && ev.detail.enabled === false) {
          handleBackgroundIdle(false);
        }
      });
    }

    document.addEventListener('visibilitychange', () => {
      handleBackgroundIdle(document.hidden);
    });

    if (window.neptune?.onVisibilityChanged) {
      window.neptune.onVisibilityChanged((data) => {
        handleBackgroundIdle(Boolean(data?.hidden || data?.occluded));
      });
    }

    if (window.neptune?.onOcclusionChanged) {
      window.neptune.onOcclusionChanged((data) => {
        handleBackgroundIdle(Boolean(data?.occluded));
      });
    }
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
