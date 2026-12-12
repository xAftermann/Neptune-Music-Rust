'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

const rootDir = path.join(__dirname, '..');

function extractI18nDictionaryAndDetector() {
  const mainJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'main-BO-Tg4de.js'), 'utf8');
  const startIdx = mainJs.indexOf('var e = {');
  const endMarker = 't = (localStorage.getItem(`languageChosenByUser`)';
  const endIdx = mainJs.indexOf(endMarker);
  assert.ok(startIdx > 0 && endIdx > startIdx, 'Sözlük bloğu main-BO-Tg4de.js içinde bulunmalıdır');

  // Son virgülü noktalı virgüle çevirip vm içinde çalıştır
  const snippet = mainJs.slice(startIdx, endIdx).trim().replace(/,\s*$/, ';');
  const ctx = { navigator: { language: 'en-US' } };
  vm.runInNewContext(`${snippet}\nthis.dict = e;\nthis.detect = detectSystemDefaultLang;`, ctx);
  return { dict: ctx.dict, detect: ctx.detect };
}

test('i18n: tr, en, hu ve ru sözlükleri %100 anahtar eşitliğine sahiptir ve boş çeviri içermez', () => {
  const { dict } = extractI18nDictionaryAndDetector();
  const langs = ['tr', 'en', 'hu', 'ru'];

  for (const lang of langs) {
    assert.ok(dict[lang] && typeof dict[lang] === 'object', `${lang} sözlüğü tanımlı olmalıdır`);
  }

  const trKeys = Object.keys(dict.tr).sort();
  assert.ok(trKeys.length >= 600, `Sözlük en az 600 anahtar içermelidir (mevcut: ${trKeys.length})`);

  for (const lang of ['en', 'hu', 'ru']) {
    const langKeys = Object.keys(dict[lang]).sort();
    const missingInLang = trKeys.filter((k) => !(k in dict[lang]));
    const extraInLang = langKeys.filter((k) => !(k in dict.tr));

    assert.deepEqual(missingInLang, [], `${lang} sözlüğünde eksik anahtar bulunmamalıdır`);
    assert.deepEqual(extraInLang, [], `${lang} sözlüğünde fazladan anahtar bulunmamalıdır`);
    assert.equal(langKeys.length, trKeys.length, `${lang} anahtar sayısı tr ile birebir aynı olmalıdır`);
  }

  // Hiçbir dilde boş metin olmamalıdır
  for (const lang of langs) {
    for (const [key, val] of Object.entries(dict[lang])) {
      assert.equal(typeof val, 'string', `${lang}.${key} metin olmalıdır`);
      assert.ok(val.trim().length > 0, `${lang}.${key} boş bırakılmamalıdır`);
    }
  }
});

test('i18n: Sistem dili algılayıcısı (detectSystemDefaultLang) ve Endonym dil seçenekleri kurallara uyar', () => {
  const { detect } = extractI18nDictionaryAndDetector();

  assert.equal(detect('tr-TR'), 'tr');
  assert.equal(detect('tr'), 'tr');
  assert.equal(detect('az-AZ'), 'tr');
  assert.equal(detect('hu-HU'), 'hu');
  assert.equal(detect('ru-RU'), 'ru');
  assert.equal(detect('en-US'), 'en');
  assert.equal(detect('de-DE'), 'en');
  assert.equal(detect('fr-FR'), 'en');
  assert.equal(detect(''), 'en');

  const html = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'index.html'), 'utf8');
  assert.ok(html.includes('Türkçe'), 'Ayarlar dil seçeneğinde Türkçe kendi ana dilinde yer almalıdır');
  assert.ok(html.includes('English'), 'Ayarlar dil seçeneğinde English kendi ana dilinde yer almalıdır');
  assert.ok(html.includes('Magyar'), 'Ayarlar dil seçeneğinde Magyar kendi ana dilinde yer almalıdır');
  assert.ok(html.includes('Русский'), 'Ayarlar dil seçeneğinde Русский kendi ana dilinde yer almalıdır');
});

