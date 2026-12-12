'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

test('Ritim Sahnesi: HTML yapısı, yan dal 2048 FFT ve GPU tasarrufu tanımlıdır', () => {
  const rootDir = path.join(__dirname, '..');
  const html = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'index.html'), 'utf8');
  assert.ok(html.includes('id="beat-stage-slot"'), 'Alt oynatici cubugunda beat-stage-slot bulunmalidir');
  assert.ok(html.includes('id="beat-stage-popover"'), 'Genisletilmis konser sahnesi paneli bulunmalidir');
  assert.ok(html.includes('id="beat-stage-settings-panel"'), 'Ayarlar icinde beat-stage-settings-panel bulunmalidir');

  const engineJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'beat-stage-engine.js'), 'utf8');
  assert.ok(engineJs.includes('FFT_SIZE = 2048'), 'Ritim motoru 2048 FFT cozunurlugunde yan dal analizoru kullanmalidir');
  assert.ok(engineJs.includes('__neptuneAudioCtx'), 'Standart __neptuneAudioCtx referansi kullanilmalidir');

  const stageJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'beat-stage.js'), 'utf8');
  assert.ok(stageJs.includes('__neptuneBackgroundGpuSaver === false'), 'GPU tasarrufu kapaliyken arka planda durmamalidir');
  assert.ok(stageJs.includes('onOcclusionChanged'), 'Pencere ortusme dinleyicisi bagli olmalidir');
  assert.ok(stageJs.includes('game-mode-active'), 'Oyun modu aktifken animasyon askiya alinmalidir');
});
