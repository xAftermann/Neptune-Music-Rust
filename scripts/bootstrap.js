'use strict';

/**
 * Neptune Music: bağımlılık denetimi.
 * Çalışma zamanının ihtiyaç duyduğu ffmpeg ve yt-dlp ikililerini doğrular, eksikse paket betiğiyle indirir.
 * npm 11 yaşam döngüsü betiklerini engellediği için bu adım elle de çalıştırılabilir.
 */

const fs = require('fs');
const path = require('path');
const { execFileSync } = require('child_process');

function log(msg) {
  console.log(`[bootstrap] ${msg}`);
}

function runInstallScript(label, script) {
  if (!fs.existsSync(script)) return false;
  log(`${label} ikili dosyası eksik; kurulum betiği çalıştırılıyor...`);
  execFileSync(process.execPath, [script], { stdio: 'inherit' });
  return true;
}

function verifyFfmpeg() {
  const moduleDir = path.join(__dirname, '..', 'node_modules', 'ffmpeg-static');
  if (fs.existsSync(path.join(moduleDir, process.platform === 'win32' ? 'ffmpeg.exe' : 'ffmpeg'))) return true;
  return runInstallScript('ffmpeg', path.join(moduleDir, 'install.js'));
}

function verifyYtDlp() {
  const moduleDir = path.join(__dirname, '..', 'node_modules', 'yt-dlp-exec');
  if (fs.existsSync(path.join(moduleDir, 'bin', process.platform === 'win32' ? 'yt-dlp.exe' : 'yt-dlp'))) return true;
  return runInstallScript('yt-dlp', path.join(moduleDir, 'scripts', 'postinstall.js'));
}

function runBootstrap() {
  log('Bağımlılık ikili dosyaları kontrol ediliyor...');
  const ffmpegOk = verifyFfmpeg();
  const ytdlpOk = verifyYtDlp();
  log(`Durum: ffmpeg=${ffmpegOk ? 'OK' : 'ATLANDI'}, yt-dlp=${ytdlpOk ? 'OK' : 'ATLANDI'}`);
  return true;
}

if (require.main === module) {
  runBootstrap();
}

module.exports = { runBootstrap, verifyFfmpeg, verifyYtDlp };
