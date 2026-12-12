(() => {
  'use strict';

  const tP = (key, vars) => (typeof window !== 'undefined' && typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);
  const globalListeners = new Map();
  const installedStyles = new Map();
  const visualizers = new Map();
  const activePluginInstances = new Map();
  const pluginSettingsMap = new Map();
  const settingsChangeListeners = new Map();
  const pendingScriptLoads = new Map();
  const pendingPluginCancels = new Map();

  function shieldSecurityAndSharing() {
    if (typeof window === 'undefined' || !window.neptune) return;
    const protectedMethods = [
      'shareCenterGenerateCode',
      'shareCenterGenerateTrackCode',
      'shareCenterParseCode',
      'shareCenterImportCode',
      'shareCenterFormatSocial',
      'shareCenterExportFile',
      'shareCenterImportFileDialog',
      'mediaSandboxValidate',
      'mediaSandboxGetMetrics'
    ];

    for (const method of protectedMethods) {
      if (typeof window.neptune[method] === 'function') {
        try {
          Object.defineProperty(window.neptune, method, {
            writable: false,
            configurable: false
          });
        } catch {}
      }
    }
  }

  const NeptunePluginAPI = {
    version: '1.3.0',

    on(event, callback) {
      if (!globalListeners.has(event)) globalListeners.set(event, new Set());
      globalListeners.get(event).add(callback);
    },

    off(event, callback) {
      if (globalListeners.has(event)) {
        globalListeners.get(event).delete(callback);
      }
    },

    emit(event, data) {
      if (!globalListeners.has(event)) return;
      for (const cb of Array.from(globalListeners.get(event))) {
        try {
          cb(data);
        } catch (err) {
          console.error(`[PluginEngine] Eklenti olay hatası (${event}):`, err);
        }
      }
    },

    addCustomStyle(cssText, styleKey = 'anonymous-plugin', pluginId = null) {
      if (!cssText || typeof document === 'undefined') return;
      const ownerId = pluginId || styleKey;
      let styleEl = installedStyles.get(styleKey);
      if (!styleEl || !styleEl.isConnected) {
        styleEl = document.createElement('style');
        styleEl.setAttribute('data-neptune-plugin-style', ownerId);
        styleEl.setAttribute('data-neptune-style-key', styleKey);
        document.head.appendChild(styleEl);
        installedStyles.set(styleKey, styleEl);
      }
      styleEl.textContent = cssText;
    },

    removeCustomStyle(pluginId) {
      if (!pluginId || typeof document === 'undefined') return;
      for (const [key, el] of Array.from(installedStyles.entries())) {
        if (key === pluginId || key.startsWith(`${pluginId}__`)) {
          if (el && el.parentNode) el.remove();
          installedStyles.delete(key);
        }
      }
      const existing = document.querySelectorAll(`style[data-neptune-plugin-style="${pluginId}"]`);
      existing.forEach((el) => el.remove());
    },

    getCurrentTrack() {
      return (typeof window !== 'undefined' && window.__neptuneCurrentTrack) || null;
    },

    getAudioNodes() {
      return (typeof window !== 'undefined' && window.__neptuneAudioNodes) || null;
    },

    getAudioContext() {
      return (typeof window !== 'undefined' && (window.__neptuneAudioContext || window.__neptuneAudioCtx)) || null;
    },

    registerVisualizer(id, renderFn) {
      if (typeof renderFn === 'function') {
        visualizers.set(id, renderFn);
      }
    },

    showToast(message, type = 'info') {
      if (typeof document === 'undefined') return;
      const toastContainer = document.getElementById('toast-container');
      if (!toastContainer) return;
      const toast = document.createElement('div');
      toast.className = `toast ${type}`;
      toast.textContent = String(message || '');
      toastContainer.appendChild(toast);
      setTimeout(() => toast.remove(), 4000);
    },

    getActivePlugins() {
      return Array.from(activePluginInstances.keys());
    },

    isPluginActive(id) {
      return activePluginInstances.has(id);
    }
  };

  // Eklenti betiği yüklenirken yalnızca motorun eklediği <script> kaydolabilir ve bunu bir kez yapabilir.
  function registerPluginScript(factory) {
    const script = typeof document !== 'undefined' ? document.currentScript : null;
    const pending = script ? pendingScriptLoads.get(script) : null;
    if (!pending || pending.factory || typeof factory !== 'function') {
      console.warn('[PluginEngine] Beklenmeyen eklenti betiği kaydı reddedildi.');
      return;
    }
    pending.factory = factory;
  }

  if (typeof window !== 'undefined') {
    window.NeptunePluginAPI = NeptunePluginAPI;
    Object.defineProperty(window, '__neptunePluginRegister', {
      value: registerPluginScript,
      writable: false,
      configurable: false
    });
    shieldSecurityAndSharing();
  }

  // Betiği CSP ile uyumlu biçimde aynı kökenden yükler. Yükleme iptal edilirse null döner.
  function loadPluginFactory(plugin) {
    return new Promise((resolve, reject) => {
      const script = document.createElement('script');
      const pending = { factory: null };
      let settled = false;

      const finish = (settle, value) => {
        if (settled) return;
        settled = true;
        pendingScriptLoads.delete(script);
        pendingPluginCancels.delete(plugin.id);
        script.remove();
        settle(value);
      };

      pendingScriptLoads.set(script, pending);
      pendingPluginCancels.set(plugin.id, () => finish(resolve, null));
      script.onload = () => {
        if (pending.factory) finish(resolve, pending.factory);
        else finish(reject, new Error(tP('plugins.scriptParseError')));
      };
      script.onerror = () => finish(reject, new Error(tP('plugins.scriptLoadError')));
      script.setAttribute('data-neptune-plugin-script', plugin.id);
      script.src = `/__plugin/${encodeURIComponent(plugin.id)}.js`;
      document.head.appendChild(script);
    });
  }

  function deactivatePlugin(pluginId) {
    if (!pluginId) return;
    const cancelLoad = pendingPluginCancels.get(pluginId);
    if (cancelLoad) cancelLoad();
    const instance = activePluginInstances.get(pluginId);
    if (instance) {
      for (const cleanup of instance.cleanupFns) {
        try {
          cleanup();
        } catch (err) {
          console.warn(`[PluginEngine] "${pluginId}" temizleme hatası:`, err);
        }
      }
      activePluginInstances.delete(pluginId);
    }

    settingsChangeListeners.delete(pluginId);
    visualizers.delete(pluginId);
    NeptunePluginAPI.removeCustomStyle(pluginId);
    if (typeof document !== 'undefined') {
      const elements = document.querySelectorAll(`[data-plugin-id="${pluginId}"]`);
      elements.forEach((el) => el.remove());
    }
  }

  async function activatePlugin(plugin) {
    if (!plugin || !plugin.id) return false;
    deactivatePlugin(plugin.id);

    const cleanupFns = [];
    const localListeners = new Map();
    let customStyleCounter = 0;

    if (plugin.currentSettings) {
      pluginSettingsMap.set(plugin.id, plugin.currentSettings);
    }

    const registerScopedListener = (event, handler) => {
      if (typeof handler !== 'function') return;
      NeptunePluginAPI.on(event, handler);
      if (!localListeners.has(event)) localListeners.set(event, []);
      localListeners.get(event).push(handler);
      cleanupFns.push(() => NeptunePluginAPI.off(event, handler));
    };

    const registerScopedStyle = (cssText, customKey) => {
      const key = customKey || `${plugin.id}__inline_${++customStyleCounter}`;
      NeptunePluginAPI.addCustomStyle(cssText, key, plugin.id);
      cleanupFns.push(() => NeptunePluginAPI.removeCustomStyle(plugin.id));
    };

    const context = {
      id: plugin.id,
      name: plugin.name,
      version: plugin.version,
      author: plugin.author || null,

      on(event, handler) {
        registerScopedListener(event, handler);
      },

      off(event, handler) {
        NeptunePluginAPI.off(event, handler);
      },

      addStyle(cssText) {
        registerScopedStyle(cssText);
      },

      mountUI(targetOrSelector, element) {
        if (!element || typeof document === 'undefined') return;
        element.setAttribute('data-plugin-id', plugin.id);
        const parent = typeof targetOrSelector === 'string'
          ? document.querySelector(targetOrSelector)
          : targetOrSelector;
        if (parent) {
          parent.appendChild(element);
          cleanupFns.push(() => {
            if (element.parentNode) element.remove();
          });
        }
      },

      setThemeProperty(name, value) {
        if (typeof document !== 'undefined') {
          const prev = document.documentElement.style.getPropertyValue(name);
          document.documentElement.style.setProperty(name, value);
          cleanupFns.push(() => {
            if (prev) document.documentElement.style.setProperty(name, prev);
            else document.documentElement.style.removeProperty(name);
          });
        }
      },

      getSettings() {
        return Object.assign({}, pluginSettingsMap.get(plugin.id) || plugin.currentSettings || {});
      },

      onSettingsChange(handler) {
        if (typeof handler !== 'function') return;
        if (!settingsChangeListeners.has(plugin.id)) {
          settingsChangeListeners.set(plugin.id, new Set());
        }
        settingsChangeListeners.get(plugin.id).add(handler);
        cleanupFns.push(() => {
          if (settingsChangeListeners.has(plugin.id)) {
            settingsChangeListeners.get(plugin.id).delete(handler);
          }
        });
      },

      openSettings() {
        showPluginSettingsModal(plugin);
      },

      getCurrentTrack: NeptunePluginAPI.getCurrentTrack,
      getAudioNodes: NeptunePluginAPI.getAudioNodes,
      getAudioContext: NeptunePluginAPI.getAudioContext,
      showToast: NeptunePluginAPI.showToast,

      onDeactivate(fn) {
        if (typeof fn === 'function') cleanupFns.push(fn);
      }
    };

    const scopedAPI = Object.assign({}, NeptunePluginAPI, {
      on(event, handler) {
        registerScopedListener(event, handler);
      },
      addCustomStyle(cssText, id) {
        registerScopedStyle(cssText, id ? `${plugin.id}__${id}` : undefined);
      },
      removeCustomStyle() {
        NeptunePluginAPI.removeCustomStyle(plugin.id);
      }
    });

    if (plugin.styleContent) {
      NeptunePluginAPI.addCustomStyle(plugin.styleContent, `${plugin.id}__manifest`, plugin.id);
      cleanupFns.push(() => NeptunePluginAPI.removeCustomStyle(plugin.id));
    }

    const instance = {
      id: plugin.id,
      name: plugin.name,
      cleanupFns
    };
    activePluginInstances.set(plugin.id, instance);

    if (plugin.scriptContent) {
      let factory;
      try {
        factory = await loadPluginFactory(plugin);
      } catch (loadErr) {
        console.error(`[PluginEngine] "${plugin.name}" yüklenemedi:`, loadErr);
        deactivatePlugin(plugin.id);
        return false;
      }
      if (!factory || activePluginInstances.get(plugin.id) !== instance) return false;

      try {
        const result = factory(context, scopedAPI);
        if (typeof result === 'function') {
          cleanupFns.push(result);
        } else if (result && typeof result.deactivate === 'function') {
          cleanupFns.push(() => result.deactivate());
        }
      } catch (scriptErr) {
        console.error(`[PluginEngine] "${plugin.name}" yürütme hatası:`, scriptErr);
      }
    }

    if (typeof document !== 'undefined') {
      const audioEl = document.getElementById('audio-el') || document.querySelector('audio');
      const currentTrack = NeptunePluginAPI.getCurrentTrack();
      if (currentTrack || (audioEl && (audioEl.currentSrc || audioEl.src))) {
        const startHandlers = localListeners.get('track:start') || [];
        for (const fn of startHandlers) {
          try { fn(currentTrack); } catch {}
        }
        if (audioEl && !audioEl.paused) {
          const timeHandlers = localListeners.get('track:timeupdate') || [];
          for (const fn of timeHandlers) {
            try {
              fn({ currentTime: audioEl.currentTime, duration: audioEl.duration || 0 });
            } catch {}
          }
        }
      }
    }

    return true;
  }

  function showPluginSettingsModal(plugin, onSaved) {
    if (typeof document === 'undefined') return;
    const modal = document.getElementById('plugin-settings-modal');
    const titleEl = document.getElementById('plugin-settings-title');
    const descEl = document.getElementById('plugin-settings-desc');
    const formEl = document.getElementById('plugin-settings-form');
    const closeBtn = document.getElementById('plugin-settings-close-btn');
    const cancelBtn = document.getElementById('plugin-settings-cancel-btn');
    const saveBtn = document.getElementById('plugin-settings-save-btn');

    if (!modal || !formEl) return;

    if (titleEl) titleEl.textContent = tP('plugins.settingsTitle', { name: plugin.name });
    if (descEl) descEl.textContent = plugin.description || tP('plugins.settingsDescDefault');

    formEl.innerHTML = '';

    const currentValues = Object.assign(
      {},
      pluginSettingsMap.get(plugin.id) || plugin.currentSettings || {}
    );
    const schema = plugin.settings || {};

    if (Object.keys(schema).length === 0) {
      const empty = document.createElement('span');
      empty.style.cssText = 'font-size:12px; opacity:0.6;';
      empty.textContent = tP('plugins.noSettings');
      formEl.appendChild(empty);
    } else {
      for (const [key, field] of Object.entries(schema)) {
        const row = document.createElement('div');
        row.className = 'plugin-setting-row';

        const val = currentValues[key] !== undefined ? currentValues[key] : field.default;

        if (field.type === 'boolean') {
          row.innerHTML = `
            <div class="plugin-setting-row-header">
              <div>
                <div class="plugin-setting-label">${field.label || key}</div>
                ${field.description ? `<div class="plugin-setting-desc">${field.description}</div>` : ''}
              </div>
              <label style="cursor:pointer; display:flex; align-items:center;">
                <input type="checkbox" name="${key}" ${val ? 'checked' : ''} style="cursor:pointer; width:16px; height:16px; accent-color:#10b981;" />
              </label>
            </div>
          `;
        } else if (field.type === 'select') {
          const optionsHtml = (field.options || []).map((opt) => {
            const optVal = typeof opt === 'object' ? opt.value : opt;
            const optLbl = typeof opt === 'object' ? opt.label : opt;
            const selected = String(optVal) === String(val) ? 'selected' : '';
            return `<option value="${optVal}" ${selected}>${optLbl}</option>`;
          }).join('');

          row.innerHTML = `
            <div class="plugin-setting-row-header">
              <div>
                <div class="plugin-setting-label">${field.label || key}</div>
                ${field.description ? `<div class="plugin-setting-desc">${field.description}</div>` : ''}
              </div>
              <div class="plugin-setting-control">
                <select name="${key}">${optionsHtml}</select>
              </div>
            </div>
          `;
        } else if (field.type === 'range') {
          const min = field.min !== undefined ? field.min : 0;
          const max = field.max !== undefined ? field.max : 100;
          const step = field.step !== undefined ? field.step : 1;

          row.innerHTML = `
            <div class="plugin-setting-label">${field.label || key}</div>
            ${field.description ? `<div class="plugin-setting-desc">${field.description}</div>` : ''}
            <div class="plugin-setting-range-wrap">
              <input type="range" name="${key}" min="${min}" max="${max}" step="${step}" value="${val}" />
              <span class="plugin-setting-range-val" id="val-display-${key}">${val}</span>
            </div>
          `;

          const rangeInput = row.querySelector(`input[name="${key}"]`);
          const display = row.querySelector(`#val-display-${key}`);
          if (rangeInput && display) {
            rangeInput.addEventListener('input', () => {
              display.textContent = rangeInput.value;
            });
          }
        } else {
          row.innerHTML = `
            <div class="plugin-setting-label">${field.label || key}</div>
            ${field.description ? `<div class="plugin-setting-desc">${field.description}</div>` : ''}
            <div class="plugin-setting-control">
              <input type="text" name="${key}" value="${val || ''}" style="width:100%; box-sizing:border-box;" />
            </div>
          `;
        }

        formEl.appendChild(row);
      }
    }

    modal.hidden = false;

    const closeModal = () => {
      modal.hidden = true;
      if (closeBtn) closeBtn.onclick = null;
      if (cancelBtn) cancelBtn.onclick = null;
      if (saveBtn) saveBtn.onclick = null;
    };

    if (closeBtn) closeBtn.onclick = closeModal;
    if (cancelBtn) cancelBtn.onclick = closeModal;

    if (saveBtn) {
      saveBtn.onclick = async () => {
        const updated = {};
        const formData = new FormData(formEl);

        for (const [key, field] of Object.entries(schema)) {
          if (field.type === 'boolean') {
            const chk = formEl.querySelector(`input[name="${key}"]`);
            updated[key] = chk ? chk.checked : false;
          } else if (field.type === 'range') {
            const range = formEl.querySelector(`input[name="${key}"]`);
            updated[key] = range ? Number(range.value) : field.default;
          } else {
            updated[key] = formData.get(key) || field.default;
          }
        }

        try {
          if (window.neptune?.setPluginSettings) {
            await window.neptune.setPluginSettings(plugin.id, updated);
          }
          plugin.currentSettings = updated;
          pluginSettingsMap.set(plugin.id, updated);

          if (settingsChangeListeners.has(plugin.id)) {
            for (const fn of settingsChangeListeners.get(plugin.id)) {
              try { fn(updated); } catch (e) { console.warn(e); }
            }
          }

          NeptunePluginAPI.showToast(tP('plugins.settingsSaved', { name: plugin.name }), 'success');
          closeModal();
          if (typeof onSaved === 'function') onSaved(updated);
        } catch (err) {
          NeptunePluginAPI.showToast('Ayarlar kaydedilemedi: ' + err.message, 'error');
        }
      };
    }
  }

  let securityCountdownInterval = null;

  function showPluginSecurityAlertModal(plugin, onApproved, onRejected) {
    if (typeof document === 'undefined') return;
    const modal = document.getElementById('plugin-security-alert-modal');
    const nameEl = document.getElementById('plugin-alert-name');
    const reasonsEl = document.getElementById('plugin-alert-reasons');
    const rejectBtn = document.getElementById('plugin-alert-reject-btn');
    const approveBtn = document.getElementById('plugin-alert-approve-btn');

    if (!modal || !rejectBtn || !approveBtn) return;

    if (securityCountdownInterval) {
      clearInterval(securityCountdownInterval);
      securityCountdownInterval = null;
    }

    const authorSuffix = plugin.author ? `${tP('plugins.authorPrefix')}${plugin.author}` : '';
    if (nameEl) nameEl.textContent = `${plugin.name} (v${plugin.version}${authorSuffix})`;
    if (reasonsEl) {
      const list = Array.isArray(plugin.riskReasons) && plugin.riskReasons.length > 0
        ? plugin.riskReasons
        : [tP('plugins.defaultRisk')];
      reasonsEl.innerHTML = `<ul>${list.map((r) => `<li>${r}</li>`).join('')}</ul>`;
    }

    modal.hidden = false;

    let secondsLeft = 15;
    approveBtn.disabled = true;
    approveBtn.textContent = tP('plugins.alert.approveIn', { s: secondsLeft });

    securityCountdownInterval = setInterval(() => {
      secondsLeft--;
      if (secondsLeft > 0) {
        approveBtn.textContent = tP('plugins.alert.approveIn', { s: secondsLeft });
        approveBtn.disabled = true;
      } else {
        clearInterval(securityCountdownInterval);
        securityCountdownInterval = null;
        approveBtn.disabled = false;
        approveBtn.textContent = tP('plugins.alert.acceptRisks');
      }
    }, 1000);

    const handleReject = () => {
      if (securityCountdownInterval) {
        clearInterval(securityCountdownInterval);
        securityCountdownInterval = null;
      }
      modal.hidden = true;
      rejectBtn.onclick = null;
      approveBtn.onclick = null;
      if (typeof onRejected === 'function') onRejected();
    };

    const handleApprove = () => {
      if (secondsLeft > 0) return;
      if (securityCountdownInterval) {
        clearInterval(securityCountdownInterval);
        securityCountdownInterval = null;
      }
      modal.hidden = true;
      rejectBtn.onclick = null;
      approveBtn.onclick = null;
      if (typeof onApproved === 'function') onApproved();
    };

    rejectBtn.onclick = handleReject;
    approveBtn.onclick = handleApprove;
  }

  async function loadEnabledPlugins() {
    shieldSecurityAndSharing();
    if (!window.neptune?.getEnabledPlugins) return;
    try {
      const plugins = await window.neptune.getEnabledPlugins();
      if (!Array.isArray(plugins)) return;

      const enabledIds = new Set(plugins.map((p) => p.id));

      for (const activeId of Array.from(activePluginInstances.keys())) {
        if (!enabledIds.has(activeId)) {
          deactivatePlugin(activeId);
        }
      }

      for (const plugin of plugins) {
        if (!activePluginInstances.has(plugin.id)) {
          await activatePlugin(plugin);
        }
      }
    } catch (err) {
      console.warn('[PluginEngine] Eklentiler yüklenirken hata:', err);
    }
  }

  function setupTrackEventBridge() {
    if (typeof document === 'undefined') return;
    const audioEl = document.getElementById('audio-el') || document.querySelector('audio');
    if (!audioEl || audioEl._pluginBridgeBound) return;
    audioEl._pluginBridgeBound = true;

    audioEl.addEventListener('play', () => {
      NeptunePluginAPI.emit('track:start', window.__neptuneCurrentTrack || null);
    });

    audioEl.addEventListener('loadedmetadata', () => {
      NeptunePluginAPI.emit('track:start', window.__neptuneCurrentTrack || null);
    });

    audioEl.addEventListener('pause', () => {
      NeptunePluginAPI.emit('track:pause', window.__neptuneCurrentTrack || null);
    });

    audioEl.addEventListener('timeupdate', () => {
      NeptunePluginAPI.emit('track:timeupdate', {
        currentTime: audioEl.currentTime,
        duration: audioEl.duration || 0
      });
    });

    audioEl.addEventListener('ended', () => {
      NeptunePluginAPI.emit('track:end', window.__neptuneCurrentTrack || null);
    });
  }

  async function renderPluginsUI() {
    if (typeof document === 'undefined') return;
    const container = document.getElementById('plugins-list-container');
    const installBtn = document.getElementById('plugins-install-btn');
    const openDirBtn = document.getElementById('plugins-open-dir-btn');

    if (openDirBtn && !openDirBtn._bound) {
      openDirBtn._bound = true;
      openDirBtn.addEventListener('click', () => {
        window.neptune?.openPluginsFolder?.();
      });
    }

    if (installBtn && !installBtn._bound) {
      installBtn._bound = true;
      installBtn.addEventListener('click', async () => {
        try {
          const installed = await window.neptune?.installPlugin?.();
          if (installed) {
            NeptunePluginAPI.showToast(tP('plugins.installed', { name: installed.name }), 'success');
            await renderPluginsUI();
            await loadEnabledPlugins();
          }
        } catch (err) {
          NeptunePluginAPI.showToast(err?.message || tP('plugins.installFailed'), 'error');
        }
      });
    }

    if (!container || !window.neptune?.listPlugins) return;

    try {
      const plugins = await window.neptune.listPlugins();
      container.innerHTML = '';
      if (!plugins || plugins.length === 0) {
        container.innerHTML = `<span data-i18n="plugins.empty" style="font-size:11px; opacity:0.6; padding:4px 0;">${tP('plugins.empty')}</span>`;
        return;
      }

      for (const p of plugins) {
        const item = document.createElement('div');
        item.style.cssText = 'display:flex; justify-content:space-between; align-items:center; padding:8px 10px; background:rgba(255,255,255,0.02); border:1px solid rgba(255,255,255,0.05); border-radius:6px;';

        const riskBadge = p.isHighRisk
          ? `<span style="font-size:10px; padding:2px 6px; border-radius:4px; background:#440000; border:1px solid #ff3333; color:#ff6666; font-weight:700;">${tP('plugins.highRisk')}</span>`
          : '';

        const authorMeta = p.author ? `${tP('plugins.authorPrefix')}${p.author}` : '';
        const hasSettings = p.settings && typeof p.settings === 'object' && Object.keys(p.settings).length > 0;
        const settingsBtnHtml = hasSettings
          ? `<button type="button" class="folder-btn plugin-settings-btn" data-plugin-id="${p.id}" style="padding:2px 8px; font-size:10px; color:#10b981; border-color:rgba(16,185,129,0.3);">${tP('plugins.settingsBtn')}</button>`
          : '';

        item.innerHTML = `
          <div style="display:flex; flex-direction:column; gap:2px;">
            <div style="display:flex; align-items:center; gap:6px;">
              <strong style="font-size:12px;">${p.name}</strong>
              <span style="font-size:10px; opacity:0.6;">v${p.version}${authorMeta}</span>
              ${riskBadge}
            </div>
            <span style="font-size:11px; opacity:0.75;">${p.description || ''}</span>
          </div>
          <div style="display:flex; align-items:center; gap:8px;">
            ${settingsBtnHtml}
            <label style="cursor:pointer; display:flex; align-items:center; gap:4px; font-size:11px;">
              <input type="checkbox" class="plugin-toggle-checkbox" data-plugin-id="${p.id}" ${p.enabled ? 'checked' : ''} />
              <span>${p.enabled ? tP('plugins.active') : tP('plugins.inactive')}</span>
            </label>
            <button type="button" class="folder-btn plugin-delete-btn" data-plugin-id="${p.id}" style="padding:2px 8px; font-size:10px; color:#ff5555;">${tP('plugins.removeBtn')}</button>
          </div>
        `;

        if (hasSettings) {
          const settingsBtn = item.querySelector('.plugin-settings-btn');
          if (settingsBtn) {
            settingsBtn.addEventListener('click', () => {
              showPluginSettingsModal(p, () => {
                renderPluginsUI();
              });
            });
          }
        }

        const checkbox = item.querySelector('.plugin-toggle-checkbox');
        if (checkbox) {
          checkbox.addEventListener('change', async (ev) => {
            const willEnable = checkbox.checked;

            if (willEnable && p.isHighRisk && !p.isApproved) {
              ev.preventDefault();
              checkbox.checked = false;

              showPluginSecurityAlertModal(
                p,
                async () => {
                  await window.neptune?.approveHighRiskPlugin?.(p.id);
                  p.isApproved = true;
                  p.enabled = true;
                  checkbox.checked = true;
                  if (!(await activatePlugin(p))) {
                    NeptunePluginAPI.showToast(tP('plugins.startFailed', { name: p.name }), 'error');
                  }
                  await renderPluginsUI();
                },
                async () => {
                  await window.neptune?.rejectHighRiskPlugin?.(p.id);
                  p.isApproved = false;
                  p.enabled = false;
                  checkbox.checked = false;
                  deactivatePlugin(p.id);
                  NeptunePluginAPI.showToast(tP('plugins.blocked', { name: p.name }), 'error');
                  await renderPluginsUI();
                }
              );
              return;
            }

            await window.neptune?.togglePlugin?.(p.id, willEnable);
            p.enabled = willEnable;
            if (willEnable) {
              if (await activatePlugin(p)) {
                NeptunePluginAPI.showToast(tP('plugins.enabledToast', { name: p.name }), 'success');
              } else {
                NeptunePluginAPI.showToast(tP('plugins.startFailed', { name: p.name }), 'error');
              }
            } else {
              p.isApproved = false;
              deactivatePlugin(p.id);
              NeptunePluginAPI.showToast(tP('plugins.disabledToast', { name: p.name }), 'info');
            }
            await renderPluginsUI();
          });
        }

        const deleteBtn = item.querySelector('.plugin-delete-btn');
        if (deleteBtn) {
          deleteBtn.addEventListener('click', async () => {
            if (await (window.__neptuneConfirm || window.confirm)(tP('plugins.deleteConfirm', { name: p.name }))) {
              deactivatePlugin(p.id);
              await window.neptune?.uninstallPlugin?.(p.id);
              NeptunePluginAPI.showToast(tP('plugins.deleted', { name: p.name }), 'info');
              await renderPluginsUI();
            }
          });
        }

        container.appendChild(item);
      }
    } catch (e) {
      console.warn('[PluginEngine] UI güncellenirken hata:', e);
    }
  }

  if (typeof document !== 'undefined') {
    if (typeof window !== 'undefined' && typeof window.addEventListener === 'function') {
      window.addEventListener('neptune:language-changed', () => renderPluginsUI());
    }
    if (document.readyState === 'loading') {
      document.addEventListener('DOMContentLoaded', () => {
        shieldSecurityAndSharing();
        setupTrackEventBridge();
        loadEnabledPlugins();
        renderPluginsUI();
      });
    } else {
      shieldSecurityAndSharing();
      setupTrackEventBridge();
      loadEnabledPlugins();
      renderPluginsUI();
    }
  }

  if (typeof module !== 'undefined' && module.exports) {
    module.exports = {
      NeptunePluginAPI,
      activatePlugin,
      deactivatePlugin,
      shieldSecurityAndSharing,
      showPluginSecurityAlertModal,
      showPluginSettingsModal
    };
  }
})();
