// Neptune Music - Otomatik güncelleme arayüzü
(function () {
  'use strict';

  /** "9.0.0" -> "R9", "9.1.0" -> "R9.1": kenar çubuğundaki sürüm etiketiyle aynı biçim. */
  function versionLabel(version) {
    const [major, minor] = String(version || '').replace(/^v/i, '').split('.').map((part) => Number.parseInt(part, 10));
    if (!Number.isFinite(major)) return String(version || '');
    return Number.isFinite(minor) && minor > 0 ? `R${major}.${minor}` : `R${major}`;
  }

  function saveSetting(patch) {
    const api = window.neptune;
    const save = typeof api.setSettings === 'function' ? api.setSettings : api.updateSettings;
    if (typeof save !== 'function') return;
    Promise.resolve(save(patch)).catch((error) => console.warn('[updater] ayar kaydedilemedi:', error?.message || error));
  }

  const tUp = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);

  function initUpdaterUI() {
    if (!window.neptune || typeof window.neptune.checkForUpdates !== 'function') return;

    const checkToggle = document.getElementById('auto-update-check-toggle');
    const downloadToggle = document.getElementById('auto-update-download-toggle');
    const checkBtn = document.getElementById('check-update-btn');
    const installBtn = document.getElementById('install-update-btn');
    const statusBox = document.getElementById('update-status-box');

    if (typeof window.neptune.getSettings === 'function') {
      window.neptune.getSettings().then((cfg) => {
        if (!cfg) return;
        if (checkToggle) checkToggle.checked = cfg.autoUpdateCheck !== false;
        if (downloadToggle) downloadToggle.checked = cfg.autoUpdateDownload === true;
      }).catch(() => {});
    }

    checkToggle?.addEventListener('change', () => saveSetting({ autoUpdateCheck: checkToggle.checked }));
    downloadToggle?.addEventListener('change', () => saveSetting({ autoUpdateDownload: downloadToggle.checked }));

    let lastStatus = null;
    function renderStatus(info) {
      if (!statusBox) return;
      lastStatus = info;
      statusBox.hidden = false;

      const st = info.status;
      const target = versionLabel(info.updateInfo?.version);
      if (st === 'checking') {
        statusBox.textContent = tUp('update.checking');
        statusBox.style.color = '#42b8ff';
      } else if (st === 'available') {
        statusBox.textContent = tUp('update.available', { v: target });
        statusBox.style.color = '#50fa7b';
        if (installBtn) {
          installBtn.style.display = 'inline-block';
          installBtn.disabled = false;
          installBtn.textContent = tUp('update.downloadBtn');
          installBtn.onclick = () => {
            installBtn.disabled = true;
            window.neptune.downloadUpdate().catch((err) => {
              renderStatus({ status: 'error', lastError: err?.message || String(err) });
            });
          };
        }
      } else if (st === 'downloading') {
        statusBox.textContent = tUp('update.downloadingFile');
        statusBox.style.color = '#f1fa8c';
        if (installBtn) {
          installBtn.style.display = 'inline-block';
          installBtn.disabled = true;
          installBtn.textContent = tUp('update.downloadingBtn');
        }
      } else if (st === 'downloaded') {
        statusBox.textContent = tUp('update.downloaded', { v: target });
        statusBox.style.color = '#50fa7b';
        if (installBtn) {
          installBtn.style.display = 'inline-block';
          installBtn.disabled = false;
          installBtn.textContent = tUp('settings.update.installButton');
          installBtn.onclick = () => {
            window.neptune.installUpdate().catch((err) => renderStatus({ status: 'error', lastError: err?.message || String(err) }));
          };
        }
      } else if (st === 'not-available') {
        statusBox.textContent = tUp('update.upToDate', { v: versionLabel(info.currentVersion) });
        statusBox.style.color = '#8be9fd';
        if (installBtn) installBtn.style.display = 'none';
      } else if (st === 'error') {
        statusBox.textContent = tUp('update.error', { msg: info.lastError || tUp('update.unknownError') });
        statusBox.style.color = '#ff5555';
        if (installBtn) installBtn.style.display = 'none';
      }
    }

    if (checkBtn) {
      checkBtn.addEventListener('click', async () => {
        checkBtn.disabled = true;
        renderStatus({ status: 'checking' });
        try {
          const res = await window.neptune.checkForUpdates({ force: true });
          if (res && res.hasUpdate) {
            renderStatus({ status: 'available', updateInfo: res.updateInfo, currentVersion: res.currentVersion });
          } else if (res && res.error) {
            renderStatus({ status: 'error', lastError: res.error, currentVersion: res.currentVersion });
          } else {
            renderStatus({ status: 'not-available', currentVersion: res?.currentVersion });
          }
        } catch (err) {
          renderStatus({ status: 'error', lastError: err?.message || String(err) });
        } finally {
          checkBtn.disabled = false;
        }
      });
    }

    if (typeof window.neptune.onUpdateStatus === 'function') {
      window.neptune.onUpdateStatus((data) => {
        if (data) renderStatus(data);
      });
    }

    if (typeof window.neptune.onUpdateProgress === 'function') {
      window.neptune.onUpdateProgress((prog) => {
        if (!statusBox) return;
        statusBox.hidden = false;
        const mb = (bytes) => (Number(bytes || 0) / (1024 * 1024)).toFixed(1);
        statusBox.textContent = tUp('update.progress', { p: prog.percent, done: mb(prog.transferred), total: mb(prog.total), speed: mb(prog.speed) });
        statusBox.style.color = '#f1fa8c';
      });
    }

    window.addEventListener?.('neptune:language-changed', () => { if (lastStatus) renderStatus(lastStatus); });

    if (typeof window.neptune.getUpdateStatus === 'function') {
      window.neptune.getUpdateStatus().then((st) => {
        if (st && st.status !== 'idle') renderStatus(st);
      }).catch(() => {});
    }
  }

  window.__neptuneUpdaterVersionLabel = versionLabel;

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initUpdaterUI);
  } else {
    initUpdaterUI();
  }
})();
