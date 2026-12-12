'use strict';

/**
 * Neptune Music - Kare bütçesi
 *
 * Süren her hareket (kare döngüsü ya da sonsuz CSS animasyonu) ekranın yenileme hızında kare ürettiriyordu.
 * 240 Hz ekranda WebView2 saniyede yüzlerce boyama iletisi işliyor, pencere küçültülüp büyütülürken
 * saniyelerce takılıyor ve açık oyunla ekran kartı için yarışıyordu. Bu betik kare sayısını sınırlar:
 * pencere odaktayken kare döngüleri en çok 60, süs animasyonları 30 kare; odak dışındayken döngüler
 * 15 kare, süs animasyonları durur; pencere görünmüyorken ya da Oyun Modunda hareket en aza iner.
 * Diğer betiklerden önce yüklenmelidir.
 */
(function () {
  const win = window;
  const doc = win.document;
  if (!doc || typeof win.requestAnimationFrame !== 'function' || win.__neptuneFrameBudget) return;

  const LOOP_FPS = Object.freeze({ focused: 60, unfocused: 15, idle: 4 });
  const ANIMATION_FPS = 30;
  const IDLE_CHECK_MS = 250;
  // Bir sonraki dikey eşitlemeyi kaçırmamak için hedef süreden biraz erken uyanılır.
  const VSYNC_MARGIN_MS = 4;

  const nativeRequest = win.requestAnimationFrame.bind(win);
  let focused = typeof doc.hasFocus === 'function' ? doc.hasFocus() : true;

  function mode() {
    const classes = doc.body?.classList;
    if (classes?.contains('app-background-idle') || classes?.contains('game-mode-active')) return 'idle';
    return focused ? 'focused' : 'unfocused';
  }

  // ---- Kare döngüleri ------------------------------------------------------------------------
  const queue = new Map();
  let nextHandle = 0;
  let armed = false;
  let lastFrame = -Infinity;
  let timer = null;

  function flush(timestamp) {
    lastFrame = timestamp;
    // Bu karede kaydedilenler bir sonraki kareye kalır; kare içinde iptal edilenler çalışmaz.
    for (const handle of Array.from(queue.keys())) {
      const callback = queue.get(handle);
      if (!callback) continue;
      queue.delete(handle);
      try {
        callback(timestamp);
      } catch (error) {
        win.setTimeout(() => { throw error; }, 0);
      }
    }
    armed = false;
    arm();
  }

  function arm() {
    if (armed || queue.size === 0) return;
    armed = true;
    const wait = lastFrame + 1000 / LOOP_FPS[mode()] - win.performance.now() - VSYNC_MARGIN_MS;
    if (wait > 1) {
      timer = win.setTimeout(() => { timer = null; nativeRequest(flush); }, wait);
    } else {
      nativeRequest(flush);
    }
  }

  /** Odak geri geldiğinde yavaş bekleme süresi dolmadan kare istenir. */
  function rearm() {
    if (timer === null) return;
    win.clearTimeout(timer);
    timer = null;
    armed = false;
    arm();
  }

  win.requestAnimationFrame = function requestAnimationFrame(callback) {
    if (typeof callback !== 'function') throw new TypeError('requestAnimationFrame bir işlev bekler.');
    nextHandle += 1;
    queue.set(nextHandle, callback);
    arm();
    return nextHandle;
  };
  win.cancelAnimationFrame = function cancelAnimationFrame(handle) {
    queue.delete(handle);
  };

  // ---- Sonsuz CSS animasyonları ---------------------------------------------------------------
  // Çalışan bir sonsuz animasyon her ekran yenilemesinde kare ürettirir. Duraklatılıp zamanı buradan
  // ilerletilir; böylece görünüm aynı kalır, kare sayısı ANIMATION_FPS ile sınırlanır.
  const governed = new Map();

  function stepAnimations() {
    if (typeof doc.getAnimations !== 'function') return;
    const current = doc.getAnimations();
    const now = win.performance.now();
    for (const animation of current) {
      if (governed.has(animation) || !animation.animationName || animation.playState !== 'running') continue;
      if (animation.effect?.getComputedTiming?.().iterations !== Infinity) continue;
      const elapsed = Number(animation.currentTime) || 0;
      animation.pause();
      governed.set(animation, { elapsed, seenAt: now });
    }
    if (governed.size === 0) return;
    const alive = new Set(current);
    const moving = mode() === 'focused';
    for (const [animation, state] of governed) {
      // Sınıfı ya da öğesi kalkan animasyonu tarayıcı iptal eder; takipten çıkarılır.
      if (!alive.has(animation)) {
        governed.delete(animation);
        continue;
      }
      // Stil dosyasının duraklattığı animasyon (ör. çalma durunca) ilerletilmez.
      const target = animation.effect?.target;
      const stylePaused = target && win.getComputedStyle(target, animation.effect.pseudoElement || null).animationPlayState === 'paused';
      if (moving && !stylePaused) {
        state.elapsed += now - state.seenAt;
        animation.currentTime = state.elapsed;
      }
      state.seenAt = now;
    }
  }

  function animationLoop() {
    try {
      stepAnimations();
    } catch (error) {
      console.warn('[frame-budget] animasyon adımı atlandı:', error?.message || error);
    }
    const busy = governed.size > 0 && mode() === 'focused';
    win.setTimeout(animationLoop, busy ? 1000 / ANIMATION_FPS : IDLE_CHECK_MS);
  }

  win.addEventListener('focus', () => { focused = true; rearm(); });
  win.addEventListener('blur', () => { focused = false; });

  win.__neptuneFrameBudget = Object.freeze({
    mode,
    stepAnimations,
    status: () => ({ mode: mode(), pendingLoops: queue.size, governedAnimations: governed.size })
  });

  win.setTimeout(animationLoop, IDLE_CHECK_MS);
})();
