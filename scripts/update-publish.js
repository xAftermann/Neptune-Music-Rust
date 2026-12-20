// Kurulum dosyasını imzalayıp latest.json üretir; istenirse VDS'e SSH anahtarıyla yükler.
// Kullanım: node scripts/update-publish.js <kurulum.exe> <surum> [--upload kullanici@sunucu:/var/www/updates]
// Özel anahtar depo dışında durur: %USERPROFILE%\.neptune-update\update-private.pem (NEPTUNE_UPDATE_KEY ile değişir).
'use strict';
const crypto = require('node:crypto');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');

const settings = fs.readFileSync(path.join(__dirname, '..', 'src-tauri', 'src', 'settings.rs'), 'utf8');
const host = /UPDATE_HOST: &str = "([^"]+)"/.exec(settings)?.[1];
const publicKey = /UPDATE_PUBLIC_KEY: &str = "([^"]+)"/.exec(settings)?.[1];

function fail(message) {
  console.error(`Hata: ${message}`);
  process.exit(1);
}

const args = process.argv.slice(2);
const uploadAt = args.indexOf('--upload');
const target = uploadAt >= 0 ? args.splice(uploadAt, 2)[1] : null;
const [installer, version] = args;
if (!installer || !/^\d+\.\d+\.\d+$/.test(version || '')) fail('kullanım: update-publish.js <kurulum.exe> <x.y.z> [--upload updates@89.47.113.108:/var/www/updates]');
if (!host || host.endsWith('.invalid')) fail('settings.rs içindeki UPDATE_HOST henüz gerçek VDS alan adına ayarlanmadı.');

const keyPath = process.env.NEPTUNE_UPDATE_KEY || path.join(os.homedir(), '.neptune-update', 'update-private.pem');
const privateKey = crypto.createPrivateKey(fs.readFileSync(keyPath));
const derived = crypto.createPublicKey(privateKey).export({ type: 'spki', format: 'der' }).subarray(-32).toString('base64');
if (derived !== publicKey) fail('özel anahtar, uygulamaya gömülü açık anahtarla eşleşmiyor.');

const bytes = fs.readFileSync(installer);
const sha256 = crypto.createHash('sha256').update(bytes).digest('hex');
const fileName = `NeptuneMusicR${version}.exe`;
const url = `https://${host}/${fileName}`;
const releaseDate = new Date().toISOString().slice(0, 10);
const message = `neptune-update-v1\n${version}\n${url}\n${sha256}\n${bytes.length}\n${releaseDate}`;
const signature = crypto.sign(null, Buffer.from(message), privateKey).toString('base64');
const manifest = { version, name: `Neptune Music v${version}`, releaseDate, url, sha256, size: bytes.length, notes: '', signature };

const outDir = path.join(__dirname, '..', 'dist-update');
fs.mkdirSync(outDir, { recursive: true });
fs.copyFileSync(installer, path.join(outDir, fileName));
fs.writeFileSync(path.join(outDir, 'latest.json'), JSON.stringify(manifest, null, 2));
console.log(`Hazır: ${outDir}`);
console.log(`sha256 ${sha256}  boyut ${bytes.length}`);

const sshKey = process.env.NEPTUNE_UPDATE_SSH_KEY || path.join(os.homedir(), '.ssh', 'neptuneupdates');
if (target) {
  // Önce kurulum dosyası, en son bildirim yüklenir; yarım kalan yükleme istemcilere yeni sürüm göstermez.
  for (const name of [fileName, 'latest.json']) {
    const r = spawnSync('scp', ['-i', sshKey, '-o', 'BatchMode=yes', '-o', 'IdentitiesOnly=yes', path.join(outDir, name), `${target}/${name}`], { stdio: 'inherit' });
    if (r.status !== 0) fail(`${name} yüklenemedi.`);
  }
  console.log('Yüklendi.');
}
