// Uygulamanın bütün müzik sesi bu ortak çıkıştan geçer: ses kartından hemen önce sınırlayıcı durur.
(function () {
  'use strict';

  window.__neptuneCreateOutput = function (ctx) {
    const bus = ctx.createGain();
    bus.connect(ctx.destination);
    window.__neptuneAudioOut = bus;
    if (!ctx.audioWorklet || typeof window.AudioWorkletNode !== 'function') return bus;

    ctx.audioWorklet
      .addModule(new URL('./assets/limiter-worklet.js', document.baseURI).href)
      .then(() => {
        const limiter = new window.AudioWorkletNode(ctx, 'neptune-limiter', { outputChannelCount: [2], channelCount: 2, channelCountMode: 'explicit' });
        limiter.connect(ctx.destination);
        bus.connect(limiter);
        bus.disconnect(ctx.destination);
        // İşlemci çökerse ses kesilmesin: doğrudan çıkışa dönülür.
        limiter.onprocessorerror = () => {
          bus.disconnect();
          bus.connect(ctx.destination);
        };
        window.__neptuneLimiter = limiter;
      })
      .catch((error) => console.warn('[Ses] Sınırlayıcı yüklenemedi:', error));
    return bus;
  };
})();
