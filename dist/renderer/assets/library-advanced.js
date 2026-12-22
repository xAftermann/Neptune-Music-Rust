(() => {
  const tx = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const safe = (v) => String(v ?? '').replace(/[<>&"]/g, (c) => ({ '<': '&lt;', '>': '&gt;', '&': '&amp;', '"': '&quot;' }[c]));

  function renderDuplicateGroups(container, groups) {
    if (!groups || !groups.length) {
      container.innerHTML = `<div class="settings-hint">${safe(tx('dup.none'))}</div>`;
      return;
    }
    container.innerHTML = groups.map((g, i) => `
      <div style="display:flex;align-items:center;justify-content:space-between;gap:10px;padding:6px 8px;background:rgba(255,255,255,0.04);border-radius:8px;">
        <span>${safe(tx('dup.group', { n: i + 1, titles: g.map((t) => t.title).join(', ') }))}</span>
        <button class="folder-btn" data-keep="${safe(g[0].id)}" data-remove="${safe(g.slice(1).map((t) => t.id).join(','))}">${safe(tx('dup.merge'))}</button>
      </div>
    `).join('');
  }

  function bindDuplicateMerge(container) {
    container.addEventListener('click', async (e) => {
      const btn = e.target?.closest?.('[data-keep]') || (e.target?.dataset?.keep ? e.target : null);
      if (!btn || !btn.dataset?.keep) return;
      if (!(await (window.__neptuneConfirm || window.confirm)(tx('dup.confirm')))) return;
      btn.disabled = true;
      try {
        await window.neptune.mergeDuplicateTracks(btn.dataset.keep, btn.dataset.remove.split(','));
      } catch (error) {
        // Önceden hata sessizce yutuluyor, düğme takılı kalıyordu.
        btn.disabled = false;
        btn.title = error?.message || String(error);
        return;
      }
      btn.textContent = tx('dup.merged');
      window.dispatchEvent(new CustomEvent('neptune:library-refresh'));
      window.dispatchEvent(new CustomEvent('neptune:playlists-refresh'));
    });
  }

  function initLibraryAndPlaylistTools() {
    const dupBtn = document.getElementById('library-duplicates-btn');
    const dupPanel = document.getElementById('library-duplicates-panel');
    if (dupBtn && dupPanel && !dupBtn.dataset.bound) {
      dupBtn.dataset.bound = '1';
      bindDuplicateMerge(dupPanel);
      dupBtn.addEventListener('click', async () => {
        if (!dupPanel.hidden) {
          dupPanel.hidden = true;
          return;
        }
        dupPanel.hidden = false;
        dupPanel.innerHTML = `<div class="settings-hint">${safe(tx('dup.scanning'))}</div>`;
        try {
          const scan = await window.neptune.scanLibrary();
          renderDuplicateGroups(dupPanel, scan?.duplicates || []);
        } catch (err) {
          dupPanel.innerHTML = `<div class="settings-hint">${safe(err?.message || err)}</div>`;
        }
      });
    }

    const ruleToggleBtn = document.getElementById('smart-rule-toggle-btn');
    const ruleDrawer = document.getElementById('smart-rule-drawer');
    if (ruleToggleBtn && ruleDrawer && !ruleToggleBtn.dataset.bound) {
      ruleToggleBtn.dataset.bound = '1';
      const tt = (key) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key) : key);
      ruleDrawer.innerHTML = `
        <input id="pl-rule-name" type="text" placeholder="${tt('smartRule.namePh')}" data-i18n-placeholder="smartRule.namePh" style="min-width:160px;">
        <select id="pl-rule-field" class="folder-btn">
          <option value="artist" data-i18n="smartRule.artist">${tt('smartRule.artist')}</option>
          <option value="title" data-i18n="smartRule.title">${tt('smartRule.title')}</option>
          <option value="source" data-i18n="smartRule.source">${tt('smartRule.source')}</option>
          <option value="addedAt" data-i18n="smartRule.addedAt">${tt('smartRule.addedAt')}</option>
        </select>
        <select id="pl-rule-op" class="folder-btn">
          <option value="contains" data-i18n="smartRule.contains">${tt('smartRule.contains')}</option>
          <option value="equals" data-i18n="smartRule.equals">${tt('smartRule.equals')}</option>
          <option value="before" data-i18n="smartRule.before">${tt('smartRule.before')}</option>
          <option value="after" data-i18n="smartRule.after">${tt('smartRule.after')}</option>
        </select>
        <input id="pl-rule-value" type="text" placeholder="${tt('smartRule.valuePh')}" data-i18n-placeholder="smartRule.valuePh" style="min-width:140px;">
        <button id="pl-rule-save" class="folder-btn" type="button" data-i18n="smartRule.save">${tt('smartRule.save')}</button>
        <div id="pl-rule-list" style="width:100%;display:flex;flex-wrap:wrap;gap:6px;margin-top:4px;"></div>
      `;

      async function refreshRulePills() {
        const listEl = ruleDrawer.querySelector('#pl-rule-list');
        if (!listEl || !window.neptune?.getSmartPlaylists) return;
        try {
          const data = await window.neptune.getSmartPlaylists();
          const custom = Array.isArray(data?.custom) ? data.custom : [];
          listEl.innerHTML = custom.map((r) => `
            <span style="display:inline-flex;align-items:center;gap:6px;padding:4px 10px;background:rgba(255,255,255,0.06);border-radius:999px;font-size:12px;">
              ${safe(r.name)} (${safe(r.tracks?.length || 0)})
              <button type="button" data-remove-rule="${safe(r.id)}" style="background:none;border:none;color:#f87171;cursor:pointer;font-weight:700;">x</button>
            </span>
          `).join('');
        } catch {}
      }

      ruleDrawer.addEventListener('click', async (e) => {
        const rmId = e.target?.dataset?.removeRule;
        if (rmId && window.neptune?.removeSmartPlaylistRule) {
          await window.neptune.removeSmartPlaylistRule(rmId);
          await refreshRulePills();
          window.dispatchEvent(new CustomEvent('neptune:playlists-refresh'));
        }
      });

      ruleDrawer.querySelector('#pl-rule-save')?.addEventListener('click', async () => {
        const name = ruleDrawer.querySelector('#pl-rule-name').value.trim();
        const field = ruleDrawer.querySelector('#pl-rule-field').value;
        const operator = ruleDrawer.querySelector('#pl-rule-op').value;
        const value = ruleDrawer.querySelector('#pl-rule-value').value.trim();
        if (!name || !value) return;
        await window.neptune.saveSmartPlaylistRule({ name, field, operator, value });
        ruleDrawer.querySelector('#pl-rule-name').value = '';
        ruleDrawer.querySelector('#pl-rule-value').value = '';
        await refreshRulePills();
        window.dispatchEvent(new CustomEvent('neptune:playlists-refresh'));
      });

      ruleToggleBtn.addEventListener('click', async () => {
        ruleDrawer.hidden = !ruleDrawer.hidden;
        if (!ruleDrawer.hidden) await refreshRulePills();
      });
    }
  }

  const add = async () => {
    initLibraryAndPlaylistTools();
    const grid = document.querySelector('#view-beta-center .beta-grid');
    if (!grid || document.getElementById('smart-rule-card')) return;
    const duplicates = document.createElement('div');
    duplicates.className = 'beta-card';
    const esc = safe;
    duplicates.innerHTML = `<h3 data-i18n="dup.title">${esc(tx('dup.title'))}</h3><button class="folder-btn" id="dup-scan" data-i18n="dup.scan">${esc(tx('dup.scan'))}</button><div id="dup-results" class="beta-output"></div>`;
    grid.appendChild(duplicates);
    duplicates.querySelector('#dup-scan').onclick = async () => {
      const results = duplicates.querySelector('#dup-results');
      results.textContent = tx('dup.scanning');
      try {
        const scan = await window.neptune.scanLibrary();
        renderDuplicateGroups(results, scan?.duplicates || []);
      } catch (error) { results.textContent = error?.message || String(error); }
    };
    bindDuplicateMerge(duplicates);
    const rules = document.createElement('div');
    rules.id = 'smart-rule-card';
    rules.className = 'beta-card';
    rules.innerHTML = `<h3 data-i18n="smartRule.cardTitle">${esc(tx('smartRule.cardTitle'))}</h3><input id="rule-name" data-i18n-placeholder="smartRule.namePh" placeholder="${esc(tx('smartRule.namePh'))}"><select id="rule-field"><option value="artist" data-i18n="smartRule.artist">${esc(tx('smartRule.artist'))}</option><option value="title" data-i18n="smartRule.title">${esc(tx('smartRule.title'))}</option><option value="source" data-i18n="smartRule.source">${esc(tx('smartRule.source'))}</option><option value="addedAt" data-i18n="smartRule.addedAt">${esc(tx('smartRule.addedAt'))}</option></select><select id="rule-op"><option value="contains" data-i18n="smartRule.contains">${esc(tx('smartRule.contains'))}</option><option value="equals" data-i18n="smartRule.equals">${esc(tx('smartRule.equals'))}</option><option value="before" data-i18n="smartRule.before">${esc(tx('smartRule.before'))}</option><option value="after" data-i18n="smartRule.after">${esc(tx('smartRule.after'))}</option></select><input id="rule-value" data-i18n-placeholder="smartRule.valuePh" placeholder="${esc(tx('smartRule.valuePh'))}"><button class="folder-btn" id="rule-save" data-i18n="smartRule.save">${esc(tx('smartRule.save'))}</button><pre class="beta-output" id="rule-output"></pre>`;
    grid.appendChild(rules);
    rules.querySelector('#rule-save').onclick = async () => {
      try {
      await window.neptune.saveSmartPlaylistRule({
        name: rules.querySelector('#rule-name').value,
        field: rules.querySelector('#rule-field').value,
        operator: rules.querySelector('#rule-op').value,
        value: rules.querySelector('#rule-value').value
      });
      rules.querySelector('#rule-output').textContent = JSON.stringify((await window.neptune.getSmartPlaylists()).custom, null, 2);
      window.dispatchEvent(new CustomEvent('neptune:playlists-refresh'));
      } catch (error) { rules.querySelector('#rule-output').textContent = error?.message || String(error); }
    };
  };
  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', add);
  } else {
    add();
  }
  // Kart eklenince yoklama biter.
  const timer = setInterval(() => {
    add();
    if (document.getElementById('smart-rule-card')) clearInterval(timer);
  }, 1000);
})();
