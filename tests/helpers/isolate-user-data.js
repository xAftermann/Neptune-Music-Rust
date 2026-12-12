// `node --test` her test dosyasını ayrı süreçte ve paralel çalıştırır. Electron
// dışında electron-store tüm süreçler için aynı kullanıcı klasörünü kullandığından
// bir testin yazdığı ayar başka bir testin üzerine yazabiliyordu. Bu dosya her
// sürece kendi geçici klasörünü verir ve süreç bitince temizler.
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');

const userData = fs.mkdtempSync(path.join(os.tmpdir(), 'neptune-test-userdata-'));

process.env.APPDATA = userData;
process.env.XDG_CONFIG_HOME = userData;
process.env.NEPTUNE_TEST_USER_DATA = userData;

process.once('exit', () => {
  try {
    fs.rmSync(userData, { recursive: true, force: true });
  } catch {
    // Geçici klasör silinemezse işletim sistemi sonradan temizler.
  }
});
