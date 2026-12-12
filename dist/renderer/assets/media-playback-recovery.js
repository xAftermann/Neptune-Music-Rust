(() => {
  const audio = document.getElementById('audio-el');
  const video = document.getElementById('bg-video');
  if (!audio || !window.neptune) return;

  const converted = new Map();
  let recovering = false;
  // Dosyası olmayan şarkılar art arda atlanır; hepsi eksikse sıra sonsuza dek dönmesin.
  const MAX_MISSING_SKIPS = 5;
  let missingSkips = 0;
  audio.addEventListener('playing', () => { missingSkips = 0; });

  const TEXT = {
    tr: {
      missing: (t) => `"${t}" çalınamadı: dosyası bulunamadı. Sıradaki şarkıya geçiliyor.`,
      unreachable: (t) => `"${t}" çalınamadı: dosyanın bulunduğu klasöre ya da diske ulaşılamıyor. Sıradaki şarkıya geçiliyor.`,
      stopped: (n) => `Art arda ${n} şarkının dosyası bulunamadı, çalma durduruldu.`
    },
    en: {
      missing: (t) => `Couldn't play "${t}": its file was not found. Skipping to the next song.`,
      unreachable: (t) => `Couldn't play "${t}": its folder or drive is not reachable. Skipping to the next song.`,
      stopped: (n) => `${n} songs in a row have missing files, playback stopped.`
    },
    hu: {
      missing: (t) => `A(z) "${t}" nem játszható le: a fájl nem található. Ugrás a következő dalra.`,
      unreachable: (t) => `A(z) "${t}" nem játszható le: a mappa vagy a meghajtó nem érhető el. Ugrás a következő dalra.`,
      stopped: (n) => `${n} egymást követő dal fájlja hiányzik, a lejátszás leállt.`
    },
    ru: {
      missing: (t) => `Не удалось воспроизвести «${t}»: файл не найден. Переход к следующей песне.`,
      unreachable: (t) => `Не удалось воспроизвести «${t}»: папка или диск недоступны. Переход к следующей песне.`,
      stopped: (n) => `Файлы ${n} песен подряд не найдены, воспроизведение остановлено.`
    }
  };
  const say = (key, arg) => {
    const dict = TEXT[document.documentElement.lang] || TEXT.tr;
    const message = dict[key](arg);
    if (typeof window.showToast === 'function') window.showToast(message, 'error');
    else console.warn(message);
  };

  const isMissingError = (message) => /bulunamadı|no such file|silin/i.test(String(message || ''));

  // Dosya taşınmışsa yeni yolunu kullanır; bulunamazsa nedenini söyleyip sıradakine geçer.
  // Dosya aslında yerindeyse false döner: hata eksik dosyadan değildir.
  const handleMissing = async (track) => {
    const outcome = await window.neptune.locateMissingTrack?.(track.id).catch(() => null);
    if (outcome?.status === 'present') return false;
    if (outcome?.status === 'relocated' && outcome.filePath) {
      track.filePath = outcome.filePath;
      if (outcome.filePath8D) track.filePath8D = outcome.filePath8D;
      if (outcome.videoPath) track.videoPath = outcome.videoPath;
      audio.src = window.neptune.toFileUrl(outcome.filePath);
      audio.load();
      await audio.play().catch(() => {});
      return true;
    }
    missingSkips += 1;
    if (missingSkips >= MAX_MISSING_SKIPS) {
      missingSkips = 0;
      audio.pause();
      say('stopped', MAX_MISSING_SKIPS);
      return true;
    }
    say(outcome?.status === 'unreachable' ? 'unreachable' : 'missing', track.title || '?');
    document.getElementById('next-btn')?.click();
    return true;
  };

  audio.addEventListener('error', async () => {
    const track = window.__neptuneCurrentTrack;
    if (recovering || !track || track.streaming || !track.filePath) return;
    const source = track.filePath8D && track.use8D ? track.filePath8D : track.filePath;
    if (!source || /^https?:\/\//i.test(source)) return;
    recovering = true;
    try {
      const cached = converted.get(source) || await window.neptune.prepareCompatibleTrack(track.id);
      converted.set(source, cached);
      audio.src = window.neptune.toFileUrl(cached);
      audio.load();
      await audio.play();
    } catch (error) {
      // Eksik dosya uygulama hatası değildir; Hata Bildirimi'ne değil kullanıcıya anlatılır.
      const handled = isMissingError(error?.message) && await handleMissing(track);
      if (!handled) window.neptune.reportRendererError(`Ses dosyası uyumlu biçime dönüştürülemedi: ${error?.message}`);
    } finally {
      recovering = false;
    }
  });

  if (video) {
    // Seçilen yerleşik arka plan henüz indirilemediyse (sunucuda yok, internet yok) ekran boş
    // kalıyordu. Varsayılan arka plan diskteyse onunla devam edilir; o da yoksa eskisi gibi gizlenir.
    const BG_TEXT = {
      tr: 'Bu arka plan videosu indirilemedi; varsayılan arka plan gösteriliyor.',
      en: 'This background video could not be downloaded; showing the default background.',
      hu: 'Ez a háttérvideó nem tölthető le; az alapértelmezett háttér látható.',
      ru: 'Не удалось загрузить это фоновое видео; показан фон по умолчанию.'
    };
    const toldAbout = new Set();
    video.addEventListener('error', () => {
      const failed = video.currentSrc || video.getAttribute('src') || '';
      const fallback = window.__neptuneBackgroundUrls?.default || '';
      // Yalnızca diskteki varsayılan videoya dönülür; o da yüklenemezse döngüye girilmez.
      if (video.dataset.trackVideo !== '1' && fallback.includes('/__media/') && failed && failed !== fallback) {
        video.style.display = '';
        const image = document.getElementById('bg-image');
        if (image) image.hidden = true;
        video.src = fallback;
        video.play().catch(() => {});
        if (!toldAbout.has(failed) && typeof window.showToast === 'function') {
          toldAbout.add(failed);
          window.showToast(BG_TEXT[document.documentElement.lang] || BG_TEXT.tr, 'info');
        }
        return;
      }
      video.pause();
      video.removeAttribute('src');
      video.load();
      video.style.display = 'none';
      const image = document.getElementById('bg-image');
      if (image) image.hidden = false;
    });
  }
})();
