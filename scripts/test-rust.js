#!/usr/bin/env node
'use strict';

/**
 * Rust testlerini çalıştırır.
 *
 * MSVC araç zincirinde `cargo test` doğrudan çalışır. GNU araç zincirinde derlenen test ikilileri
 * Common Controls 6 bildirimini içermez ve `rfd` içindeki TaskDialogIndirect yüklenemediği için
 * açılmadan çöker (STATUS_ENTRYPOINT_NOT_FOUND). Bu betik GNU'da test ikililerinin gömülü bildirimini
 * aynı uzunlukta bir Common Controls 6 bildirimiyle değiştirir, gereken DLL'leri yanlarına koyar ve
 * ikilileri kendisi çalıştırır. Depodaki hiçbir dosya değişmez.
 *
 * Kullanım: node scripts/test-rust.js [test süzgeci]
 */

const fs = require('fs');
const path = require('path');
const { spawnSync } = require('child_process');

const rootDir = path.resolve(__dirname, '..');
const manifestPath = path.join(rootDir, 'src-tauri', 'Cargo.toml');
const filter = process.argv.slice(2);

const COMMON_CONTROLS = [
  '<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">',
  '<dependency><dependentAssembly>',
  '<assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0" processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/>',
  '</dependentAssembly></dependency>',
  '</assembly>'
].join('');

function hostIsGnu() {
  const info = spawnSync('rustc', ['-vV'], { encoding: 'utf8' });
  return /host:.*windows-gnu/.test(info.stdout || '');
}

function patchManifest(file) {
  const data = fs.readFileSync(file);
  const text = data.toString('latin1');
  if (text.includes('Microsoft.Windows.Common-Controls')) return true;
  const start = text.indexOf('<assembly');
  const endTag = '</assembly>';
  const end = text.indexOf(endTag, start);
  if (start < 0 || end < 0) return false;
  const length = end + endTag.length - start;
  if (COMMON_CONTROLS.length > length) return false;
  Buffer.from(COMMON_CONTROLS.padEnd(length, ' '), 'latin1').copy(data, start);
  fs.writeFileSync(file, data);
  return true;
}

function testExecutables() {
  const build = spawnSync('cargo', ['test', '--manifest-path', manifestPath, '--no-run', '--message-format=json-render-diagnostics'], { cwd: rootDir, encoding: 'utf8', maxBuffer: 1 << 28, stdio: ['ignore', 'pipe', 'inherit'] });
  if (build.status !== 0) process.exit(build.status || 1);
  const files = [];
  for (const line of build.stdout.split(/\r?\n/)) {
    if (!line.startsWith('{')) continue;
    try {
      const message = JSON.parse(line);
      if (message.reason === 'compiler-artifact' && message.executable && message.profile?.test) files.push(message.executable);
    } catch {
      // JSON olmayan satırlar yok sayılır.
    }
  }
  return files;
}

/**
 * Hedef klasör geçici klasördeyse Windows temizliği profil klasöründeki DLL kopyalarını silebilir.
 * webview2-com-sys DLL'i kendi derleme çıktısında da tutar; o kopya yedek olarak kullanılır.
 */
function buildOutputCopies(targetDebug, dll) {
  const root = path.join(targetDebug, 'build', 'webview2-com-sys');
  if (dll !== 'WebView2Loader.dll' || !fs.existsSync(root)) return [];
  return fs.readdirSync(root).map((hash) => path.join(root, hash, 'out', 'x64', dll));
}

function main() {
  const gnu = hostIsGnu();
  if (!gnu) {
    const result = spawnSync('cargo', ['test', '--manifest-path', manifestPath, ...(filter.length ? ['--', ...filter] : [])], { cwd: rootDir, stdio: 'inherit' });
    process.exit(result.status ?? 1);
  }
  console.log('[test-rust] GNU araç zinciri algılandı; test ikilileri Common Controls bildirimiyle çalıştırılıyor.');
  // CARGO_TARGET_DIR başka bir klasörü gösteriyorsa (ör. temiz çalışma ağacı denemesi) DLL'ler oradan alınır.
  const targetDebug = path.join(process.env.CARGO_TARGET_DIR ? path.resolve(process.env.CARGO_TARGET_DIR) : path.join(rootDir, 'src-tauri', 'target'), 'debug');
  const resourceOrt = path.join(rootDir, 'src-tauri', 'resources', 'ort');
  let failed = 0;
  let total = 0;
  for (const exe of testExecutables()) {
    if (!patchManifest(exe)) {
      console.error(`[test-rust] Bildirim değiştirilemedi: ${exe}`);
      failed += 1;
      continue;
    }
    for (const dll of ['DirectML.dll', 'WebView2Loader.dll']) {
      const source = [path.join(targetDebug, dll), path.join(resourceOrt, dll), ...buildOutputCopies(targetDebug, dll)].find((candidate) => fs.existsSync(candidate)) || path.join(targetDebug, dll);
      const target = path.join(path.dirname(exe), dll);
      if (fs.existsSync(source) && !fs.existsSync(target)) fs.copyFileSync(source, target);
    }
    const run = spawnSync(exe, filter, { cwd: path.join(rootDir, 'src-tauri'), encoding: 'utf8', maxBuffer: 1 << 28 });
    const out = `${run.stdout || ''}${run.stderr || ''}`;
    const summary = [...out.matchAll(/test result: (\w+)\. (\d+) passed; (\d+) failed/g)].map((m) => ({ ok: m[1] === 'ok', passed: Number(m[2]), failed: Number(m[3]) }));
    const passed = summary.reduce((sum, s) => sum + s.passed, 0);
    total += passed;
    const bad = run.status !== 0;
    console.log(`${path.basename(exe)}: ${passed} geçti${bad ? `, ÇIKIŞ KODU ${run.status}` : ''}`);
    if (bad) {
      failed += 1;
      console.log(out.split(/\r?\n/).filter((l) => /FAILED|panicked|failures:|^---- /.test(l)).slice(0, 20).join('\n'));
    }
  }
  console.log(`[test-rust] Toplam ${total} test geçti, ${failed} ikili başarısız.`);
  process.exit(failed ? 1 : 0);
}

main();
