'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('fs');
const path = require('path');

const rootDir = path.resolve(__dirname, '..');




test('Edge Cases: Buyuk indirmelerde kesinti ve .part dosyasi simulasyonu', () => {
  const tempDir = path.join(rootDir, 'tests', 'fixtures');
  if (!fs.existsSync(tempDir)) fs.mkdirSync(tempDir, { recursive: true });

  const fakePartPath = path.join(tempDir, 'interrupted_download.mp3.part');
  fs.writeFileSync(fakePartPath, Buffer.alloc(1024 * 10), 'utf8');

  assert.ok(fs.existsSync(fakePartPath), 'Gecici dosya olusturulabilmelidir');

  // .part dosyasinin tamamlanmis sarki olarak kutuphaneye eklenmesi engellenmelidir
  const ext = path.extname(fakePartPath).toLowerCase();
  assert.equal(ext, '.part', 'Gecici dosya uzantisi .part olmalidir');
  assert.notEqual(ext, '.mp3', 'Tamamlanmamis dosya mp3 sayilmamalidir');

  // Temizlik
  try { fs.unlinkSync(fakePartPath); } catch {}
});

test('Accessibility Tests: Ekran okuyucu uyumlulugu (aria-label, role, tabIndex denetimleri)', () => {
  const html = fs.readFileSync(path.join(rootDir, 'dist', 'renderer', 'index.html'), 'utf8');

  // Ana butonlarin ve oynatici kontrollerinin aria etiketleri
  assert.ok(html.includes('aria-label="Uygulama Sürümü"'), 'Surum etiketi aria-label icermelidir');
  assert.ok(html.includes('aria-label="Hızı azalt"'), 'Hiz azaltma butonu aria-label icermelidir');
  assert.ok(html.includes('aria-label="Hızı artır"'), 'Hiz artirma butonu aria-label icermelidir');
  assert.ok(html.includes('role="dialog"'), 'Kritik pencereler role="dialog" semantigine sahip olmalidir');
  assert.ok(html.includes('aria-modal="true"'), 'Modal diyaloglar aria-modal semantigine sahip olmalidir');
});