test('error-notifications: Hata olmadığında gizli kalır, hata geldiğinde görünür ve temizlenince kapanır', async () => {
  const scriptSource = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'error-notifications.js'), 'utf8');

  function makeElement(tag) {
    const children = [];
    const listeners = {};
    const styles = {};
    const classSet = new Set();
    return {
      tagName: tag.toUpperCase(),
      id: '',
      hidden: false,
      textContent: '',
      _innerHTML: '',
      get innerHTML() { return this._innerHTML; },
      set innerHTML(val) {
        this._innerHTML = val;
        children.length = 0;
        if (val.includes('nav-error-label')) {
          const span = makeElement('span');
          span.className = 'nav-error-label';
          span.textContent = 'Hata Bildirimi';
          children.push(span);
        }
        if (val.includes('clear-session-errors')) {
          const header = makeElement('div');
          header.className = 'view-header';
          const h2 = makeElement('h2');
          header.appendChild(h2);
          const clearBtn = makeElement('button');
          clearBtn.id = 'clear-session-errors';
          const hint = makeElement('p');
          hint.className = 'settings-hint';
          const list = makeElement('div');
          list.id = 'session-error-list';
          children.push(header, clearBtn, hint, list);
        }
      },
      set className(v) {
        classSet.clear();
        String(v || '').split(/\s+/).filter(Boolean).forEach((c) => classSet.add(c));
      },
      get className() { return [...classSet].join(' '); },
      classList: {
        add: (...cls) => cls.forEach((c) => classSet.add(c)),
        remove: (...cls) => cls.forEach((c) => classSet.delete(c)),
        toggle: (c, force) => {
          const shouldAdd = force !== undefined ? Boolean(force) : !classSet.has(c);
          if (shouldAdd) classSet.add(c); else classSet.delete(c);
        },
        contains: (c) => classSet.has(c)
      },
      style: {
        setProperty: (k, v) => { styles[k] = v; },
        removeProperty: (k) => { delete styles[k]; },
        get display() { return styles.display || ''; }
      },
      children,
      appendChild(child) { children.push(child); return child; },
      append(...nodes) { children.push(...nodes); },
      addEventListener(evt, fn) {
        if (!listeners[evt]) listeners[evt] = [];
        listeners[evt].push(fn);
      },
      trigger(evt, payload = {}) {
        for (const fn of (listeners[evt] || [])) fn(payload);
      },
      querySelector(sel) {
        for (const ch of children) {
          if (sel === '.nav-error-label' && ch.className === 'nav-error-label') return ch;
          if (sel === '#clear-session-errors' && ch.id === 'clear-session-errors') return ch;
          if (sel === '#session-error-list' && ch.id === 'session-error-list') return ch;
          if (sel === '.settings-hint' && ch.className === 'settings-hint') return ch;
          if (sel === '.view-header h2' && ch.className === 'view-header') return ch.children[0];
        }
        return null;
      }
    };
  }

  const nav = makeElement('nav');
  const main = makeElement('main');
  const homeBtn = makeElement('button');
  homeBtn.dataset = { view: 'home' };
  let homeClicked = false;
  homeBtn.click = () => { homeClicked = true; };

  let errorCallback = null;
  let clearedCount = 0;

  const fakeWindow = {
    addEventListener: () => {},
    neptune: {
      onAppError: (cb) => { errorCallback = cb; },
      getSessionErrors: async () => [],
      clearSessionErrors: async () => { clearedCount++; },
      describeError: (src, msg) => `Açıklama: ${msg}`,
      reportRendererError: () => {}
    }
  };

  const fakeDocument = {
    documentElement: { lang: 'tr' },
    createElement: (tag) => makeElement(tag),
    querySelector: (sel) => {
      if (sel === '.sidebar .nav') return nav;
      if (sel === '.main') return main;
      if (sel === '.nav-item[data-view="home"]') return homeBtn;
      return null;
    },
    querySelectorAll: (sel) => {
      if (sel === '.main > section.content') return main.children;
      if (sel === '.sidebar .nav-item') return nav.children;
      return [];
    }
  };

  vm.runInNewContext(scriptSource, {
    window: fakeWindow,
    document: fakeDocument,
    MutationObserver: class { observe() {} },
    HTMLMediaElement: class {},
    Date
  });

  // Asenkron getSessionErrors çözümünü bekle
  await new Promise((r) => setTimeout(r, 10));

  const navErrorBtn = nav.children.find((c) => c.id === 'nav-errors');
  const viewErrors = main.children.find((c) => c.id === 'view-errors');
  assert.ok(navErrorBtn, '#nav-errors butonu oluşturulmalıdır');
  assert.ok(viewErrors, '#view-errors görünümü oluşturulmalıdır');

  // 1. Başlangıçta hata yokken gizli olmalıdır
  assert.equal(navErrorBtn.hidden, true);
  assert.equal(navErrorBtn.style.display, 'none');
  assert.equal(viewErrors.hidden, true);

  // 2. Hata geldiğinde görünür olmalıdır
  errorCallback({ id: 'err-1', source: 'yt-dlp', message: 'Bağlantı koptu', time: Date.now() });
  assert.equal(navErrorBtn.hidden, false);
  assert.equal(navErrorBtn.style.display, '');
  assert.equal(navErrorBtn.classList.contains('error-pulse'), true);

  // 3. Butona tıklandığında görünüm açılmalı ve pulse kalkmalıdır
  navErrorBtn.trigger('click');
  assert.equal(viewErrors.hidden, false);
  assert.equal(navErrorBtn.classList.contains('active'), true);
  assert.equal(navErrorBtn.classList.contains('error-pulse'), false);

  // 4. Temizle butonuna basıldığında hatalar silinmeli, buton tekrar gizlenmeli ve home sekmesine dönülmelidir
  const clearBtn = viewErrors.querySelector('#clear-session-errors');
  clearBtn.trigger('click');
  await new Promise((r) => setTimeout(r, 10));

  assert.equal(clearedCount, 1);
  assert.equal(navErrorBtn.hidden, true);
  assert.equal(navErrorBtn.style.display, 'none');
  assert.equal(viewErrors.hidden, true);
  assert.equal(homeClicked, true);
});

