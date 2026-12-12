#!/usr/bin/env node
'use strict';

/**
 * Neptune Music: kaynak koddan başlatıcı.
 * Bağımlılıkları doğrular, ONNX Runtime dosyalarını hazırlar ve uygulamayı cargo ile çalıştırır.
 */

const path = require('path');
const { spawn } = require('child_process');
const { runBootstrap } = require('./bootstrap.js');
const { prepareResources } = require('./prepare-resources.js');

const rootDir = path.resolve(__dirname, '..');

function log(msg) {
  console.log(`[neptune-start] ${msg}`);
}

try {
  runBootstrap();
  prepareResources();
} catch (err) {
  console.warn('[neptune-start] Hazırlık uyarısı:', err.message);
}

const appArgs = [];
for (const arg of process.argv.slice(2)) {
  if (arg === '--dev' || arg === '--devtools') process.env.NEPTUNE_DEV = '1';
  appArgs.push(arg);
}

log('Neptune Music kaynak kodundan başlatılıyor...');
const child = spawn('cargo', ['run', '--manifest-path', path.join('src-tauri', 'Cargo.toml'), '--', ...appArgs], {
  cwd: rootDir,
  stdio: 'inherit',
  env: process.env
});

child.on('error', (err) => {
  console.error('[neptune-start] cargo başlatılamadı:', err.message);
  console.error('[neptune-start] Rust araç zincirini kurun: https://rustup.rs');
  process.exit(1);
});

child.on('exit', (code, signal) => {
  if (signal) log(`Uygulama sinyal ile sonlandırıldı: ${signal}`);
  process.exit(code || 0);
});
