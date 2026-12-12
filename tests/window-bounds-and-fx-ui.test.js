const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');

const rootDir = path.join(__dirname, '..');


test('Renderer: Audio FX Menusu dikey boyutlandirma ve kaydirilabilir govde tanimlidir', () => {
  const css = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'features.css'), 'utf8');
  assert.ok(css.includes('.audio-fx-resize-handle'), 'Dikey boyutlandirma tutamaci sinifi (.audio-fx-resize-handle) bulunmalidir');
  assert.ok(css.includes('.audio-fx-scroll-body'), 'Kaydirilabilir govde sinifi (.audio-fx-scroll-body) bulunmalidir');
  assert.ok(css.includes('cursor: ns-resize'), 'Yukari-asagi boyutlandirma imleci tanimli olmalidir');
  assert.ok(css.includes('max-height: calc(100vh - 110px)'), 'Pencere tasma onleyici max-height tanimli olmalidir');

  const js = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'audio-effects.js'), 'utf8');
  assert.ok(js.includes('audio-fx-resize-handle'), 'Audio FX menusu icinde tutamac elemani bulunmalidir');
  assert.ok(js.includes('audio-fx-scroll-body'), 'Audio FX menusu icinde kaydirma govdesi bulunmalidir');
  assert.ok(js.includes('neptune_fx_menu_height'), 'Kullanicinin ayarladigi menu yuksekligi kaydedilmelidir');
});

test('Renderer: Audio FX menusu ve alt bar ikonlari el cizimi stüdyo SVG hatlarina sahiptir', () => {
  const fxJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'audio-effects.js'), 'utf8');
  assert.ok(fxJs.includes('MODE_ICONS'), 'Her mod icin ozel mod ikonu bulunmalidir');
  assert.ok(fxJs.includes('stroke-linecap="round"'), 'El cizimi SVG ikonlar yumusak yuvarlak hatlara sahip olmalidir');
  assert.ok(fxJs.includes('audio-fx-mode-icon'), 'Mod ikon stili baglanmis olmalidir');

  const html = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'index.html'), 'utf8');
  assert.ok(html.includes('id="volume-icon"'), 'volume-icon mevcut olmalidir');
  assert.ok(html.includes('id="mute-icon"'), 'mute-icon mevcut olmalidir');
  assert.ok(html.includes('stroke="currentColor"'), 'Ses ikonu el cizimi kontur stili kullanmalidir');
  assert.ok(html.includes('class="vol-max-arrows"'), 'vol-max-arrows grubu SVG icinde bulunmalidir');
  assert.ok(html.includes('class="vol-arrow vol-arrow-1"'), 'Hareketli oklar tanimli olmalidir');
  assert.ok(html.includes('class="vol-cone"'), 'Hoparlor govdesi vol-cone sinifina sahip olmalidir');
  assert.ok(html.includes('class="vol-wave vol-wave-1"'), 'Kademeli ses dalgalari tanimli olmalidir');
  assert.ok(html.includes('class="vol-wave vol-wave-3"'), 'Ucuncu kademe ses dalgasi tanimli olmalidir');
  assert.ok(html.includes('class="vol-zero-mark"'), 'Sifir ses vurgusu carpi isareti SVG icinde bulunmalidir');

  const css = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'features.css'), 'utf8');
  assert.ok(css.includes('vol-masmavi'), '%100 masmavi stil sinifi tanimli olmalidir');
  assert.ok(css.includes('volArrowFlow'), 'Saga akan ok animasyonu keyframe tanimli olmalidir');
  assert.ok(css.includes('volConeKick'), 'Hoparlor sekme/itme animasyonu tanimli olmalidir');
  assert.ok(css.includes('masmaviPulse'), 'Masmavi pulsasyon efekti tanimli olmalidir');
  assert.ok(css.includes('vol-track-arrows'), '%75 uzerinde cubuk ici beyaz oklar sinifi tanimli olmalidir');
  assert.ok(css.includes('trackArrowsSlide'), 'Cubuk ici akan ok animasyonu keyframe tanimli olmalidir');
  assert.ok(css.includes('vol-level-0'), 'Sifir seviye stil kurali tanimli olmalidir');
  assert.ok(css.includes('zeroMarkPop'), 'Sifir seviye carpi animasyonu tanimli olmalidir');

  const volJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'volume-animator.js'), 'utf8');
  assert.ok(volJs.includes('vol-max-arrows-active'), '%95 uzerinde ok tetikleme bayragi tanimli olmalidir');
  assert.ok(volJs.includes('isMasmavi'), '%100 masmavi veri durumu tanimli olmalidir');
  assert.ok(volJs.includes('vol-track-arrows'), '%75 uzeri ses cubugu akis sinifi tanimli olmalidir');
  assert.ok(volJs.includes('waveLevel'), 'Kademeli dalga seviyesi hesaplama mantigi tanimli olmalidir');
});




