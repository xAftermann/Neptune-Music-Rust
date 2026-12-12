'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

test('Discord Watermark: Sayfanın en sağ altında saydam discord.gg/6dAdB9UCun yazısı tanımlıdır', () => {
  const htmlPath = path.join(__dirname, '../dist/renderer/index.html');
  const html = fs.readFileSync(htmlPath, 'utf8');

  // discord-watermark elementi kontrolü
  assert.ok(html.includes('id="discord-watermark"'), 'discord-watermark elementi bulunmali');
  assert.ok(html.includes('discord.gg/6dAdB9UCun'), 'discord.gg/6dAdB9UCun metni bulunmali');

  // CSS stilleri kontrolü
  const cssPath = path.join(__dirname, '../dist/renderer/assets/accessibility.css');
  const css = fs.readFileSync(cssPath, 'utf8');
  assert.ok(css.includes('.discord-watermark'), 'discord-watermark CSS stili tanimli olmali');
  assert.ok(css.includes('right: 14px') || css.includes('right:'), 'En sag altta konumlandirilmis olmali');
  assert.ok(css.includes('cursor: pointer'), 'Tiklanabilir olmali');

  // JS tiklama ve panoya kopyalama kontrolü
  const jsPath = path.join(__dirname, '../dist/renderer/assets/main-BO-Tg4de.js');
  const js = fs.readFileSync(jsPath, 'utf8');
  assert.ok(js.includes('discord-watermark'), 'discord-watermark dinleyicisi eklenmis olmali');
  assert.ok(js.includes('clipboard.writeText'), 'Panoya kopyalama API si cagrilmali');

  // features.css görünürlük kontrolü
  const featCssPath = path.join(__dirname, '../dist/renderer/assets/features.css');
  const featCss = fs.readFileSync(featCssPath, 'utf8');
  assert.ok(featCss.includes('.discord-watermark[hidden]'), 'Yalnizca gizli durumdayken display:none uygulanmali');
  assert.ok(featCss.includes('.discord-watermark {') && featCss.includes('display: block !important'), 'discord-watermark varsayilan olarak gorunur olmali');
});

test('Bağlam Menüsü (Context Menu): Kaydırma (scroll) esnasında menünün kapanması engellenmiştir', () => {
  const jsPath = path.join(__dirname, '../dist/renderer/assets/main-BO-Tg4de.js');
  const js = fs.readFileSync(jsPath, 'utf8');

  // Scroll olayında b.contains kontrolü
  assert.ok(
    js.includes('b.contains(e.target)') || js.includes('b === e.target || b.contains(e.target)'),
    'Scroll olayi context menu icinde gerceklesiyorsa menu kapanmamali'
  );

  // Playlist kutusu scroll ve wheel stopPropagation kontrolleri
  assert.ok(js.includes('container.addEventListener(`scroll`'), 'Playlist kutusunda scroll stopPropagation olmali');
  assert.ok(js.includes('container.addEventListener(`wheel`'), 'Playlist kutusunda wheel stopPropagation olmali');

  // overscroll-behavior kontrolü
  const cssPath = path.join(__dirname, '../dist/renderer/assets/accessibility.css');
  const css = fs.readFileSync(cssPath, 'utf8');
  assert.ok(css.includes('overscroll-behavior: contain'), 'context-menu overscroll-behavior contain olmali');
});

test('Şarkı Radyosu: Başındaki emoji kaldırılmış, Benzer Şarkı Önerileri yapılmış ve otomatik indirme yerine öneri listeleme getirilmiştir', () => {
  const jsPath = path.join(__dirname, '../dist/renderer/assets/main-BO-Tg4de.js');
  const js = fs.readFileSync(jsPath, 'utf8');

  // Başındaki emojinin olmaması ve ismin doğallığı
  assert.ok(js.includes('"radio.start": `Benzer Şarkı Önerileri`'), 'radio.start emojisi kaldirilmis ve dogal isim olmali');
  assert.ok(!js.includes('"radio.start": `📻'), 'radio.start basinda radyo emojisi bulunmamali');

  // Lr fonksiyonunun tum sarkilari otomatik indirmek yerine Qi() ile onermesi
  assert.ok(js.includes('Qi(t)'), 'Lr fonksiyonu t sarkilarini Qi ile ekrana onermeli');
  assert.ok(!js.includes('window.neptune.addTracksBatch(t.map'), 'Lr fonksiyonu sarkilari otomatik olarak toplu indirmemeli');

  // Menü etiketleri
  assert.ok(js.includes('Sanatçının Diğer Şarkıları'), 'Sanatcinin Diger Sarkilari etiketi bulunmali');
});
