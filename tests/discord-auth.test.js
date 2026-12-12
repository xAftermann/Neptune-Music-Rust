'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');




test('Discord Auth: discordShowProfileCard geçişi ve temiz profil yapısı mevcuttur', () => {
  const fs = require('fs');
  const path = require('path');
  const js = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/discord-auth.js'), 'utf8');
  const html = fs.readFileSync(path.join(__dirname, '../dist/renderer/index.html'), 'utf8');

  assert.ok(html.includes('id="discord-show-profile-toggle"'), 'Profil kartı göster geçişi HTML içinde olmalı');
  assert.ok(js.includes('conf.discordShowProfileCard === false'), 'Profil kartı kapalıyken gizleme koşulu olmalı');
  assert.ok(js.includes('sidebar-mini-clean-card'), 'Sadeleştirilmiş mini kart sınıfı JS içinde olmalı');
  assert.ok(js.includes('discord-clean-profile-card'), 'Sadeleştirilmiş ayar kartı sınıfı JS içinde olmalı');
});

