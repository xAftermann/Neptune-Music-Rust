(() => {
  'use strict';

  const tD = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  let lastReport = null;

  function init() {
    const runBtn = document.getElementById('btn-run-library-doctor');
    const toggleInput = document.getElementById('setting-library-doctor-toggle');

    if (window.neptune?.getSettings && toggleInput) {
      window.neptune.getSettings().then((s) => {
        toggleInput.checked = Boolean(s.libraryDoctorEnabled);
      }).catch(() => {});
    }

    toggleInput?.addEventListener('change', () => {
      const enabled = toggleInput.checked;
      if (window.neptune?.setSettings) {
        window.neptune.setSettings({ libraryDoctorEnabled: enabled });
      }
    });

    runBtn?.addEventListener('click', async () => {
      await executeDoctorScan(true);
    });

    // Ana süreçten gelen otomatik tarama bulgularını dinle
    if (window.neptune?.onLibraryDoctorIssues) {
      window.neptune.onLibraryDoctorIssues((report) => {
        renderDoctorReport(report, false);
      });
    }
  }

  async function executeDoctorScan(isManual = true) {
    const runBtn = document.getElementById('btn-run-library-doctor');
    const resultBox = document.getElementById('library-doctor-result-card');

    if (runBtn) {
      runBtn.disabled = true;
      runBtn.textContent = tD('doctor.scanning');
    }

    if (resultBox) {
      resultBox.hidden = false;
      resultBox.innerHTML = `<div class="doctor-loading">${escapeHtml(tD('doctor.checking'))}</div>`;
    }

    try {
      if (window.neptune?.scanLibraryDoctor) {
        const report = await window.neptune.scanLibraryDoctor();
        renderDoctorReport(report, isManual);
      } else {
        if (resultBox) resultBox.innerHTML = `<div class="doctor-error">${escapeHtml(tD('doctor.unavailable'))}</div>`;
      }
    } catch (err) {
      if (resultBox) resultBox.innerHTML = `<div class="doctor-error">${escapeHtml(tD('doctor.scanError', { msg: err?.message || err }))}</div>`;
    } finally {
      if (runBtn) {
        runBtn.disabled = false;
        runBtn.textContent = tD('settings.libraryDoctor.scanBtn');
      }
    }
  }

  function renderDoctorReport(report, isManual) {
    const resultBox = document.getElementById('library-doctor-result-card');
    if (!resultBox || !report) return;

    lastReport = { report, isManual };
    resultBox.hidden = false;
    const hasIssues = report.issues && report.issues.length > 0;

    const issueItemsHtml = hasIssues
      ? report.issues.map((item) => `
          <div class="doctor-issue-item">
            <div class="doctor-issue-info">
              <span class="doctor-issue-title">${escapeHtml(item.title)}</span>
              <span class="doctor-issue-sub">${escapeHtml(item.artist)} • ${escapeHtml(tD('doctor.status', { s: tD(item.audioStatus === 'missing' ? 'doctor.missing' : 'doctor.corrupt') }))}</span>
            </div>
            ${item.canAutoRepair ? `<span class="doctor-repair-tag">${escapeHtml(tD('doctor.youtubeSource'))}</span>` : `<span class="doctor-manual-tag">${escapeHtml(tD('doctor.localFile'))}</span>`}
          </div>
        `).join('')
      : '';

    resultBox.innerHTML = `
      <div class="doctor-summary-header ${hasIssues ? 'has-issues' : 'all-healthy'}">
        <div class="doctor-summary-title">
          ${escapeHtml(tD(hasIssues ? 'doctor.hasIssues' : 'doctor.healthy'))}
        </div>
        <div class="doctor-summary-metrics">
          <span>${escapeHtml(tD('doctor.total', { n: report.totalTracks }))}</span> • 
          <span>${escapeHtml(tD('doctor.healthyCount', { n: report.healthyCount }))}</span> • 
          <span>${escapeHtml(tD('doctor.brokenCount', { n: report.issues.length }))}</span>
        </div>
      </div>
      ${hasIssues ? `<div class="doctor-issues-list">${issueItemsHtml}</div>` : `<div class="doctor-healthy-note">${escapeHtml(tD('doctor.healthyNote'))}</div>`}
    `;
  }

  function escapeHtml(str) {
    return String(str || '').replace(/[&<>"']/g, (m) => ({
      '&': '&amp;',
      '<': '&lt;',
      '>': '&gt;',
      '"': '&quot;',
      "'": '&#39;'
    })[m]);
  }

  window.__neptuneRunLibraryDoctor = executeDoctorScan;
  window.addEventListener('neptune:language-changed', () => { if (lastReport) renderDoctorReport(lastReport.report, lastReport.isManual); });

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', init);
  } else {
    init();
  }
})();