test('startup-splash: Açılış yükleme ekranında yasal sorumluluk reddi yer alır ve onay akışı çalışır', () => {
  const html = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'index.html'), 'utf8');
  const css = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'features.css'), 'utf8');
  const mainJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'main-BO-Tg4de.js'), 'utf8');

  // 1. HTML yapısı ve i18n etiketleri
  assert.ok(html.includes('id="startup-splash"'), 'index.html startup-splash perdesi içermelidir');
  assert.ok(html.includes('class="startup-disclaimer-box"'), 'index.html yasal sorumluluk reddi kutusu içermelidir');
  assert.ok(html.includes('data-i18n="legal.splashBadge"'), 'index.html legal.splashBadge etiketi içermelidir');
  assert.ok(html.includes('data-i18n="legal.title"'), 'index.html legal.title etiketi içermelidir');
  assert.ok(html.includes('data-i18n="legal.p1"'), 'index.html legal.p1 etiketi içermelidir');
  assert.ok(html.includes('data-i18n="legal.p2"'), 'index.html legal.p2 etiketi içermelidir');
  assert.ok(html.includes('data-i18n="legal.p3"'), 'index.html legal.p3 etiketi içermelidir');
  assert.ok(html.includes('id="startup-accept-btn"'), 'index.html kabul et ve başlat butonu içermelidir');

  // 2. CSS stilleri
  assert.ok(css.includes('.startup-splash'), 'features.css .startup-splash sınıfı içermelidir');
  assert.ok(css.includes('.startup-splash.splash-dismissed'), 'features.css .startup-splash.splash-dismissed sınıfı içermelidir');
  assert.ok(css.includes('.startup-disclaimer-box'), 'features.css .startup-disclaimer-box stili içermelidir');
  assert.ok(css.includes('.startup-accept-btn'), 'features.css .startup-accept-btn stili içermelidir');

  // 3. JavaScript başlatma ve kapatma mantığı
  assert.ok(mainJs.includes('initStartupSplash'), 'main-BO-Tg4de.js initStartupSplash fonksiyonu içermelidir');
  assert.ok(mainJs.includes('neptune_disclaimer_accepted'), 'main-BO-Tg4de.js kabul durumu için neptune_disclaimer_accepted kontrol etmelidir');
  assert.ok(mainJs.includes('splash-dismissed'), 'main-BO-Tg4de.js kapanışta splash-dismissed eklemelidir');
  assert.ok(mainJs.includes('legalDisclaimerAccepted'), 'main-BO-Tg4de.js kalıcı ayar kontrolü yapmalıdır');
  const precheck = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'disclaimer-precheck.js'), 'utf8');
  assert.ok(precheck.includes('neptune_disclaimer_accepted') && precheck.includes("classList.add('disclaimer-accepted')"), 'disclaimer-precheck.js tekrarlı açılışta yasal uyarıyı engellemek için anlık denetim içermelidir');
  const precheckTag = html.match(/<script\b[^>]*src="\.\/assets\/disclaimer-precheck\.js"[^>]*>/);
  assert.ok(precheckTag, 'index.html disclaimer-precheck.js dosyasını yüklemelidir');
  assert.ok(!/\b(defer|async|type="module")\b/.test(precheckTag[0]), 'disclaimer-precheck.js ilk çizimden önce çalışmak için eşzamanlı yüklenmelidir');
  assert.ok(html.indexOf(precheckTag[0]) < html.indexOf('<body'), 'disclaimer-precheck.js <head> içinde yüklenmelidir');
  assert.ok(css.includes('html.disclaimer-accepted #startup-splash'), 'features.css onaylanmış uyarı için anında gizleme stili içermelidir');

  // 5. Yasal uyarı pas geçilirse veya reddedilirse kurulumu iptal etme denetimi
  assert.ok(html.includes('id="startup-decline-btn"'), 'index.html reddet ve kurulumu iptal et butonu içermelidir');
  assert.ok(css.includes('.startup-decline-btn'), 'features.css .startup-decline-btn stili içermelidir');
  assert.ok(mainJs.includes('quitApp'), 'main-BO-Tg4de.js reddetme durumunda uygulamayı kapatmak için quitApp çağrısı içermelidir');
  const bridgeJs = fs.readFileSync(path.join(rootDir, 'src-tauri', 'bridge', 'neptune-api.js'), 'utf8');
  assert.ok(bridgeJs.includes('quitApp'), 'köprü quitApp işlevi içermelidir');
});

