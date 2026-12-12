'use strict';

/**
 * Sürüm paketini üretir: Tauri NSIS kurucusu, otomatik güncelleme bildirimi ve masaüstü kopyası.
 */

const { spawnSync } = require('child_process');
const crypto = require('crypto');
const fs = require('fs');
const path = require('path');

const rootDir = path.join(__dirname, '..');
const pkg = JSON.parse(fs.readFileSync(path.join(rootDir, 'package.json'), 'utf8'));
const [major, minor] = pkg.version.split('.');
const versionTag = Number(minor) > 0 ? `R${major}.${minor}` : `R${major}`;
const releaseDir = path.join(rootDir, 'release');
const targetDir = process.env.CARGO_TARGET_DIR ? path.resolve(process.env.CARGO_TARGET_DIR) : path.join(rootDir, 'src-tauri', 'target');
const bundleDir = path.join(targetDir, 'release', 'bundle', 'nsis');
const desktopDir = path.join(process.env.USERPROFILE || '', 'Desktop');
const targetName = `NeptuneMusic${versionTag}.exe`;

console.log(`[build] Uygulama sürümü: ${versionTag} (${pkg.version})`);

const tauriCli = path.join(rootDir, 'node_modules', '@tauri-apps', 'cli', 'tauri.js');
const result = spawnSync(process.execPath, [tauriCli, 'build'], { stdio: 'inherit', cwd: rootDir });
if (result.status !== 0) {
  console.error('[build] Tauri derleme hatası.');
  process.exit(result.status || 1);
}

const produced = fs.readdirSync(bundleDir).find((name) => name.endsWith('-setup.exe') && name.includes(pkg.version));
if (!produced) {
  console.error(`[build] Kurucu bulunamadı: ${bundleDir}`);
  process.exit(1);
}

fs.mkdirSync(releaseDir, { recursive: true });
const releaseExe = path.join(releaseDir, targetName);
fs.copyFileSync(path.join(bundleDir, produced), releaseExe);

const buffer = fs.readFileSync(releaseExe);
const manifest = {
  version: pkg.version,
  name: `Neptune Music ${versionTag}`,
  fileName: targetName,
  path: targetName,
  releaseDate: new Date().toISOString().slice(0, 10),
  url: `https://pub-007342be1d9a49f2901b1ffbbb15fade.r2.dev/${targetName}`,
  sha256: crypto.createHash('sha256').update(buffer).digest('hex'),
  size: buffer.length,
  notes: `Neptune Music ${versionTag} güncellemesi.`
};
const manifestPath = path.join(releaseDir, 'latest.json');
fs.writeFileSync(manifestPath, JSON.stringify(manifest, null, 2), 'utf8');
console.log(`[build] Güncelleme bildirimi oluşturuldu: ${manifestPath}`);

for (const [source, name] of [[releaseExe, targetName], [manifestPath, 'latest.json']]) {
  try {
    fs.copyFileSync(source, path.join(desktopDir, name));
    console.log(`[build] Masaüstüne kopyalandı: ${name}`);
  } catch (err) {
    console.warn(`[build] Masaüstü kopyası atlandı (${name}): ${err.message}`);
  }
}

console.log(`[build] Kurucu: ${releaseExe} (${(buffer.length / 1024 / 1024).toFixed(1)} MB)`);
