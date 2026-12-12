'use strict';

// Testlerde arayüz metinleri gerçek ana sözlükten çevrilir; böylece eksik ya da yanlış anahtar hemen görünür.
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

let cached = null;

function loadDict() {
  if (cached) return cached;
  const main = fs.readFileSync(path.join(__dirname, '..', '..', 'dist', 'renderer', 'assets', 'main-BO-Tg4de.js'), 'utf8');
  const start = main.indexOf('var e = {');
  const end = main.indexOf('\n  detectSystemDefaultLang = ');
  cached = vm.runInNewContext('(' + main.slice(start + 'var e = '.length, end).trim().replace(/,$/, '') + ')');
  return cached;
}

/** Ana uygulamadaki window.__neptuneT ile aynı biçimde çalışan çevirici. */
function translator(lang) {
  const dict = loadDict();
  return (key, vars) => Object.entries(vars || {}).reduce(
    (text, [k, v]) => text.split('{' + k + '}').join(v),
    dict[lang][key] ?? dict.en[key] ?? dict.tr[key] ?? key
  );
}

module.exports = { loadDict, translator };
