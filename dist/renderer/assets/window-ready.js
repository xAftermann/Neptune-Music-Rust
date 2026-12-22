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

  function afterDraw() {
    // Gizli pencerede kare üretilmeyebilir; zamanlayıcı bu durumda sinyali yine de gönderir.
    setTimeout(send, 400);
    // Kare geri çağrısı boyamadan önce çalışır; ardından gelen ilk görev ise boyamadan sonradır.
    requestAnimationFrame(() => setTimeout(send, 0));
  }

  // Sayfanın load olayı beklenmez: o olay internetteki kapaklar ve arka plan videosu inene kadar gelmez,
  // yavaş bağlantıda pencere saniyelerce açılmazdı. Ayarların ve kitaplığın ekrana gelmesi yeterlidir.
  function afterParsed() {
    const cap = new Promise((resolve) => { setTimeout(resolve, 1500); });
    Promise.race([Promise.resolve(window.__neptuneFirstScreen).catch(() => {}), cap]).then(afterDraw);
  }

  if (document.readyState === 'complete') {
    afterParsed();
  } else {
    document.addEventListener('DOMContentLoaded', afterParsed, { once: true });
  }
})();