test('CSP: Arayüz satır içi betik ve satır içi olay işleyicisi kullanmaz', () => {
  const rendererDir = path.join(rootDir, 'dist', 'renderer');
  const htmlFiles = fs.readdirSync(rendererDir).filter((name) => name.endsWith('.html'));
  const assetFiles = fs.readdirSync(path.join(rendererDir, 'assets')).filter((name) => name.endsWith('.js'));
  const inlineHandler = /<[a-zA-Z][^<>]*\son[a-z]+\s*=\s*["'\\]/;

  for (const name of htmlFiles) {
    const html = fs.readFileSync(path.join(rendererDir, name), 'utf8');
    const inlineScripts = (html.match(/<script\b[^>]*>/g) || []).filter((tag) => !/\ssrc=/.test(tag));
    assert.deepEqual(inlineScripts, [], `${name} satır içi <script> içermemelidir`);
    assert.ok(!inlineHandler.test(html), `${name} satır içi olay işleyicisi içermemelidir`);
    assert.ok(!/script-src[^;]*unsafe-inline/.test(html), `${name} script-src unsafe-inline içermemelidir`);
  }
  for (const name of assetFiles) {
    const source = fs.readFileSync(path.join(rendererDir, 'assets', name), 'utf8');
    assert.ok(!inlineHandler.test(source), `${name} HTML şablonlarında satır içi olay işleyicisi içermemelidir`);
  }

  const discordAuth = fs.readFileSync(path.join(rendererDir, 'assets', 'discord-auth.js'), 'utf8');
  assert.equal((discordAuth.match(/bindAvatarFallback\(/g) || []).length, 3, 'Discord avatarlarının yedeği addEventListener ile bağlanmalıdır');
});

test('player-title: Uygulama açılışında geri yüklenen şarkı başlığının i18n çeviri döngüsünde ezilmesi engellenir', () => {
  const mainJs = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'assets', 'main-BO-Tg4de.js'), 'utf8');

  // 1. J fonksiyonunda sarki yuklenirken data-i18n kaldirilmalidir
  assert.ok(
    mainJs.includes('ar.removeAttribute(`data-i18n`)') || mainJs.includes("ar.removeAttribute('data-i18n')"),
    'main-BO-Tg4de.js J fonksiyonunda ar.removeAttribute(data-i18n) cagrilmalidir'
  );

  // 2. Ceviri dongusunde (r fonksiyonu) calan sarki varken player-title ezilmemelidir
  assert.ok(
    mainJs.includes('e.id === `player-title`') || mainJs.includes("e.id === 'player-title'"),
    'main-BO-Tg4de.js i18n dongusu player-title ozel kontrolu icermelidir'
  );

  // 3. Ao (resumePlayback) icinde yedek sarki yukleme ve baslik koruma bulunmalidir
  assert.ok(
    mainJs.includes('if (!t && e.track)'),
    'Ao fonksiyonunda harici veya kütüphane dışı şarkı için fallback bulunmalıdır'
  );
});
