// Neptune Music - Discord Oturum ve Profil Yöneticisi (Otantik Discord Arayüzü)
(function () {
  'use strict';
  const tD = (key, vars) => (typeof window.__neptuneT === 'function' ? window.__neptuneT(key, vars) : key);

  function escapeHtml(str) {
    if (typeof str !== 'string') return '';
    return str
      .replace(/&/g, '&amp;')
      .replace(/</g, '&lt;')
      .replace(/>/g, '&gt;')
      .replace(/"/g, '&quot;')
      .replace(/'/g, '&#39;');
  }

  const DEFAULT_DISCORD_AVATAR = 'https://cdn.discordapp.com/embed/avatars/0.png';

  // CSP satır içi onerror özniteliğini engellediği için yedek avatar olay dinleyicisiyle bağlanır.
  // Yedek de yüklenemezse genel kapak yer tutucusu devreye girer; döngü olmaması için tek seferliktir.
  function bindAvatarFallback(root, selector) {
    const img = root?.querySelector(selector);
    if (!img) return;
    img.addEventListener('error', () => {
      if (img.src !== DEFAULT_DISCORD_AVATAR) img.src = DEFAULT_DISCORD_AVATAR;
    }, { once: true });
  }

  function initDiscordAuth() {
    if (!window.neptune?.discordAuthGetProfile) return;

    const startupModal = document.getElementById('startup-login-modal');
    const startupLoginBtn = document.getElementById('startup-modal-login-btn');
    const startupSkipBtn = document.getElementById('startup-modal-skip-btn');
    const startupDontAsk = document.getElementById('startup-modal-dont-ask');

    const sidebarCard = document.getElementById('sidebar-discord-card');
    const settingsPreview = document.getElementById('discord-profile-settings-preview');
    const loginFormPanel = document.getElementById('discord-login-form-panel');
    const loggedInControls = document.getElementById('discord-logged-in-controls');

    const oauthLoginBtn = document.getElementById('discord-oauth-login-btn');
    const joinServerBtn = document.getElementById('discord-join-server-btn');
    const startupJoinBtn = document.getElementById('startup-modal-join-btn');
    const rpcLoginBtn = document.getElementById('discord-rpc-login-btn');
    const loginStatus = document.getElementById('discord-login-status');

    const showProfileToggle = document.getElementById('discord-show-profile-toggle');
    const startupAskToggle = document.getElementById('discord-startup-ask-toggle');

    const refreshProfileBtn = document.getElementById('discord-refresh-profile-btn');
    const logoutBtn = document.getElementById('discord-logout-btn');

    function navigateToSettingsDiscord() {
      const navSettingsBtn = document.querySelector('.nav-item[data-view="settings"]');
      navSettingsBtn?.click();
      const target = document.getElementById('settings-discord-profile-section');
      setTimeout(() => target?.scrollIntoView({ behavior: 'smooth' }), 100);
    }

    async function updateAppSettings(patch) {
      if (window.neptune?.setSettings) {
        return window.neptune.setSettings(patch);
      }
      if (window.neptune?.saveSettings) {
        return window.neptune.saveSettings(patch);
      }
    }

    async function refreshUI(profileOverride) {
      try {
        const data = await window.neptune.discordAuthGetProfile();
        const auth = (profileOverride !== undefined) ? profileOverride : (data?.auth || null);
        const conf = data?.settings || {};

        // 1. Check startup prompt
        if (!auth && conf.askLoginOnStartup !== false && startupModal && !sessionStorage.getItem('neptune_startup_asked')) {
          sessionStorage.setItem('neptune_startup_asked', '1');
          startupModal.hidden = false;
        }

        // 2. Render Sidebar Card (Clean Minimal: Avatar, Display Name, Username)
        const sidebarWrapper = document.getElementById('sidebar-discord-wrapper');
        if (conf.discordShowProfileCard === false) {
          if (sidebarWrapper) sidebarWrapper.style.display = 'none';
          if (sidebarCard) {
            sidebarCard.innerHTML = '';
            sidebarCard.style.display = 'none';
          }
        } else {
          if (sidebarWrapper) sidebarWrapper.style.display = '';
          if (sidebarCard) {
            sidebarCard.style.display = '';
            if (!auth) {
              const loginLabel = tD('startup.loginBtn');
              sidebarCard.innerHTML = `
                <div class="sidebar-discord-guest-btn">
                  <svg viewBox="0 0 24 24"><path fill="currentColor" d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994.021-.041.001-.09-.041-.106a13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.929 1.793 8.18 1.793 12.061 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.894.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z"/></svg>
                  <span data-i18n="startup.loginBtn">${escapeHtml(loginLabel)}</span>
                </div>
              `;
              sidebarCard.onclick = navigateToSettingsDiscord;
            } else {
              sidebarCard.innerHTML = `
                <div class="sidebar-mini-clean-card">
                  <img src="${escapeHtml(auth.avatarUrl)}" class="sidebar-mini-clean-avatar" alt="Avatar" draggable="false" />
                  <div class="sidebar-mini-clean-info">
                    <div class="sidebar-mini-clean-display">${escapeHtml(auth.globalName || auth.username)}</div>
                    <div class="sidebar-mini-clean-username">@${escapeHtml(auth.username)}</div>
                  </div>
                </div>
              `;
              bindAvatarFallback(sidebarCard, '.sidebar-mini-clean-avatar');
              sidebarCard.onclick = navigateToSettingsDiscord;
            }
          }
        }

        // 3. Render Settings Panel (Clean Profile Card: Avatar, Display Name, Username)
        if (loginFormPanel && loggedInControls) {
          if (!auth) {
            loginFormPanel.hidden = false;
            loggedInControls.hidden = true;
            if (settingsPreview) settingsPreview.innerHTML = '';
          } else {
            loginFormPanel.hidden = true;
            loggedInControls.hidden = false;

            if (settingsPreview) {
              settingsPreview.innerHTML = `
                <div class="discord-clean-profile-card">
                  <img src="${escapeHtml(auth.avatarUrl)}" class="discord-clean-profile-avatar" alt="Avatar" draggable="false" />
                  <div class="discord-clean-profile-info">
                    <div class="discord-clean-profile-display">${escapeHtml(auth.globalName || auth.username)}</div>
                    <div class="discord-clean-profile-username">@${escapeHtml(auth.username)}</div>
                  </div>
                </div>
              `;
              bindAvatarFallback(settingsPreview, '.discord-clean-profile-avatar');
            }

            if (showProfileToggle) showProfileToggle.checked = conf.discordShowProfileCard !== false;
            if (startupAskToggle) startupAskToggle.checked = conf.askLoginOnStartup !== false;
          }
        }
      } catch (err) {
        console.error('Discord profil durumu alınamadı:', err);
      }
    }

    async function startOAuthFlow() {
      if (oauthLoginBtn) {
        oauthLoginBtn.disabled = true;
        oauthLoginBtn.innerHTML = `
          <svg viewBox="0 0 24 24" class="discord-mini-icon"><path fill="currentColor" d="M12 2v4m0 12v4M4.93 4.93l2.83 2.83m8.48 8.48l2.83 2.83M2 12h4m12 0h4M4.93 19.07l2.83-2.83m8.48-8.48l2.83-2.83"/></svg>
          <span>${escapeHtml(tD('discordAuth.waiting'))}</span>
        `;
      }
      if (startupModal) startupModal.hidden = true;
      if (loginStatus) {
        loginStatus.hidden = false;
        loginStatus.className = 'share-status-message';
        loginStatus.textContent = tD('discordAuth.browserOpened');
      }

      try {
        const profile = await window.neptune.discordAuthLoginOAuth();
        if (loginStatus) {
          loginStatus.hidden = false;
          loginStatus.className = 'share-status-message success';
          loginStatus.textContent = tD('discordAuth.oauthOk');
        }
        await refreshUI(profile);
      } catch (err) {
        if (loginStatus) {
          loginStatus.hidden = false;
          loginStatus.className = 'share-status-message error';
          loginStatus.textContent = err?.message || tD('discordAuth.oauthFail');
        }
      } finally {
        if (oauthLoginBtn) {
          oauthLoginBtn.disabled = false;
          oauthLoginBtn.innerHTML = `
            <svg viewBox="0 0 24 24" class="discord-mini-icon"><path fill="currentColor" d="M20.317 4.37a19.791 19.791 0 0 0-4.885-1.515.074.074 0 0 0-.079.037c-.21.375-.444.864-.608 1.25a18.27 18.27 0 0 0-5.487 0 12.64 12.64 0 0 0-.617-1.25.077.077 0 0 0-.079-.037A19.736 19.736 0 0 0 3.677 4.37a.07.07 0 0 0-.032.027C.533 9.046-.32 13.58.099 18.057a.082.082 0 0 0 .031.057 19.9 19.9 0 0 0 5.993 3.03.078.078 0 0 0 .084-.028c.462-.63.874-1.295 1.226-1.994.021-.041.001-.09-.041-.106a13.107 13.107 0 0 1-1.872-.892.077.077 0 0 1-.008-.128 10.2 10.2 0 0 0 .372-.292.074.074 0 0 1 .077-.01c3.929 1.793 8.18 1.793 12.061 0a.074.074 0 0 1 .078.01c.12.098.246.198.373.292a.077.077 0 0 1-.006.127 12.299 12.299 0 0 1-1.873.894.077.077 0 0 0-.041.107c.36.698.772 1.362 1.225 1.993a.076.076 0 0 0 .084.028 19.839 19.839 0 0 0 6.002-3.03.077.077 0 0 0 .032-.054c.5-5.177-.838-9.674-3.549-13.66a.061.061 0 0 0-.031-.028zM8.02 15.33c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.956-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.956 2.418-2.157 2.418zm7.975 0c-1.183 0-2.157-1.085-2.157-2.419 0-1.333.955-2.419 2.157-2.419 1.21 0 2.176 1.096 2.157 2.42 0 1.333-.946 2.418-2.157 2.418z"/></svg>
            <span data-i18n="discordAuth.oauthBtn">${escapeHtml(tD('discordAuth.oauthBtn'))}</span>
          `;
        }
      }
    }

    // Modal listeners
    startupLoginBtn?.addEventListener('click', () => {
      startOAuthFlow();
    });

    startupSkipBtn?.addEventListener('click', async () => {
      if (startupModal) startupModal.hidden = true;
      if (startupDontAsk?.checked) {
        await updateAppSettings({ askLoginOnStartup: false });
      }
    });

    joinServerBtn?.addEventListener('click', () => {
      window.neptune?.discordAuthOpenInvite?.();
    });

    startupJoinBtn?.addEventListener('click', () => {
      window.neptune?.discordAuthOpenInvite?.();
    });

    // OAuth login listener
    oauthLoginBtn?.addEventListener('click', () => {
      startOAuthFlow();
    });

    rpcLoginBtn?.addEventListener('click', async () => {
      rpcLoginBtn.disabled = true;
      rpcLoginBtn.textContent = tD('discordAuth.scanning');
      if (loginStatus) loginStatus.hidden = true;

      try {
        const profile = await window.neptune.discordAuthLoginRpc();
        if (loginStatus) {
          loginStatus.hidden = false;
          loginStatus.className = 'share-status-message success';
          loginStatus.textContent = tD('discordAuth.rpcOk');
        }
        await refreshUI(profile);
      } catch (err) {
        if (loginStatus) {
          loginStatus.hidden = false;
          loginStatus.className = 'share-status-message error';
          loginStatus.textContent = err?.message || tD('discordAuth.rpcFail');
        }
      } finally {
        rpcLoginBtn.disabled = false;
        rpcLoginBtn.textContent = tD('discordAuth.rpcBtn');
      }
    });

    // Settings toggle listeners
    showProfileToggle?.addEventListener('change', async () => {
      await updateAppSettings({ discordShowProfileCard: showProfileToggle.checked });
      refreshUI();
    });

    startupAskToggle?.addEventListener('change', async () => {
      await updateAppSettings({ askLoginOnStartup: startupAskToggle.checked });
    });

    refreshProfileBtn?.addEventListener('click', async () => {
      refreshProfileBtn.disabled = true;
      refreshProfileBtn.textContent = tD('discordAuth.refreshing');
      try {
        const data = await window.neptune.discordAuthGetProfile();
        if (data?.auth?.source === 'oauth') {
          await startOAuthFlow();
        } else {
          const profile = await window.neptune.discordAuthLoginRpc();
          await refreshUI(profile);
        }
      } catch (err) {
        alert(tD('discordAuth.refreshError', { msg: err?.message || err }));
      } finally {
        refreshProfileBtn.disabled = false;
        refreshProfileBtn.textContent = tD('discordAuth.refreshBtn');
      }
    });

    logoutBtn?.addEventListener('click', async () => {
      if (await (window.__neptuneConfirm || window.confirm)(tD('discordAuth.logoutConfirm'))) {
        await window.neptune.discordAuthLogout();
        await refreshUI(null);
      }
    });

    window.neptune.onDiscordAuthChanged((profile) => {
      refreshUI(profile);
    });

    refreshUI();
  }

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', initDiscordAuth);
  } else {
    initDiscordAuth();
  }
})();
