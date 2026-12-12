// ==UserScript==
// @name         Neptune Music — Discord Web RPC
// @namespace    https://neptunemusic.app/
// @version      1.3.0
// @description  Neptune Music çalma durumunu Discord Web üzerinde anlık senkronize eder (Masaüstü uygulaması gerekmez).
// @author       Neptune Music
// @match        https://discord.com/*
// @match        https://canary.discord.com/*
// @match        https://ptb.discord.com/*
// @grant        GM_xmlhttpRequest
// @grant        GM_setValue
// @grant        GM_getValue
// @connect      127.0.0.1
// @connect      localhost
// @run-at       document-idle
// ==/UserScript==

(function() {
  'use strict';

  const NEPTUNE_API = 'http://127.0.0.1:__PORT__';
  let lastSyncedText = null;
  let isNeptuneOnline = false;
  let syncTimer = null;

  // Discord Web dahili kullanıcı tokenini localStorage'dan veya webpack modülünden güvenle bulur
  function getDiscordToken() {
    try {
      const iframe = document.createElement('iframe');
      iframe.style.display = 'none';
      document.body.appendChild(iframe);
      const storage = iframe.contentWindow.localStorage;
      let token = storage.getItem('token');
      document.body.removeChild(iframe);
      if (token) return token.replace(/^"(.*)"$/, '$1');
    } catch {}

    try {
      const wp = window.webpackChunkdiscord_app;
      if (wp) {
        let mToken = null;
        wp.push([['neptune_rpc_' + Math.random()], {}, (req) => {
          for (const m of Object.values(req.c)) {
            if (m?.exports?.default?.getToken) {
              mToken = m.exports.default.getToken();
              break;
            }
          }
        }]);
        if (mToken) return mToken;
      }
    } catch {}

    return null;
  }

  // Discord Web Kullanıcı Özel Durumunu Günceller
  async function updateDiscordCustomStatus(text, clear = false) {
    if (text === lastSyncedText) return;
    const token = getDiscordToken();
    if (!token) return;

    try {
      const payload = clear ? { custom_status: null } : {
        custom_status: {
          text: (text || '').slice(0, 128),
          emoji_name: '🎵',
          expires_at: null
        }
      };

      await fetch('https://discord.com/api/v9/users/@me/settings', {
        method: 'PATCH',
        headers: {
          'Authorization': token,
          'Content-Type': 'application/json'
        },
        body: JSON.stringify(payload)
      });
      lastSyncedText = text;
    } catch (err) {
      console.warn('[Neptune Web RPC] Discord durumu güncellenemedi:', err);
    }
  }

  // Discord arayüzüne şık bir Neptune göstergesi ekler
  function ensureBadge(text, isPlaying) {
    let badge = document.getElementById('neptune-rpc-badge');
    if (!badge) {
      badge = document.createElement('div');
      badge.id = 'neptune-rpc-badge';
      badge.style.cssText = `
        position: fixed;
        bottom: 12px;
        right: 16px;
        background: rgba(14, 18, 24, 0.92);
        border: 1px solid rgba(66, 184, 255, 0.45);
        color: #e0f2fe;
        border-radius: 999px;
        padding: 6px 14px;
        font-size: 11px;
        font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
        display: flex;
        align-items: center;
        gap: 8px;
        z-index: 99999;
        box-shadow: 0 4px 16px rgba(0, 0, 0, 0.5);
        transition: all 0.3s ease;
        backdrop-filter: blur(8px);
        pointer-events: none;
      `;
      document.body.appendChild(badge);
    }

    if (!isNeptuneOnline) {
      badge.style.opacity = '0';
      return;
    }

    badge.style.opacity = '1';
    const dotColor = isPlaying ? '#42b8ff' : '#94a3b8';
    badge.innerHTML = `
      <span style="width: 7px; height: 7px; border-radius: 50%; background: ${dotColor}; box-shadow: 0 0 8px ${dotColor};"></span>
      <span style="font-weight: 600; color: #42b8ff;">Neptune</span>
      <span style="max-width: 220px; white-space: nowrap; overflow: hidden; text-overflow: ellipsis;">${text || 'Hazır'}</span>
    `;
  }

  // Neptune Music yerel API'sinden anlık durumu çeker
  async function checkNeptuneState() {
    try {
      const res = await fetch(`${NEPTUNE_API}/api/discord-rpc/activity`);
      if (!res.ok) throw new Error('API yanit vermedi');
      const data = await res.json();
      isNeptuneOnline = true;

      if (data && data.metadata && !data.metadata.isPaused && data.metadata.title) {
        const title = data.metadata.title;
        const artist = data.metadata.artist || '';
        const statusText = artist ? `${title} — ${artist}` : title;
        updateDiscordCustomStatus(statusText, false);
        ensureBadge(statusText, true);
      } else {
        if (lastSyncedText) {
          updateDiscordCustomStatus(null, true);
        }
        ensureBadge('Duraklatıldı', false);
      }
    } catch {
      if (isNeptuneOnline) {
        isNeptuneOnline = false;
        ensureBadge('', false);
        if (lastSyncedText) updateDiscordCustomStatus(null, true);
      }
    }
  }

  // Her 3 saniyede bir kontrol et
  syncTimer = setInterval(checkNeptuneState, 3000);
  checkNeptuneState();
  console.log('[Neptune Web RPC] Discord Web eklentisi basariyla aktiflestirildi.');
})();
