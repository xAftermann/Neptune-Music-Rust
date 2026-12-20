// Ana pencere gizli açılır; arka uç pencereyi ancak arayüz ilk karesini çizdikten sonra gösterir.
// Böylece bilgisayar açılışı gibi yavaş anlarda çizilmemiş boş bir pencere görünmez.
(function () {
  'use strict';
  let sent = false;

  function send() {
    if (sent) return;
    sent = true;
    try {
      if (window.neptune && typeof window.neptune.windowReady === 'function') {
        window.neptune.windowReady();
      }
    } catch (_) {
      // Sinyal gitmezse arka uç kısa süre sonra pencereyi kendisi gösterir.
    }
  }

  function afterLoad() {
    // Gizli pencerede kare üretilmeyebilir; zamanlayıcı bu durumda sinyali yine de gönderir.
    setTimeout(send, 1200);
    requestAnimationFrame(() => requestAnimationFrame(send));
  }

  if (document.readyState === 'complete') {
    afterLoad();
  } else {
    window.addEventListener('load', afterLoad, { once: true });
  }
})();
