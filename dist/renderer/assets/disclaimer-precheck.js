// Yasal bildirim daha önce kabul edildiyse açılış perdesi ilk çizimden önce gizlenir.
// CSP satır içi betiğe izin vermediği için bu kontrol ayrı dosyadadır ve <head> içinde
// defer/async olmadan yüklenir; böylece <body> çizilmeden önce çalışır.
try {
  if (localStorage.getItem('neptune_disclaimer_accepted') === 'true') {
    document.documentElement.classList.add('disclaimer-accepted');
  }
} catch (_) {}
