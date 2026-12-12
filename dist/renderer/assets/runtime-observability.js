(() => {
  const report = (message) => {
    try { window.neptune?.reportRendererError?.(String(message || 'Bilinmeyen arayüz hatası')); } catch {}
  };
  window.addEventListener('error', (event) => report(event.error?.stack || event.message));
  window.addEventListener('unhandledrejection', (event) => report(event.reason?.stack || event.reason));
  window.addEventListener('load', () => {
    const navigation = performance.getEntriesByType('navigation')[0];
    if (navigation) window.neptune?.recordRendererMetric?.('renderer.startup', navigation.duration);
  }, { once: true });

  // Kapak resimlerinin ve gorsellerin fareyle suruklenmesini (hayalet gorsel / ghost drag) engelle
  window.addEventListener('dragstart', (event) => {
    if (event.target && (event.target.tagName === 'IMG' || event.target.tagName === 'A') && !event.target.closest('[draggable="true"]')) {
      event.preventDefault();
    }
  }, false);
})();