test('Renderer: Sarki durdugunda ses animasyonu yavasca ve zarifce kalkar', () => {
  const css = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'features.css'), 'utf8');
  assert.ok(css.includes('volume-track-arrows-overlay'), 'Ses cubugu ok katmani tanimli olmalidir');
  assert.ok(css.includes('.volume-controls.vol-paused .volume-track-arrows-overlay'), 'Sarki durdugunda ok katmani sonumlendirme kurali tanimli olmalidir');
  assert.ok(css.includes('.volume-controls.vol-paused #volume-icon .vol-max-arrows'), 'Sarki durdugunda hoparlor oklari sonumlendirme kurali tanimli olmalidir');
  assert.ok(css.includes('0.85s'), 'Sonumleme icin yumusak 0.85s gecis suresi uygulanmalidir');

  const volJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'volume-animator.js'), 'utf8');
  assert.ok(volJs.includes('updatePlaybackState'), 'Oynatma durumunu izleyen fonksiyon tanimli olmalidir');
  assert.ok(volJs.includes('vol-paused'), 'vol-paused sinifi oynatici durumuna gore tetiklenmelidir');
  assert.ok(volJs.includes("audio.addEventListener('pause'"), 'Pause olayi icin animasyon sonumleme dinleyicisi olmalidir');
});







test('v22.1: Sol menu minimalist SVG ikonlari ve aktif calan sarki canli ekolayzer rozeti dogrulamasi', () => {
  const html = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'index.html'), 'utf8');
  assert.ok(html.includes('class="nav-icon"'), 'Sol menu butonlarinda nav-icon SVG ikonlari bulunmalidir');

  const css = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'features.css'), 'utf8');
  assert.ok(css.includes('.nav-item .nav-icon'), 'features.css icinde .nav-item .nav-icon stilleri bulunmalidir');
  assert.ok(css.includes('.track-card.playing .card-cover::before'), 'features.css icinde calan sarki rozet kapsulu tanimli olmalidir');
  assert.ok(css.includes('cardPlayingWave'), 'features.css icinde 3 cubuklu dalgalanan ekolayzer animasyonu tanimli olmalidir');
});




test('v23.0: Calan sarki karti ve oynat butonunda canli renk gecisleri dogrulamasi', () => {
  const css = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'features.css'), 'utf8');
  const ambientJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'ambient-animations.js'), 'utf8');

  // 1. Sarki karti uzerindeki eski gri rozetin kaldirilmasi ve simgenin canli tutulmasi
  assert.ok(css.includes('.track-card.playing .card-cover::before'), 'Eski kapsul secicisi korunmalidir');
  assert.ok(css.includes('display: none !important'), 'Eski gri kutu gizlenmis olmalidir');
  assert.ok(css.includes('.track-card.playing .card-play-overlay'), 'Calan sarki karti uzerindeki buton tanimli olmalidir');
  assert.ok(css.includes('cardCharcoalDrift'), 'Sarki calarken hafif hareketli grimsi siyah animasyonu tanimli olmalidir');
  assert.ok(css.includes('saturnYellowOrangeGlow'), 'Sarki durdurulunca saturn sarisi ile turuncu arasi gecis tanimli olmalidir');

  // 2. Alt bar oynat/duraklat butonu (#play-btn) canli renk karmasi
  assert.ok(css.includes('body.audio-playing #play-btn'), 'Sarki calarken #play-btn stili tanimli olmalidir');
  assert.ok(css.includes('neptuneBloodStream'), 'Sarki calarken neptune mavisi ve kan kirmizisi karmasi animasyonu tanimli olmalidir');
  assert.ok(css.includes('body:not(.audio-playing) #play-btn'), 'Sarki durdurulunca #play-btn stili tanimli olmalidir');

  // 3. ambient-animations.js aktif kart ve duraklatma senkronizasyonu
  assert.ok(ambientJs.includes('audio-paused'), 'ambient-animations.js duraklatma sinifi eklemelidir');
  assert.ok(ambientJs.includes('card-play-overlay'), 'ambient-animations.js kart uzerindeki butonu yakalamalidir');
  assert.ok(ambientJs.includes('is-paused'), 'ambient-animations.js karta is-paused sinifi baglamalidir');
});



