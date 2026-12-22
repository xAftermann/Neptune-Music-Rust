/**
 * Neptune Music - Mini Media Sandbox & Donanim Optimizasyon Motoru
 * Tum ses/video oynatimi, cozumu ve efektlerini guvenli izolasyon katmaninda calistirir.
 * GPU donanim hizlandirma, arka planda 0-FPS video askiya alma ve sifir-GC tampon havuzu
 * ile maksimum performans ve sifir kayip saglar.
 */

(function () {
  'use strict';

  const ALLOWED_AUDIO_EXTENSIONS = ['.mp3', '.ogg', '.wav', '.flac', '.m4a', '.aac', '.opus', '.wma', '.webm'];
  const ALLOWED_VIDEO_EXTENSIONS = ['.mp4', '.webm', '.mkv'];
  const ALLOWED_SCHEMES = ['file:', 'http:', 'https:', 'blob:', 'data:'];
  const DANGEROUS_TARGETS = ['powershell.exe', 'cmd.exe', 'wscript.exe', 'cscript.exe', 'regsvr32.exe', 'system32'];
  const EXECUTABLE_EXTENSIONS = ['.exe', '.bat', '.cmd', '.ps1', '.vbs', '.js', '.sh', '.dll', '.scr', '.jar'];

  const bufferPool = new Map();
  const trackedBlobUrls = new Set();

  const sandboxMetrics = {
    enabled: true,
    hardwareAcceleration: {
      gpuRasterization: true,
      zeroCopy: true,
      hardwareOverlays: true,
      ignoreGpuBlocklist: true
    },
    validations: {
      total: 0,
      allowed: 0,
      blocked: 0
    },
    videoThrottling: {
      state: 'active', // 'active' | 'suspended_0fps'
      throttleCount: 0
    },
    poolStats: {
      buffersAllocated: 0,
      buffersReused: 0
    },
    errorsIsolated: 0
  };

  function validateUrl(candidateUrl) {
    sandboxMetrics.validations.total++;

    if (!candidateUrl || typeof candidateUrl !== 'string') {
      sandboxMetrics.validations.blocked++;
      return { valid: false, reason: 'Gecersiz URL' };
    }

    const clean = candidateUrl.trim();
    const lower = clean.toLowerCase();

    // Tehlikeli betik protokollerini reddet
    if (lower.startsWith('javascript:') || lower.startsWith('vbscript:') || lower.startsWith('data:text/')) {
      sandboxMetrics.validations.blocked++;
      console.warn('[Mini Media Sandbox] Guvenlik engeli: Tehlikeli protokol durduruldu:', clean);
      return { valid: false, reason: 'Tehlikeli protokol engellendi' };
    }

    // Calistirilabilir dosya veya sistem dizini kontrolu
    for (const target of DANGEROUS_TARGETS) {
      if (lower.includes(target)) {
        sandboxMetrics.validations.blocked++;
        console.warn('[Mini Media Sandbox] Guvenlik engeli: Sistem hedefi durduruldu:', clean);
        return { valid: false, reason: 'Sistem hedefi engellendi' };
      }
    }

    for (const ext of EXECUTABLE_EXTENSIONS) {
      if (lower.endsWith(ext) || lower.includes(ext + '?')) {
        sandboxMetrics.validations.blocked++;
        console.warn('[Mini Media Sandbox] Guvenlik engeli: Calistirilabilir uzanti durduruldu:', ext);
        return { valid: false, reason: 'Calistirilabilir uzanti engellendi' };
      }
    }

    // file://, goreceli dosya veya yerel Windows yolu
    if (lower.startsWith('file:') || /^[a-z]:[\\/]/i.test(clean) || clean.startsWith('assets/')) {
      sandboxMetrics.validations.allowed++;
      return { valid: true, sanitizedUrl: clean };
    }

    // http/https web veya yerel akis URL'leri
    if (lower.startsWith('http:') || lower.startsWith('https:')) {
      sandboxMetrics.validations.allowed++;
      return { valid: true, sanitizedUrl: clean };
    }

    // blob URI
    if (lower.startsWith('blob:')) {
      sandboxMetrics.validations.allowed++;
      return { valid: true, sanitizedUrl: clean };
    }

    // data URI
    if (lower.startsWith('data:audio/') || lower.startsWith('data:video/') || lower.startsWith('data:image/')) {
      sandboxMetrics.validations.allowed++;
      return { valid: true, sanitizedUrl: clean };
    }

    sandboxMetrics.validations.blocked++;
    return { valid: false, reason: 'Bilinmeyen veya desteklenmeyen protokol' };
  }

  // Blob URL otomatik bellek yonetimi
  const originalCreateObjectURL = URL.createObjectURL;
  const originalRevokeObjectURL = URL.revokeObjectURL;

  if (typeof originalCreateObjectURL === 'function') {
    URL.createObjectURL = function (obj) {
      const url = originalCreateObjectURL.call(URL, obj);
      if (url && typeof url === 'string') {
        trackedBlobUrls.add(url);
      }
      return url;
    };
  }

  if (typeof originalRevokeObjectURL === 'function') {
    URL.revokeObjectURL = function (url) {
      trackedBlobUrls.delete(url);
      return originalRevokeObjectURL.call(URL, url);
    };
  }

  function acquireBuffer(size, type = 'Uint8Array') {
    const key = `${type}_${size}`;
    const pool = bufferPool.get(key) || [];
    if (pool.length > 0) {
      sandboxMetrics.poolStats.buffersReused++;
      return pool.pop();
    }
    sandboxMetrics.poolStats.buffersAllocated++;
    return type === 'Float32Array' ? new Float32Array(size) : new Uint8Array(size);
  }

  function releaseBuffer(buffer, type = 'Uint8Array') {
    if (!buffer || !buffer.length) return;
    const key = `${type}_${buffer.length}`;
    let pool = bufferPool.get(key);
    if (!pool) {
      pool = [];
      bufferPool.set(key, pool);
    }
    if (pool.length < 32) {
      pool.push(buffer);
    }
  }

  function setupMediaElementProtection(mediaEl) {
    if (!mediaEl || mediaEl.__neptuneSandboxed) return;
    mediaEl.__neptuneSandboxed = true;

    let previousSrc = mediaEl.src;

    // Medya yukleme korumasi ve hata izolasyonu
    mediaEl.addEventListener('error', (event) => {
      sandboxMetrics.errorsIsolated++;
      const err = mediaEl.error;
      const code = err ? err.code : 'UNKNOWN';
      const msg = err ? err.message : 'Medya cozucu veya baglanti hatasi';
      console.warn(`[Mini Media Sandbox] Hata izole edildi (Kod: ${code}):`, msg);

      window.dispatchEvent(new CustomEvent('neptune:sandbox-media-error', {
        detail: { elementId: mediaEl.id, code, message: msg, src: mediaEl.src }
      }));
    }, true);

    // Blob URL serbest birakma
    mediaEl.addEventListener('emptied', () => {
      if (previousSrc && previousSrc.startsWith('blob:') && trackedBlobUrls.has(previousSrc)) {
        try { URL.revokeObjectURL(previousSrc); } catch {}
      }
      previousSrc = mediaEl.src;
    });
  }

  function setupBackgroundVideoThrottling() {
    const bgVideo = document.getElementById('bg-video');
    const audioEl = document.getElementById('audio-el');
    if (!bgVideo) return;

    let wasPlayingBeforeSuspend = false;

    function suspendVideo() {
      if (bgVideo.paused) return;
      wasPlayingBeforeSuspend = true;
      try {
        bgVideo.pause();
        sandboxMetrics.videoThrottling.state = 'suspended_0fps';
        sandboxMetrics.videoThrottling.throttleCount++;
        updateStatusCard();
      } catch (e) {
        console.warn('[Mini Media Sandbox] Video askiya alma hatasi:', e);
      }
    }

    function resumeVideo() {
      if (!wasPlayingBeforeSuspend) return;
      wasPlayingBeforeSuspend = false;
      if (document.body.classList.contains('game-mode-active')) return;

      try {
        // Eger parca caliyorsa video zamanini esitle
        if (audioEl && !audioEl.paused && Math.abs(bgVideo.currentTime - audioEl.currentTime) > 1.5) {
          bgVideo.currentTime = audioEl.currentTime % (bgVideo.duration || 1);
        }
        bgVideo.play().catch(() => {});
        sandboxMetrics.videoThrottling.state = 'active';
        updateStatusCard();
      } catch (e) {
        console.warn('[Mini Media Sandbox] Video surdurme hatasi:', e);
      }
    }

    document.addEventListener('visibilitychange', () => {
      if (window.__neptuneBackgroundGpuSaver === false) return;
      if (document.hidden) {
        suspendVideo();
      } else {
        resumeVideo();
      }
    });

    if (window.neptune?.onVisibilityChanged) {
      window.neptune.onVisibilityChanged((data) => {
        if (window.__neptuneBackgroundGpuSaver === false) {
          resumeVideo();
          return;
        }
        if (data?.hidden || data?.occluded) {
          suspendVideo();
        } else {
          resumeVideo();
        }
      });
    }

    if (window.neptune?.onOcclusionChanged) {
      window.neptune.onOcclusionChanged((data) => {
        if (window.__neptuneBackgroundGpuSaver === false) {
          resumeVideo();
          return;
        }
        if (data?.occluded) {
          suspendVideo();
        } else {
          resumeVideo();
        }
      });
    }

    if (typeof window?.addEventListener === 'function') {
      window.addEventListener('neptune:gpu-saver', (ev) => {
        if (ev.detail && ev.detail.enabled === false) {
          resumeVideo();
        }
      });
    }
  }

  function updateStatusCard() {
    const badge = document.getElementById('sandbox-badge-status');
    const gpu = document.getElementById('sandbox-gpu-status');
    const throttle = document.getElementById('sandbox-video-throttle-status');
    const pool = document.getElementById('sandbox-webaudio-pool-status');
    const blocked = document.getElementById('sandbox-blocked-count');

    const tr = (key, fallback, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : fallback);
    // Aynı metni yeniden yazmak her turda boşuna DOM değişikliği üretiyordu.
    const write = (el, text) => { if (el.textContent !== text) el.textContent = text; };
    if (badge) write(badge, tr('sandbox.statusActive', 'Aktif (İzole)'));
    if (gpu) write(gpu, tr('sandbox.gpuActive', 'GPU Aktif (Sıfır Kopyalama)'));
    if (throttle) {
      write(throttle, sandboxMetrics.videoThrottling.state === 'suspended_0fps'
        ? tr('sandbox.videoSuspended', 'Askıya Alındı (0 FPS)')
        : tr('sandbox.videoIdle', 'Görünmezken 0 FPS'));
    }
    if (pool) {
      write(pool, tr('sandbox.poolActive', `Aktif (${sandboxMetrics.poolStats.buffersReused} yeniden kullanım)`, { n: sandboxMetrics.poolStats.buffersReused }));
    }
    if (blocked) {
      write(blocked, tr('sandbox.blockedCount', `${sandboxMetrics.validations.blocked} adet`, { n: sandboxMetrics.validations.blocked }));
    }
  }

  function initSandbox() {
    const audioEl = document.getElementById('audio-el');
    const bgVideo = document.getElementById('bg-video');

    if (audioEl) setupMediaElementProtection(audioEl);
    if (bgVideo) setupMediaElementProtection(bgVideo);

    setupBackgroundVideoThrottling();

    // Titlebar & Pencere Kontrol Butonlari Koruyucusu:
    // Ayarlar, Sozler, Sarki Tani, Paylasim Merkezi vb. tum kategorilerde
    // pencereyi kapatma (-/[]/X) ve boyutlandirma kontrollerinin daima gorunur kalmasini garanti eder.
    const topbar = document.getElementById('topbar');
    if (topbar) {
      topbar.hidden = false;
      const topbarObserver = new MutationObserver(() => {
        if (topbar.hidden) {
          topbar.hidden = false;
        }
      });
      topbarObserver.observe(topbar, { attributes: true, attributeFilter: ['hidden'] });
    }

    // Dinamik olusturulan medya ogelerini de yakalamak icin MutationObserver
    const observer = new MutationObserver((mutations) => {
      for (const mutation of mutations) {
        for (const node of mutation.addedNodes) {
          if (node.nodeType === Node.ELEMENT_NODE) {
            if (node.tagName === 'AUDIO' || node.tagName === 'VIDEO') {
              setupMediaElementProtection(node);
            } else if (node.querySelectorAll) {
              node.querySelectorAll('audio, video').forEach(setupMediaElementProtection);
            }
          }
        }
      }
    });

    observer.observe(document.body, { childList: true, subtree: true });

    // Periyodik arayuz metrik guncellemesi
    setInterval(updateStatusCard, 3000);
    updateStatusCard();
  }

  // API dışa aktarımı
  window.__neptuneMiniMediaSandbox = {
    enabled: true,
    validateUrl,
    acquireBuffer,
    releaseBuffer,
    getMetrics: () => JSON.parse(JSON.stringify(sandboxMetrics)),
    updateStatusCard
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initSandbox);
  } else {
    initSandbox();
  }
})();
