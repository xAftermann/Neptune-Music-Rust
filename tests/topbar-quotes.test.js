const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const {
  NEPTUNE_QUOTES,
  formatQuoteWithNeptuneHighlight,
  buildShuffledIndices,
  loadPersistentState,
  savePersistentState
} = require('../dist/renderer/assets/topbar-quotes.js');

test('Topbar Quotes: 100+ soz katalogu ve kullanicinin tum sozleri eksiksiz tanimlidir', () => {
  assert.ok(Array.isArray(NEPTUNE_QUOTES), 'NEPTUNE_QUOTES bir dizi olmalidir');
  assert.ok(NEPTUNE_QUOTES.length >= 108, `En az 108 soz bulunmalidir (mevcut: ${NEPTUNE_QUOTES.length})`);

  assert.ok(
    NEPTUNE_QUOTES.includes("Neptune'nin tek misafiri 1989'da geldi. Çay bile içmeden gitti."),
    'Ilk soz listede yer almalidir'
  );
  assert.ok(
    NEPTUNE_QUOTES.includes("Neptune'ye gitmek imkânsız değil, sadece kimsenin önceliği değil."),
    'Son soz listede yer almalidir'
  );
  assert.ok(
    NEPTUNE_QUOTES.includes("Kimse ziyaret etmesede Neptune dönmeye devam eder (milyarlarca yıl olduğu gibi)"),
    'Ornek soz 1 listede yer almalidir'
  );
  assert.ok(
    NEPTUNE_QUOTES.includes("Belkide dönmeyi Neptune seçmemiştir"),
    'Ornek soz 2 listede yer almalidir'
  );
  assert.ok(
    NEPTUNE_QUOTES.includes("Neptune'nin çok fazla elması vardır fakat değerlendirecek bir imkanı yoktur."),
    'Ornek soz 3 listede yer almalidir'
  );
});

test('Topbar Quotes: tum sozler soylenmeden ayni soz 2 kere soylenmez ve rastgele secilir', () => {
  const total = NEPTUNE_QUOTES.length;
  const indices = buildShuffledIndices(total, -1);
  assert.equal(indices.length, total, 'Destedeki indeks sayisi soz sayisina esit olmalidir');

  const uniqueSet = new Set(indices);
  assert.equal(uniqueSet.size, total, 'Destedeki tum sozler benzersiz olmalidir, hicbir soz tekrarlanmamalidir');

  // Sirali (0, 1, 2, ...) olmadigini, rastgele karistirildigini dogrula
  const sequential = Array.from({ length: total }, (_, i) => i);
  const isIdentical = indices.every((val, i) => val === sequential[i]);
  assert.equal(isIdentical, false, 'Sira rastgele dagitilmis olmalidir, duzenli olmamalidir');

  // Kalicilik ve deste bitince yeni deste olusturma testi
  const mockStorage = new Map();
  global.localStorage = {
    getItem: (k) => mockStorage.get(k) || null,
    setItem: (k, v) => mockStorage.set(k, String(v))
  };

  const state1 = loadPersistentState(total);
  assert.equal(state1.deck.length, total);
  assert.equal(state1.pos, 0);

  savePersistentState(state1.deck, 5);
  const state2 = loadPersistentState(total);
  assert.equal(state2.pos, 5);
  assert.deepEqual(state2.deck, state1.deck);
});

test('Topbar Quotes: Neptune kelimesi her sozde havali Neptune mavisi sinifi ile vurgulanir', () => {
  const sample = "Güneş'in ışığı Neptune'ye dört saatte ulaşır. Neptune bu gecikmeye çoktan alıştı.";
  const formatted = formatQuoteWithNeptuneHighlight(sample);
  const matches = formatted.match(/<span class="neptune-quote-highlight">Neptune<\/span>/g) || [];
  assert.equal(matches.length, 2, 'Cumledeki iki Neptune kelimesi de neptune-quote-highlight ile sarilmalidir');
});

test('Topbar Quotes: sekme degisimlerinde kaymamasi icin flex-end ile saga ve kontrollere sabitlenmistir', () => {
  const css = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/accessibility.css'), 'utf8');
  assert.ok(css.includes('justify-content: flex-end'), 'topbar-drag veya ticker flex-end ile saga sabitlenmelidir');
  assert.ok(css.includes('.neptune-quote-highlight'), 'CSS icinde .neptune-quote-highlight tanimli olmalidir');
  assert.ok(css.includes('#42b8ff'), 'Neptune mavisi (#42b8ff) vurgusu tanimli olmalidir');

  const html = fs.readFileSync(path.join(__dirname, '../dist/renderer/index.html'), 'utf8');
  assert.ok(html.includes('id="topbar-quote-ticker"'), 'index.html icinde quote ticker bulunmalidir');
  assert.ok(html.includes('src="./assets/topbar-quotes.js"'), 'topbar-quotes.js index.html icinde yuklenmelidir');
});
