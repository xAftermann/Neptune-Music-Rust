const test = require('node:test');
const assert = require('node:assert/strict');
const path = require('path');
const fs = require('fs');

const rootDir = path.join(__dirname, '..');
const { compileSetupUI } = require(path.join(rootDir, 'build', 'compile-setup-ui.js'));

test('SetupUI: NeptuneSetupUI.cs kaynak kodu ve derleyici betigi mevcuttur', () => {
  const csFile = path.join(rootDir, 'build', 'setup-ui', 'NeptuneSetupUI.cs');
  assert.ok(fs.existsSync(csFile), 'NeptuneSetupUI.cs C# kaynak dosyasi build/setup-ui altinda bulunmalidir');

  const content = fs.readFileSync(csFile, 'utf8');
  assert.ok(content.includes('namespace NeptuneSetup'), 'C# kodunda NeptuneSetup ad alani tanimli olmalidir');
  assert.ok(content.includes('CompositionTarget.Rendering'), '60 FPS akici animasyon dongusu tanimli olmalidir');
  assert.ok(!content.includes('MessageBox.Show'), 'Ham Win32 MessageBox cagrilari kesinlikle bulunmamalidir');
});

test('SetupUI: 4 desteklenen dilde (tr, en, hu, ru) yerellestirme metinleri eksiksizdir', () => {
  const csFile = path.join(rootDir, 'build', 'setup-ui', 'NeptuneSetupUI.cs');
  const content = fs.readFileSync(csFile, 'utf8');

  // tr, en, hu, ru kontrolleri
  assert.ok(content.includes('case "en":'), 'Ingilizce dil destegi tanimli olmalidir');
  assert.ok(content.includes('case "hu":'), 'Macarca dil destegi tanimli olmalidir');
  assert.ok(content.includes('case "ru":'), 'Rusca dil destegi tanimli olmalidir');
  assert.ok(content.includes('default: // tr'), 'Turkce varsayilan dil destegi tanimli olmalidir');

  // Turkce ozel karakterlerin eksiksiz varligi
  assert.ok(content.includes('Yasal bilgilendirme ve kullanım şartlarını okudum, kabul ediyorum.'), 'Turkce sozlesme onay metni eksiksiz olmalidir');
  assert.ok(content.includes('Kurulumdan Çıkılsın mı?'), 'Pencere ici cikis basligi Turkce olmalidir');
  assert.ok(content.includes('Kuruluma Dön'), 'Pencere ici geri donus butonu tanimli olmalidir');
  assert.ok(content.includes('Lowwynin Kalemini Kırdılar.'), 'Lowwynin Kalemini Kirdilar sozu kurulum ekraninda yer almalidir');
});

test('SetupUI: csc.exe ile 60 FPS DirectX/WPF NeptuneSetupUI.exe basariyla derlenir', () => {
  const exePath = compileSetupUI();
  assert.ok(fs.existsSync(exePath), 'Derlenen NeptuneSetupUI.exe dosyasi build dizininde olusmalidir');

  const stats = fs.statSync(exePath);
  assert.ok(stats.size > 50 * 1024, 'Derlenen dosya boyutu 50 KB ustunde olmalidir');
  assert.ok(stats.size < 600 * 1024, 'Derlenen dosya boyutu 600 KB altinda hafif olmalidir');

  // PE basligi (MZ) kontrolu
  const fd = fs.openSync(exePath, 'r');
  const buffer = Buffer.alloc(2);
  fs.readSync(fd, buffer, 0, 2, 0);
  fs.closeSync(fd);
  assert.equal(buffer.toString('ascii'), 'MZ', 'Gecerli bir Windows calistirilabilir (PE) dosyasi olmalidir');
});


test('License: build/license.txt tam Turkce karakterlerle UTF-8 formatindadir', () => {
  const licensePath = path.join(rootDir, 'build', 'license.txt');
  assert.ok(fs.existsSync(licensePath), 'build/license.txt dosyasi mevcut olmalidir');

  const content = fs.readFileSync(licensePath, 'utf8');
  assert.ok(content.includes('YASAL BİLGİLENDİRME'), 'Turkce buyuk I ve İ karakterleri korunmalidir');
  assert.ok(content.includes('bağımsız ve açık kaynaklı'), 'Turkce kucuk ı ve ğ karakterleri korunmalidir');
  assert.ok(content.includes('üçüncü taraf platformların'), 'Turkce kucuk ü ve ç karakterleri korunmalidir');
});



