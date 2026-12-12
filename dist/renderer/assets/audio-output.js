(() => {
  const audio = document.getElementById('audio-el');
  const settings = document.getElementById('view-settings');
  if (!audio || !settings) return;
  const t = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const panel = document.createElement('div');
  panel.className = 'settings-card settings-panel';
  panel.setAttribute('data-category', 'audio');
  panel.setAttribute('data-keywords', 'ses cikis cihazi kulaklik hoparlor output sink');
  panel.style.margin = '18px 0';
  const title = document.createElement('h3'); title.setAttribute('data-i18n', 'audioOutput.title'); title.textContent = window.__neptuneT ? window.__neptuneT('audioOutput.title') : 'Ses Çıkış Cihazı';
  const select = document.createElement('select'); select.setAttribute('aria-label', t('audioOutput.deviceAria')); select.setAttribute('data-i18n-aria', 'audioOutput.deviceAria');
  const status = document.createElement('p'); status.className = 'settings-hint';

  const profileBox = document.createElement('div');
  profileBox.style.marginTop = '12px';
  profileBox.style.display = 'flex';
  profileBox.style.flexDirection = 'column';
  profileBox.style.gap = '8px';

  const delayRow = document.createElement('div');
  delayRow.style.display = 'flex';
  delayRow.style.alignItems = 'center';
  delayRow.style.gap = '10px';
  const delayLabel = document.createElement('span');
  delayLabel.style.fontSize = '12px';
  delayLabel.textContent = t('audioOutput.lyricsDelay'); delayLabel.setAttribute('data-i18n', 'audioOutput.lyricsDelay');
  const delaySlider = document.createElement('input');
  delaySlider.type = 'range';
  delaySlider.min = '0';
  delaySlider.max = '600';
  delaySlider.step = '10';
  delaySlider.value = '0';
  delaySlider.style.flex = '1';
  const delayVal = document.createElement('span');
  delayVal.style.fontSize = '12px';
  delayVal.style.minWidth = '48px';
  delayVal.textContent = '0 ms';
  delayRow.append(delayLabel, delaySlider, delayVal);

  const eqRow = document.createElement('div');
  eqRow.style.display = 'flex';
  eqRow.style.alignItems = 'center';
  eqRow.style.gap = '10px';
  const saveEqBtn = document.createElement('button');
  saveEqBtn.type = 'button';
  saveEqBtn.className = 'folder-btn';
  saveEqBtn.textContent = t('audioOutput.bindEq'); saveEqBtn.setAttribute('data-i18n', 'audioOutput.bindEq');
  const eqInfo = document.createElement('span');
  eqInfo.className = 'settings-hint';
  eqInfo.style.margin = '0';
  eqRow.append(saveEqBtn, eqInfo);

  profileBox.append(delayRow, eqRow);
  panel.append(title, select, profileBox, status);
  settings.appendChild(panel);
  const key = 'neptune-audio-output';
  const profilesKey = 'neptune-device-profiles';
  const BT_HINT_RE = /bluetooth|buds|airpods|wireless|hands-free|headset|wh-|wf-/i;

  function loadProfiles() {
    try {
      const raw = localStorage.getItem(profilesKey);
      const parsed = raw ? JSON.parse(raw) : {};
      return parsed && typeof parsed === 'object' ? parsed : {};
    } catch {
      return {};
    }
  }

  function saveProfiles(map) {
    try { localStorage.setItem(profilesKey, JSON.stringify(map)); } catch {}
  }

  function getDeviceKey(deviceId) {
    return deviceId || 'default';
  }

  function applyDeviceProfile(deviceId, deviceLabel) {
    const devKey = getDeviceKey(deviceId);
    const profiles = loadProfiles();
    let prof = profiles[devKey];
    if (!prof && BT_HINT_RE.test(String(deviceLabel || ''))) {
      prof = { delayMs: 180, eqProfile: null };
      profiles[devKey] = prof;
      saveProfiles(profiles);
    }
    const delayMs = Math.max(0, Math.min(1000, Number(prof?.delayMs) || 0));
    window.__neptuneDeviceLyricsDelayMs = delayMs;
    delaySlider.value = String(delayMs);
    delayVal.textContent = `${delayMs} ms`;
    if (prof?.eqProfile && typeof document.querySelector === 'function') {
      const targetRadio = document.querySelector(`input[name="eq"][value="${prof.eqProfile}"]`);
      if (targetRadio && !targetRadio.checked) {
        targetRadio.checked = true;
        if (typeof Event === 'function') {
          targetRadio.dispatchEvent(new Event('change', { bubbles: true }));
        }
      }
      eqInfo.textContent = t('audioOutput.boundEq', { name: prof.eqProfile });
    } else {
      eqInfo.textContent = t('audioOutput.noEq');
    }
  }

  delaySlider.addEventListener('input', () => {
    const ms = Math.max(0, Math.min(600, Number(delaySlider.value) || 0));
    delayVal.textContent = `${ms} ms`;
    window.__neptuneDeviceLyricsDelayMs = ms;
    const devKey = getDeviceKey(select.value || localStorage.getItem(key) || '');
    const profiles = loadProfiles();
    const cur = profiles[devKey] || {};
    profiles[devKey] = { ...cur, delayMs: ms };
    saveProfiles(profiles);
  });

  saveEqBtn.addEventListener('click', () => {
    const checked = typeof document.querySelector === 'function' ? document.querySelector('input[name="eq"]:checked') : null;
    const eqVal = checked?.value || 'flat';
    const devKey = getDeviceKey(select.value || localStorage.getItem(key) || '');
    const profiles = loadProfiles();
    const cur = profiles[devKey] || {};
    profiles[devKey] = { ...cur, delayMs: Number(delaySlider.value) || 0, eqProfile: eqVal };
    saveProfiles(profiles);
    eqInfo.textContent = t('audioOutput.boundEq', { name: eqVal });
    status.textContent = t('audioOutput.eqLinked', { name: eqVal });
  });

  async function applyOutputDevice(deviceId, targetAudio = audio) {
    const targetId = deviceId || '';
    const promises = [];
    if (targetAudio && typeof targetAudio.setSinkId === 'function') {
      promises.push(targetAudio.setSinkId(targetId).catch(() => {}));
    }
    const ctx = (typeof window !== 'undefined') ? (window.__neptuneAudioCtx || window.__neptuneAudioContext) : null;
    if (ctx && typeof ctx.setSinkId === 'function') {
      promises.push(ctx.setSinkId(targetId).catch(() => {}));
    }
    await Promise.all(promises);
  }

  window.neptuneApplyAudioOutput = async (element) => {
    const selected = localStorage.getItem(key) || '';
    await applyOutputDevice(selected, element || audio);
  };
  async function refresh() {
    const ctx = (typeof window !== 'undefined') ? (window.__neptuneAudioCtx || window.__neptuneAudioContext) : null;
    const sinkSupported = (audio && typeof audio.setSinkId === 'function') || (ctx && typeof ctx.setSinkId === 'function');
    if (!navigator.mediaDevices?.enumerateDevices || !sinkSupported) {
      status.textContent = window.__neptuneT ? window.__neptuneT('audioOutput.unsupported') : 'Bu sistemde uygulama içinden ses çıkışı seçimi desteklenmiyor.';
      select.disabled = true; return;
    }
    const devices = (await navigator.mediaDevices.enumerateDevices()).filter((device) => device.kind === 'audiooutput');
    const selected = localStorage.getItem(key) || '';
    select.replaceChildren();
    const system = document.createElement('option'); system.value = ''; system.setAttribute('data-i18n', 'audioOutput.systemDefault'); system.textContent = window.__neptuneT ? window.__neptuneT('audioOutput.systemDefault') : 'Sistem varsayılanı'; select.appendChild(system);
    for (const [index, device] of devices.entries()) {
      if (!device.deviceId || device.deviceId === 'default') continue;
      const option = document.createElement('option'); option.value = device.deviceId;
      option.textContent = device.label || t('audioOutput.deviceN', { n: index + 1 }); select.appendChild(option);
    }
    if (selected && ![...select.options].some((option) => option.value === selected)) {
      localStorage.removeItem(key); await applyOutputDevice('', audio);
      applyDeviceProfile('', '');
      status.textContent = t('audioOutput.missingDevice');
    } else if (selected) {
      try {
        await applyOutputDevice(selected, audio);
        select.value = selected;
        const matched = devices.find((d) => d.deviceId === selected);
        applyDeviceProfile(selected, matched?.label || '');
      }
      catch (error) { status.textContent = t('audioOutput.selectFailed', { message: error.message }); select.value = ''; }
    } else {
      applyDeviceProfile('', '');
    }
  }
  select.addEventListener('change', async () => {
    try {
      const val = select.value || '';
      await applyOutputDevice(val, audio);
      localStorage.setItem(key, val);
      const selectedOption = select.options?.[select.selectedIndex];
      applyDeviceProfile(val, selectedOption?.textContent || '');
      status.textContent = t('audioOutput.changed');
    }
    catch (error) { status.textContent = t('audioOutput.changeFailed', { message: error.message }); await refresh(); }
  });
  // Dil değişince cihaza bağlı EQ bilgisi seçilen dilde yeniden yazılır.
  window.addEventListener?.('neptune:language-changed', () => {
    const selectedOption = select.options?.[select.selectedIndex];
    applyDeviceProfile(select.value || '', selectedOption?.textContent || '');
  });
  navigator.mediaDevices?.addEventListener?.('devicechange', () => refresh().catch((error) => { status.textContent = error.message; }));
  refresh().catch((error) => { status.textContent = error.message; });
})();
