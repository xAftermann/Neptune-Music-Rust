'use strict';

/**
 * Sürüm paketine girecek ikili dosyaları denetler.
 * ONNX Runtime DLL'leri geliştirme bağımlılığından src-tauri/resources/ort altına kopyalanır.
 */

const fs = require('fs');
const path = require('path');

const rootDir = path.resolve(__dirname, '..');
const ortTarget = path.join(rootDir, 'src-tauri', 'resources', 'ort');
const ortSource = path.join(rootDir, 'node_modules', 'onnxruntime-node', 'bin', 'napi-v3', 'win32', 'x64');
const ORT_FILES = ['onnxruntime.dll', 'DirectML.dll'];
const REQUIRED = [
  path.join('node_modules', 'ffmpeg-static', 'ffmpeg.exe'),
  path.join('node_modules', 'yt-dlp-exec', 'bin', 'yt-dlp.exe'),
  path.join('vendor', 'node.exe'),
  path.join('vendor', 'python311', 'python.exe')
];

function prepareOrt() {
  fs.mkdirSync(ortTarget, { recursive: true });
  for (const name of ORT_FILES) {
    const source = path.join(ortSource, name);
    const target = path.join(ortTarget, name);
    if (fs.existsSync(source)) {
      fs.copyFileSync(source, target);
    }
    if (!fs.existsSync(target)) {
      throw new Error(`${name} bulunamadı. Önce "npm install" çalıştırın.`);
    }
  }
}

function verifyRequired() {
  const missing = REQUIRED.filter((relative) => !fs.existsSync(path.join(rootDir, relative)));
  if (missing.length > 0) {
    throw new Error(`Eksik paket dosyaları: ${missing.join(', ')}. "npm run bootstrap" çalıştırın.`);
  }
}

function prepareResources() {
  // Tauri bu klasörü derlemeden önce arar; içeriğini src-tauri/build.rs doldurur.
  fs.mkdirSync(path.join(rootDir, 'src-tauri', '.frontend'), { recursive: true });
  prepareOrt();
  verifyRequired();
  console.log('[resources] Paket dosyaları hazır.');
}

if (require.main === module) {
  try {
    prepareResources();
  } catch (err) {
    console.error(`[resources] ${err.message}`);
    process.exit(1);
  }
}

module.exports = { prepareResources };
