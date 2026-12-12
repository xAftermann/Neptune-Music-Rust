'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');

function loadSettingsModule(initialState = {}) {
  const state = { ...initialState };
  class FakeStore {
    constructor(opts = {}) {
      if (opts.defaults) {
        for (const [k, v] of Object.entries(opts.defaults)) {
          if (state[k] === undefined) state[k] = structuredClone(v);
        }
      }
    }
    get(key, fallback) {
      return state[key] !== undefined ? structuredClone(state[key]) : structuredClone(fallback);
    }
    set(key, value) {
      state[key] = structuredClone(value);
    }
  }

  const moduleObj = { exports: {} };
  vm.runInNewContext(source, {
    module: moduleObj,
    exports: moduleObj.exports,
    require(id) {
      if (id === 'crypto') return require('node:crypto');
      throw new Error(`Unexpected require: ${id}`);
    }
  });
  return { settings: moduleObj.exports, state };
}


test('Renderer: Audio FX kalıcılık, bassboost modu ve slider kontrolleri tanımlıdır', () => {
  const fxSource = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/audio-effects.js'), 'utf8');

  assert.ok(fxSource.includes('persistFxState'), 'persistFxState fonksiyonu tanimli olmali');
  assert.ok(fxSource.includes('loadSavedFxState'), 'loadSavedFxState fonksiyonu tanimli olmali');
  assert.ok(fxSource.includes('bassboost'), 'bassboost modu tanimli olmali');
  assert.ok(fxSource.includes('bassFilter'), 'bassFilter BiquadFilter tanimli olmali');
  assert.ok(fxSource.includes('fx-reverb-slider'), 'Reverb slider elementi bulunmali');
  assert.ok(fxSource.includes('fx-bass-slider'), 'Bass boost slider elementi bulunmali');
  assert.ok(fxSource.includes('fx-speed-slider'), 'Speed/Tempo slider elementi bulunmali');
});


test('Renderer: FX Özel Hız (Tempo) ince ayarları, ok butonları (stepper), animasyonlu tempo dalgası ve çift yönlü senkronizasyon tanımlıdır', () => {
  const fxSource = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/audio-effects.js'), 'utf8');
  const speedSource = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/playback-speed.js'), 'utf8');
  const cssSource = fs.readFileSync(path.join(__dirname, '../dist/renderer/assets/features.css'), 'utf8');

  // FX arayüzü ve stepper ok butonları
  assert.ok(fxSource.includes('audio-fx-speed-down'), 'Özel hız azaltma ok butonu tanımlı olmalı');
  assert.ok(fxSource.includes('audio-fx-speed-up'), 'Özel hız artırma ok butonu tanımlı olmalı');
  assert.ok(fxSource.includes('audio-fx-tempo-wave'), 'Canlı tempo görselleştirici dalgası bulunmalı');
  assert.ok(fxSource.includes('audio-fx-pill'), 'Hızlı tempo hazır butonları (pills) bulunmalı');
  assert.ok(fxSource.includes('getEffectiveRate'), 'getEffectiveRate fonksiyonu tanımlı olmalı');
  assert.ok(fxSource.includes('setSpeedRate'), 'setSpeedRate fonksiyonu tanımlı olmalı');

  // Çift yönlü senkronizasyon API'si
  assert.ok(fxSource.includes('setCustomRate'), 'window.__neptuneAudioFx.setCustomRate tanımlı olmalı');
  assert.ok(fxSource.includes('syncRate'), 'window.__neptuneAudioFx.syncRate tanımlı olmalı');
  assert.ok(speedSource.includes('setCustomRate'), 'Oynatıcı hız okları FX özel hızını güncellemeli');
  assert.ok(speedSource.includes('syncRate'), 'Oynatıcı hızı FX menüsüyle senkronize edilmeli');

  // Animasyonlu CSS stilleri
  assert.ok(cssSource.includes('fxTempoBarAnim'), 'Tempo dalgası animasyonu CSS içinde tanımlı olmalı');
  assert.ok(cssSource.includes('audio-fx-tempo-wave'), 'Tempo dalgası stili CSS içinde bulunmalı');
  assert.ok(cssSource.includes('audio-fx-step-btn'), 'Stepper ok butonu stilleri CSS içinde bulunmalı');
});