test('SetupUI: Web tabanli yukleyici, Cloudflare guncelleme kontrolu ve Lowwyn sozu dogrulamasi', () => {
  const csFile = path.join(rootDir, 'build', 'setup-ui', 'NeptuneSetupUI.cs');
  const csContent = fs.readFileSync(csFile, 'utf8');

  // Web Yukleyici Modu ve Bulut Guncelleme Kontrolu
  assert.ok(csContent.includes('_isWebMode'), 'Web yukleyici modu algilama degiskeni tanimli olmalidir');
  assert.ok(csContent.includes('CheckCloudflareUpdatesAsync'), 'Cloudflare R2 asenkron guncelleme kontrolu tanimli olmalidir');
  assert.ok(csContent.includes('updates/latest.json'), 'latest.json guncelleme manifest adresi dogru olmalidir');

  // Yeni Surum Modali ve Soru Sorma Altyapisi
  assert.ok(csContent.includes('BuildUpdateModalOverlay'), 'Kullaniciya yeni surum soran modal arayuzu tanimli olmalidir');
  assert.ok(csContent.includes('Yeni Sürüm Tespit Edildi'), 'Turkce yeni surum tespit basligi tanimli olmalidir');
  assert.ok(csContent.includes('Şimdi Güncelle'), 'Simdi Guncelle secenegi tanimli olmalidir');
  assert.ok(csContent.includes('Temiz Kurulum'), 'Temiz Kurulum secenegi tanimli olmalidir');

  // Lowwyn Sozu ve Hizli Indirme
  assert.ok(csContent.includes('Lowwynin Kalemini Kırdılar.'), 'Lowwyn soz alintisi eksiksiz korunmalidir');
  assert.ok(csContent.includes('StartWebDownloadAndInstall'), 'Arka planda Cloudflare R2 uzerinden indirme motoru tanimli olmalidir');
  assert.ok(csContent.includes('ParseManifestJson'), 'latest.json icerigini ayristiran ve exe adini cozen metod tanimli olmalidir');
  assert.ok(csContent.includes('_remoteExeName'), 'latest.json icinden exe dosya adini ogrenme degiskeni tanimli olmalidir');
  assert.ok(csContent.includes('BeginDownloadPayloadExe'), 'latest.json icinden cozumlenen exe adina gore indirme baslatilmalidir');
  assert.ok(csContent.includes('ExecuteSilentInstallFromWebPayload'), 'Indirme bitiminde sessiz kurulum tetikleyicisi tanimli olmalidir');
  assert.ok(csContent.includes('/S /D='), 'NSIS sessiz kurulum ve hedef dizin parametreleri dogru baglanmalidir');

  // Surec sonlandirma ve temizlik
  assert.ok(csContent.includes('NeptuneMusicPayload'), 'Gecici yukleme sureclerinin sonlandirilmasi tanimli olmalidir');
  assert.ok(csContent.includes('NeptuneMusicSetup'), 'Setup baslatici sureclerinin temizlenmesi tanimli olmalidir');
});

test('SetupUI: C diskinde NeptuneMusicInstaller onbellekleme, kaldirici (uninstaller) ve gercek surum tespiti dogrulamasi', () => {
  const csFile = path.join(rootDir, 'build', 'setup-ui', 'NeptuneSetupUI.cs');
  const csContent = fs.readFileSync(csFile, 'utf8');

  // C:\NeptuneMusicInstaller kalici onbellekleme
  assert.ok(csContent.includes('GetInstallerCacheDir'), 'Kurulum paketini saklayacak onbellek dizin cozumleyici tanimli olmalidir');
  assert.ok(csContent.includes('NeptuneMusicInstaller'), 'C diskinde NeptuneMusicInstaller klasoru tanimli olmalidir');
  assert.ok(csContent.includes('önbelleğindeki paket kullanılıyor'), 'Onceden inmis paket varsa tekrar indirmeyi engelleyen onbellek denetimi bulunmalidir');

  // Gercek surum tespiti ve Electron 44.x filtrelemesi
  assert.ok(csContent.includes('DisplayVersion'), 'Kayit defterindeki gercek DisplayVersion oncelikle okunmalidir');
  assert.ok(csContent.includes('44.'), 'Electron ic ikili surumu (44.x) filtrelenerek sahte surum gosterimi engellenmelidir');

  // Uninstaller yetenegi
  assert.ok(csContent.includes('_btnUninstall'), 'Uygulamayi Kaldir butonu tanimli olmalidir');
  assert.ok(csContent.includes('SwitchToUninstallView'), 'Kaldirma arayuzune gecis metodu tanimli olmalidir');
  assert.ok(csContent.includes('ExecuteUninstallWorkflow'), 'Sessiz kaldirma ve kisayol/kayit temizleme motoru tanimli olmalidir');

  // Karanlik tema (beyaz arayuz parcalarini yok etme)
  assert.ok(csContent.includes('ApplyModernThemeResources'), 'Modern karanlik tema kaynaklarini yukleyen metod tanimli olmalidir');
  assert.ok(csContent.includes('ModernScrollThumb'), 'Kaydirma cubugu icin ozel karanlik Thumb stili tanimli olmalidir');
  assert.ok(csContent.includes('{x:Type CheckBox}'), 'Beyaz kareleri onleyen ozel karanlik neon CheckBox stili tanimli olmalidir');
  assert.ok(csContent.includes('{x:Type Button}'), 'Beyaz Windows temasini onleyen OverridesDefaultStyle buton sablonu tanimli olmalidir');
});
