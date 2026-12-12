'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');

test('Ayarlar: Tum paneller gecerli kategori ve anahtar kelimelere sahiptir', () => {
  const htmlPath = path.join(__dirname, '../dist/renderer/index.html');
  const html = fs.readFileSync(htmlPath, 'utf8');

  // Verify settings toolbar and search elements
  assert.ok(html.includes('id="settings-search-input"'), 'Arama cubugu bulunmali');
  assert.ok(html.includes('class="settings-category-bar"'), 'Kategori cubugu bulunmali');
  assert.ok(html.includes('id="settings-empty-results"'), 'Bos arama sonucu kapsayicisi bulunmali');

  // Check category counts on settings-panel elements
  const audioMatches = (html.match(/class="[^"]*settings-panel[^"]*"[^>]*data-category="audio"/g) || []).length;
  const appearanceMatches = (html.match(/class="[^"]*settings-panel[^"]*"[^>]*data-category="appearance"/g) || []).length;
  const discordMatches = (html.match(/class="[^"]*settings-panel[^"]*"[^>]*data-category="discord"/g) || []).length;
  const aiMatches = (html.match(/class="[^"]*settings-panel[^"]*"[^>]*data-category="ai"/g) || []).length;
  const systemMatches = (html.match(/class="[^"]*settings-panel[^"]*"[^>]*data-category="system"/g) || []).length;

  assert.ok(audioMatches >= 5, 'Ses ve Oynatma kategorisinde en az 5 panel olmali');
  assert.ok(appearanceMatches >= 1, 'Gorunum kategorisinde en az 1 panel olmali');
  assert.ok(discordMatches >= 2, 'Discord kategorisinde en az 2 panel olmali');
  assert.ok(aiMatches >= 3, 'Yapay Zeka kategorisinde en az 3 panel olmali');
  assert.ok(systemMatches >= 7, 'Sistem kategorisinde en az 7 panel olmali');
  const total = audioMatches + appearanceMatches + discordMatches + aiMatches + systemMatches;
  assert.ok(total >= 18, 'Paneller gecerli kategorilere atanmis olmali');
});

test('Discord OAuth: Sunucu uyari mesaji ve buton yapisi dogrudur', () => {
  const htmlPath = path.join(__dirname, '../dist/renderer/index.html');
  const html = fs.readFileSync(htmlPath, 'utf8');

  // Verify server warning notice
  assert.ok(html.includes('Discord Sunucumuzda Yoksan Giriş Yapamayabilirsin'), 'Sunucu uyari basligi bulunmali');
  assert.ok(html.includes('id="discord-join-server-btn"'), 'Sunucuya katil butonu bulunmali');
  assert.ok(html.includes('id="discord-oauth-login-btn"'), 'OAuth yetkilendirme butonu bulunmali');

  // Verify old manual bot token and user ID inputs are removed
  assert.ok(!html.includes('id="discord-user-id-input"'), 'Eski user ID alani kaldirilmis olmali');
  assert.ok(!html.includes('id="discord-bot-token-input"'), 'Eski bot token alani kaldirilmis olmali');
});
