const { spawnSync } = require('child_process');
const path = require('path');
const fs = require('fs');

/**
 * Windows yerlesik .NET Framework 4.8 C# derleyicisini (csc.exe) kullanarak
 * 60 FPS DirectX/WPF tabanli cercevesiz NeptuneSetupUI.exe ikilisini derler.
 */
function compileSetupUI() {
  const buildDir = __dirname;
  const sourceCs = path.join(buildDir, 'setup-ui', 'NeptuneSetupUI.cs');
  const targetExe = path.join(buildDir, 'NeptuneSetupUI.exe');
  const iconPath = path.join(buildDir, 'neptune-icon.ico');

  if (!fs.existsSync(sourceCs)) {
    throw new Error(`NeptuneSetupUI.cs kaynak dosyasi bulunamadi: ${sourceCs}`);
  }

  // Windows yerlesik csc.exe yollari
  const candidateCscPaths = [
    'C:\\Windows\\Microsoft.NET\\Framework64\\v4.0.30319\\csc.exe',
    'C:\\Windows\\Microsoft.NET\\Framework\\v4.0.30319\\csc.exe'
  ];

  let cscPath = candidateCscPaths.find((p) => fs.existsSync(p));
  if (!cscPath) {
    throw new Error('Windows .NET Framework 4.8 csc.exe derleyicisi bulunamadi.');
  }

  const frameworkDir = path.dirname(cscPath);
  const wpfDir = path.join(frameworkDir, 'WPF');

  const args = [
    '/target:winexe',
    '/optimize+',
    '/nologo',
    '/codepage:65001',
    `/lib:${wpfDir},${frameworkDir}`,
    '/r:PresentationCore.dll',
    '/r:PresentationFramework.dll',
    '/r:WindowsBase.dll',
    '/r:System.Xaml.dll',
    '/r:System.dll',
    '/r:System.Core.dll',
    '/r:System.Drawing.dll',
    '/r:System.Windows.Forms.dll'
  ];

  if (fs.existsSync(iconPath)) {
    args.push(`/win32icon:${iconPath}`);
  }

  args.push(`/out:${targetExe}`);
  args.push(sourceCs);

  const startTime = Date.now();
  const result = spawnSync(cscPath, args, {
    stdio: 'pipe',
    encoding: 'utf8',
    windowsHide: true
  });

  if (result.status !== 0) {
    const errorOutput = (result.stderr || '') + '\n' + (result.stdout || '');
    throw new Error(`NeptuneSetupUI.exe derleme hatasi (kod: ${result.status}):\n${errorOutput.trim()}`);
  }

  if (!fs.existsSync(targetExe)) {
    throw new Error('Derleme tamamlandi fakat NeptuneSetupUI.exe dosyasi olusmadi.');
  }

  const stats = fs.statSync(targetExe);
  const duration = Date.now() - startTime;
  console.log(`[setup-ui] NeptuneSetupUI.exe basariyla derlendi (${(stats.size / 1024).toFixed(1)} KB, ${duration} ms): ${targetExe}`);

  // Web Yukleyici (Bootstrapper) olarak masaustune ve release klasorune kopyala
  const desktopDir = path.join(process.env.USERPROFILE || 'C:\\Users\\user', 'Desktop');
  const desktopSetup = path.join(desktopDir, 'NeptuneMusicSetup.exe');
  const releaseDir = path.join(buildDir, '..', 'release');
  const releaseSetup = path.join(releaseDir, 'NeptuneMusicSetup.exe');

  try {
    fs.copyFileSync(targetExe, desktopSetup);
    console.log(`[setup-ui] Web Yükleyici masaüstüne hazırlandı: ${desktopSetup}`);
  } catch (err) {
    console.warn(`[setup-ui] Masaüstüne kopyalanamadı: ${err.message}`);
  }

  try {
    if (fs.existsSync(releaseDir)) {
      fs.copyFileSync(targetExe, releaseSetup);
      console.log(`[setup-ui] Web Yükleyici release dizinine hazırlandı: ${releaseSetup}`);
    }
  } catch {}

  return targetExe;
}

if (require.main === module) {
  try {
    compileSetupUI();
  } catch (err) {
    console.error('[setup-ui] Hata:', err.message);
    process.exit(1);
  }
}

module.exports = { compileSetupUI };
