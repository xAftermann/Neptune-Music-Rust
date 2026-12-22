(() => {
  const video = document.getElementById('bg-video');
  if (!video) return;
  video.preload = 'metadata';
  video.playsInline = true;
  video.disablePictureInPicture = true;
  let activeSource = video.currentSrc || video.src;
  let switching = false;

  const playWhenReady = () => {
    if (!video.hidden && video.src) video.play().catch(() => {});
  };

  const stabilize = () => {
    const source = video.getAttribute('src') || '';
    if (!source || source === activeSource || switching) return;
    // İlk kaynakta kapatılacak eski video yoktur; baştan yükletmek indirmeyi iki kez başlatırdı.
    if (!activeSource) {
      activeSource = source;
      return;
    }
    activeSource = source;
    switching = true;
    video.pause();
    video.removeAttribute('src');
    video.load();
    requestAnimationFrame(() => {
      video.src = source;
      video.load();
      video.addEventListener('canplay', () => { switching = false; playWhenReady(); }, { once: true });
      setTimeout(() => { switching = false; playWhenReady(); }, 1800);
    });
  };

  new MutationObserver(stabilize).observe(video, { attributes: true, attributeFilter: ['src'] });
  video.addEventListener('loadeddata', playWhenReady);
  video.addEventListener('error', () => { switching = false; });
})();
