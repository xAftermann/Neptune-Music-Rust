// Neptune Music - Yerel Ses Dosyası Açma ve Güvenli Doğrulama Mantığı
(function () {
  'use strict';
  const tO = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);

  const SUPPORTED_EXTS = new Set(['.mp3', '.ogg', '.wav', '.flac', '.m4a', '.aac', '.opus', '.wma', '.webm']);

  function initLocalAudioOpen() {
    const openBtn = document.getElementById('open-local-files-btn');
    if (openBtn) {
      openBtn.addEventListener('click', async () => {
        if (!window.neptune?.chooseLocalFiles) return;

        openBtn.disabled = true;
        const originalText = openBtn.textContent;
        openBtn.textContent = tO('localOpen.opening');

        try {
          const results = await window.neptune.chooseLocalFiles();
          if (!results || results.length === 0) return;

          const okCount = results.filter((r) => r.ok).length;
          const failCount = results.length - okCount;

          if (okCount > 0 && failCount === 0) {
            // Başarılı
            window.dispatchEvent(new CustomEvent('neptune:library-refresh'));
          } else if (failCount > 0) {
            const firstError = results.find((r) => !r.ok)?.error || tO('localOpen.unsupported');
            alert(`${tO('localOpen.partial', { ok: okCount, fail: failCount })}\n${firstError}`);
          }
        } catch (err) {
          alert(tO('localOpen.error', { msg: err?.message || err }));
        } finally {
          openBtn.disabled = false;
          openBtn.textContent = originalText;
        }
      });
    }

    // Sürükle ve bırak sırasında desteklenmeyen dosyaları uyar
    document.addEventListener('drop', (event) => {
      const files = Array.from(event.dataTransfer?.files || []);
      if (files.length === 0) return;

      const unsupported = files.filter((f) => {
        const name = (f.name || f.path || '').toLowerCase();
        const dotIdx = name.lastIndexOf('.');
        if (dotIdx === -1) return true;
        const ext = name.slice(dotIdx);
        return !SUPPORTED_EXTS.has(ext);
      });

      if (unsupported.length > 0 && unsupported.length === files.length) {
        console.warn('[drop] Desteklenmeyen dosya türü engellendi:', unsupported.map((f) => f.name));
      }
    }, true);
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initLocalAudioOpen);
  } else {
    initLocalAudioOpen();
  }
})();
