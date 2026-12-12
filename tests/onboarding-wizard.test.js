// Neptune Music - Gelismis Ilk Acilis Kurulum Rehberi (Onboarding Wizard) Test Paketi

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const ROOT_DIR = path.resolve(__dirname, '..');
const INDEX_HTML_FILE = path.join(ROOT_DIR, 'dist', 'renderer', 'index.html');
const WIZARD_JS_FILE = path.join(ROOT_DIR, 'dist', 'renderer', 'assets', 'onboarding-wizard.js');
const WIZARD_CSS_FILE = path.join(ROOT_DIR, 'dist', 'renderer', 'assets', 'onboarding-wizard.css');
const MAIN_JS_FILE = path.join(ROOT_DIR, 'dist', 'renderer', 'assets', 'main-BO-Tg4de.js');


test('Onboarding Wizard: index.html DOM elemanlari, CSS/JS baglantilari ve ayarlar paneli dogrulamasi', () => {
  assert.ok(fs.existsSync(INDEX_HTML_FILE), 'index.html dosyasi mevcut olmalidir');
  const html = fs.readFileSync(INDEX_HTML_FILE, 'utf8');

  // CSS ve JS yuklemeleri
  assert.ok(html.includes('onboarding-wizard.css'), 'onboarding-wizard.css baglantisi olmalidir');
  assert.ok(html.includes('onboarding-wizard.js'), 'onboarding-wizard.js script baglantisi olmalidir');

  // Modal yapisi
  assert.ok(html.includes('id="neptune-onboarding-wizard"'), 'Sihirbaz ana overlay elementi bulunmalidir');
  assert.ok(html.includes('id="wizard-podium"'), 'Merkez podyum alani bulunmalidir');
  assert.ok(html.includes('id="wizard-prev-btn"'), 'Geri butonu bulunmalidir');
  assert.ok(html.includes('id="wizard-next-btn"'), 'Ileri butonu bulunmalidir');
  assert.ok(html.includes('id="wizard-skip-btn"'), 'Varsayilanlarla basla butonu bulunmalidir');

  // Ayarlar sekmesindeki yeniden acma butonu
  assert.ok(html.includes('id="btn-reopen-onboarding-wizard"'), 'Ayarlar icinde sihirbazi tekrar acma dugmesi bulunmalidir');
  assert.ok(html.includes('data-keywords="kurulum rehberi ilk acilis sihirbaz ai gpu cpu model onboarding wizard"'), 'Ayarlar arama anahtar kelimeleri eksiksiz olmalidir');
});

test('Onboarding Wizard: onboarding-wizard.js 4 adimli podyum mantigi ve merkez-onerilen secim mimarisi', () => {
  assert.ok(fs.existsSync(WIZARD_JS_FILE), 'onboarding-wizard.js dosyasi mevcut olmalidir');
  const jsContent = fs.readFileSync(WIZARD_JS_FILE, 'utf8');

  // 4 Adim tanimliligi
  assert.ok(jsContent.includes("'ai-hardware'"), '1. Adim: Donanim Hizlandirma Motoru');
  assert.ok(jsContent.includes("'ai-models'"), '2. Adim: Cevrimdisi AI Model Kalitesi');
  assert.ok(jsContent.includes("'stage-performance'"), '3. Adim: Sahne ve Performans Tercihi');
  assert.ok(jsContent.includes("'audio-quality'"), '4. Adim: Ses Akisi ve Indirme Kalitesi');

  // Onerilen secimlerin ortada ve isRecommended olmasi
  assert.ok(jsContent.includes('isRecommended: true'), 'Onerilen kartlar isRecommended bayragina sahip olmalidir');
  assert.ok(jsContent.includes("' is-recommended'"), 'Onerilen kartlara ozel is-recommended sinifi atanmalidir');
  assert.ok(jsContent.includes('window.__neptuneOpenWizard'), 'Global sihirbaz tetikleme fonksiyonu pencereye kaydedilmelidir');
  assert.ok(jsContent.includes('finishWizard'), 'Sihirbazi tamamlama ve ayarlari setSettings ile kaydetme blogu olmalidir');
});

test('Onboarding Wizard: onboarding-wizard.css animasyonlar ve merkezdeki buyuk podyum stili', () => {
  assert.ok(fs.existsSync(WIZARD_CSS_FILE), 'onboarding-wizard.css dosyasi mevcut olmalidir');
  const cssContent = fs.readFileSync(WIZARD_CSS_FILE, 'utf8');

  // Kullanici talebi: onerilen seyler daha buyuk boyutda ve tam ekranin ortasinda ciksin
  assert.ok(cssContent.includes('.wizard-card.is-recommended'), 'Onerilen kart ozel sinifi tanimli olmalidir');
  assert.ok(cssContent.includes('scale(1.08)'), 'Onerilen kart diger kartlara gore daha buyuk olmalidir (scale 1.08)');
  assert.ok(cssContent.includes('wizard-recommended-ribbon'), 'Onerilen kart uzerinde parlayan rozet stili olmalidir');
  assert.ok(cssContent.includes('wizardAuroraPulse'), 'Kozmik arkaplan aurora animasyonu tanimli olmalidir');
});




test('Onboarding Wizard: kurulum tamamlanmissa yalnizca ekran karti adimi acilir ve model secimi aiModel ayarina yazilir', () => {
  const js = fs.readFileSync(WIZARD_JS_FILE, 'utf8');
  assert.ok(js.includes('openWizard(false, true)'), 'GPU secimi eksikse yalnizca kart adimi acilmalidir');
  assert.ok(/if \(gpuOnly\) \{\s*closeWizardOverlay\(\);/.test(js), 'Yalnizca kart adiminda diger ayarlar yazilmamalidir');
  assert.ok(js.includes("const WHISPER_TO_AI_MODEL = { base: 'base', medium: 'large-v3-turbo', large: 'large-v3' };"), 'Whisper secimi uygulamanin aiModel degerlerine eslenmelidir');
  assert.ok(js.includes('aiModel: WHISPER_TO_AI_MODEL[whisperModel]'), 'Sihirbaz aiModel ayarini kaydetmelidir');
});
test('Onboarding Wizard: CPU secenegi kart listesinde bir kez gosterilir', () => {
  const js = fs.readFileSync(WIZARD_JS_FILE, 'utf8');
  assert.ok(js.includes('gpus.filter((gpu) => !gpu.isCpu)'), 'Arka ucun CPU girdisi ayrica eklenen CPU kartiyla cift gorunmemelidir');
});