test('v23.1: Slowed veya Nightcore modundan Normal moda geciste hizin 1.0x olarak sifirlanmasi', () => {
  const fxJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'audio-effects.js'), 'utf8');
  const speedJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'playback-speed.js'), 'utf8');

  // 1. applyFxMode icinde normal moda gecildiginde hedef hizin 1.0 olmasi ve customRate/speed degerlerinin sifirlanmasi
  assert.ok(fxJs.includes("modeId === 'normal'"), 'audio-effects.js normal mod gecis kontrolu icermelidir');
  assert.ok(fxJs.includes("customSettings.customRate = 1.0"), 'audio-effects.js normal moda geciste customRate sifirlamalidir');
  assert.ok(fxJs.includes("customSettings.speed = 1.0"), 'audio-effects.js normal moda geciste speed sifirlamalidir');
  assert.ok(fxJs.includes("persist: (modeId === 'normal')"), 'audio-effects.js normal moda geciste kalici kayit parametresi gondermelidir');

  // 2. getEffectiveRate icinde normal mod icin varsayilan 1.0 hizi
  assert.ok(fxJs.includes("if (currentMode === 'normal') return Number(customSettings.customRate) || 1.0;"), 'audio-effects.js getEffectiveRate normal mod icin guvenli 1.0 donmelidir');

  // 3. playback-speed.js icinde persist parametresi destegi
  assert.ok(speedJs.includes("persist = false"), 'playback-speed.js applyRate icinde persist parametresi desteklenmelidir');
  assert.ok(speedJs.includes("persistManualRate(currentRate)"), 'playback-speed.js persist bayragi ile parca hizini guncellemelidir');
});


test('v24.0: Paylasim Merkezi form elemanlari karanlik tema ve cam efekti dogrulamasi', () => {
  const shareCss = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'share-center.css'), 'utf8');

  // 1. Grid duzeni ve etiket stilleri
  assert.ok(shareCss.includes('.share-metadata-inputs-grid'), 'share-center.css icinde share-metadata-inputs-grid tanimli olmalidir');
  assert.ok(shareCss.includes('.share-input-group'), 'share-center.css icinde share-input-group tanimli olmalidir');

  // 2. Beyaz kutulari engelleyen karanlik arka plan kurali
  assert.ok(shareCss.includes('#view-share input[type="text"]'), 'share-center.css tum metin kutulari icin karanlik stil icermelidir');
  assert.ok(shareCss.includes('#share-author-input'), 'share-center.css paylasan adi kutusunu hedeflemelidir');
  assert.ok(shareCss.includes('#share-genre-input'), 'share-center.css tur/etiket kutusunu hedeflemelidir');
  assert.ok(shareCss.includes('#share-desc-input'), 'share-center.css aciklama notu alanini hedeflemelidir');
  assert.ok(shareCss.includes('rgba(10, 14, 23, 0.85) !important'), 'Karanlik form arka plani tanimli olmalidir');
  assert.ok(shareCss.includes('#38bdf8 !important'), 'Neptune mavi neon odaklama kenarligi tanimli olmalidir');
});

test('v27.0: Kapak ve gorsellerin fareyle suruklenmesi (ghost drag) engellenmistir', () => {
  const featuresCss = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'features.css'), 'utf8');
  assert.ok(featuresCss.includes('-webkit-user-drag: none !important'), 'features.css icinde -webkit-user-drag: none tanimli olmalidir');
  assert.ok(featuresCss.includes('user-drag: none !important'), 'features.css icinde user-drag: none tanimli olmalidir');
  assert.ok(featuresCss.includes('.card-cover img'), 'features.css icinde .card-cover img secicisi yer almalidir');

  const mainCss = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'main-DjtVsxBe.css'), 'utf8');
  assert.ok(mainCss.includes('-webkit-user-drag:none'), 'main-DjtVsxBe.css icinde -webkit-user-drag:none tanimli olmalidir');

  const mainJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'main-BO-Tg4de.js'), 'utf8');
  assert.ok(mainJs.includes('loading="lazy" decoding="async" draggable="false" />'), 'main-BO-Tg4de.js icindeki kart kapaklarinda draggable="false" tanimli olmalidir');

  const runtimeJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'runtime-observability.js'), 'utf8');
  assert.ok(runtimeJs.includes("event.target.tagName === 'IMG'"), 'runtime-observability.js icinde IMG dragstart korumasi bulunmalidir');
  assert.ok(runtimeJs.includes('event.preventDefault()'), 'runtime-observability.js icinde preventDefault cagrisi bulunmalidir');

  const html = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'index.html'), 'utf8');
  assert.ok(html.includes('id="player-cover" alt="" class="player-cover" draggable="false"'), 'index.html calan sarki kapaginda draggable="false" bulunmalidir');
  assert.ok(html.includes('id="lyrics-cover" class="lyrics-cover" alt="" draggable="false"'), 'index.html soz kapaginda draggable="false" bulunmalidir');
});









