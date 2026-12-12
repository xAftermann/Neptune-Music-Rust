(() => {
  const tx = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const esc = (v) => String(v ?? '').replace(/[<>&"]/g, (c) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;' }[c]));
  let timer = null;
  const add = async () => {
    const card = document.querySelector('#view-beta-center [data-card="models"]');
    if (!card) return;
    if (document.getElementById('ai-performance')) {
      if (timer) clearInterval(timer);
      timer = null;
      return;
    }
    const s = await window.neptune.getSettings();
    const box = document.createElement('div');
    box.id = 'ai-performance';
    box.innerHTML = `<div class="appearance-row"><label data-i18n="ai.whisperModel">${esc(tx('ai.whisperModel'))}</label><select id="ai-model"><option value="base">Base (1.2 GB RAM / 1 GB VRAM)</option><option value="large-v3-turbo">Medium (3.5 GB RAM / 2 GB VRAM)</option><option value="large-v3">Large v3 (6 GB RAM / 4 GB VRAM)</option></select><button id="ai-model-download" data-i18n="ai.prepareSelected">${esc(tx('ai.prepareSelected'))}</button></div><label class="format-option"><input id="ai-low-power" type="checkbox" ${s.aiLowPower ? 'checked' : ''}><div><strong data-i18n="ai.lowPower">${esc(tx('ai.lowPower'))}</strong><span data-i18n="ai.lowPowerDesc">${esc(tx('ai.lowPowerDesc'))}</span></div></label><div class="appearance-row"><label data-i18n="ai.concurrency">${esc(tx('ai.concurrency'))}</label><select id="ai-concurrency"><option value="1" data-i18n="ai.recommended">${esc(tx('ai.recommended'))}</option><option value="2">2</option></select></div>`;
    card.appendChild(box);
    const model = box.querySelector('#ai-model');
    model.value = s.aiModel || 'large-v3-turbo';
    box.querySelector('#ai-concurrency').value = String(s.aiConcurrency || 1);
    model.onchange = e => window.neptune.setSettings({ aiModel: e.target.value, aiModelChosen: true });
    box.querySelector('#ai-model-download').onclick = async (event) => {
      const btn = event.currentTarget;
      btn.disabled = true;
      try {
        await window.neptune.setSettings({ aiModel: model.value, aiModelChosen: true });
        await window.neptune.preloadAiModels(['whisper'], model.value);
      } catch (error) {
        // Hata önceden yakalanmıyordu; Beta Merkezi'nin model çıktısında göster.
        card.querySelector('#model-output')?.insertAdjacentHTML('afterbegin', `<div class="beta-error">${esc(error?.message || error)}</div>`);
      } finally { btn.disabled = false; }
    };
    box.querySelector('#ai-low-power').onchange = e => window.neptune.setSettings({ aiLowPower: e.target.checked });
    box.querySelector('#ai-concurrency').onchange = e => window.neptune.setSettings({ aiConcurrency: Number(e.target.value) });
  };
  timer = setInterval(add, 500);
  add();
})();
