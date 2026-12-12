const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');






test('Akilli Ortusme (Occlusion): features.css icinde app-background-idle durumunda video ve gorsel katmanlari gizlenir', () => {
  const css = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/features.css'), 'utf8');
  assert.ok(css.includes('body.app-background-idle #bg-video'), 'features.css arka plan videosunu idle modunda gizlemelidir');
  assert.ok(css.includes('opacity: 0 !important'), 'Kapsayici katman tamamen seffaf yapilmalidir');
  assert.ok(css.includes('visibility: hidden !important'), 'Render agacindan cikarilmalidir');
});

test('Akilli Ortusme (Occlusion): track-video-background.js ve audio-visualizer.js gorunurluk dinleyicisine baglidir', () => {
  const videoSrc = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/track-video-background.js'), 'utf8');
  assert.ok(videoSrc.includes('onVisibilityChanged'), 'track-video-background onVisibilityChanged olayini dinlemelidir');
  assert.ok(videoSrc.includes('videoPausedByOcclusion'), 'Video ortusme duraklatma bayragi tanimli olmalidir');

  const visSrc = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/audio-visualizer.js'), 'utf8');
  assert.ok(visSrc.includes('handleVisualizerVisibility'), 'audio-visualizer ortusme durumunda loopu durdurmalidir');
});


test('Akilli Ortusme (Occlusion): index.html icinde arka plan GPU tasarrufu secenegi tanimlidir', () => {
  const html = fs.readFileSync(path.join(__dirname, '../dist/renderer/index.html'), 'utf8');
  assert.ok(html.includes('id="background-gpu-saver-toggle"'), 'background-gpu-saver-toggle onay kutusu bulunmalidir');
  assert.ok(html.includes('data-i18n="extras.backgroundGpuSaver.name"'), 'i18n baslik anahtari baglanmalidir');
  assert.ok(html.includes('data-i18n="extras.backgroundGpuSaver.desc"'), 'i18n aciklama anahtari baglanmalidir');
  assert.ok(html.includes('src="./assets/gpu-saver.js"'), 'gpu-saver.js betigi index.html icinde yuklenmelidir');
});

test('Akilli Ortusme (Occlusion): gpu-saver.js ve ilgili renderer modulleri __neptuneBackgroundGpuSaver durumunu denetler', () => {
  const gpuSaverCode = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/gpu-saver.js'), 'utf8');
  assert.ok(gpuSaverCode.includes('__neptuneBackgroundGpuSaver'), 'gpu-saver.js global durum bayragini guncellemelidir');
  assert.ok(gpuSaverCode.includes('neptune:gpu-saver'), 'gpu-saver.js olay yayini yapmalidir');

  const animCode = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/ambient-animations.js'), 'utf8');
  assert.ok(animCode.includes('__neptuneBackgroundGpuSaver === false'), 'ambient-animations tasarruf kapaliyken durdurulmamalidir');

  const videoCode = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/track-video-background.js'), 'utf8');
  assert.ok(videoCode.includes('__neptuneBackgroundGpuSaver === false'), 'track-video-background tasarruf kapaliyken videoyu durdurmamalidir');

  const visCode = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/audio-visualizer.js'), 'utf8');
  assert.ok(visCode.includes('__neptuneBackgroundGpuSaver === false'), 'audio-visualizer tasarruf kapaliyken gorsellestiriciyi durdurmamalidir');

  const sandboxCode = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/mini-media-sandbox.js'), 'utf8');
  assert.ok(sandboxCode.includes('__neptuneBackgroundGpuSaver === false'), 'mini-media-sandbox tasarruf kapaliyken videoyu askiya almamalidir');
});
