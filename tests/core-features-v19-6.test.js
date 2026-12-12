'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

// Category 1: Audio & Transition Engine Tests
test('Kategori 1: Crossfade ve Akıllı Dengeli Karışık Çalma (Smart Balanced Shuffle)', () => {
  const { balancedShuffle } = require('../dist/renderer/assets/smart-audio-engine.js');
  assert.equal(typeof balancedShuffle, 'function', 'balancedShuffle fonksiyonu tanımlı olmalı');

  // Boş veya tekli liste kontrolü
  assert.deepEqual(balancedShuffle([], 0), []);
  assert.deepEqual(balancedShuffle([{ id: 1, artist: 'Queen' }], 0), [{ id: 1, artist: 'Queen' }]);

  // Farklı sanatçılardan oluşan karma liste (Aynı sanatçının ardışık gelmemesi)
  const tracks = [
    { id: 1, artist: 'Queen', title: 'Bohemian Rhapsody' },
    { id: 2, artist: 'Queen', title: 'Radio Ga Ga' },
    { id: 3, artist: 'ABBA', title: 'Dancing Queen' },
    { id: 4, artist: 'Queen', title: 'Somebody to Love' },
    { id: 5, artist: 'ABBA', title: 'Mamma Mia' },
    { id: 6, artist: 'Beatles', title: 'Hey Jude' },
    { id: 7, artist: 'Pink Floyd', title: 'Time' }
  ];

  const shuffled = balancedShuffle(tracks, 0);
  assert.equal(shuffled.length, tracks.length, 'Tüm şarkılar korunmalı');
  assert.equal(shuffled[0].id, 1, 'Mevcut çalan şarkı ilk sırada kalmalı');

  // Ardışık sanatçı kontrolü (Sanatçı çeşitliliği varken aynı sanatçı peş peşe gelmemeli)
  let consecutiveCount = 0;
  for (let i = 1; i < shuffled.length - 1; i++) {
    if (shuffled[i].artist.toLowerCase() === shuffled[i + 1].artist.toLowerCase()) {
      consecutiveCount++;
    }
  }
  assert.equal(consecutiveCount, 0, 'Yeterli sanatçı çeşitliliği varken aynı sanatçı art arda gelmemeli');
});

// Category 2: Lyrics Offset & .LRC Export Tests

// Category 3: Playlist M3U / M3U8 Export & Import Tests

// Category 4: Library Physical Tag Writer & Download Quality Settings
