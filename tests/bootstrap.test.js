'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const bootstrap = require('../scripts/bootstrap.js');

test('Bootstrap: doğrulama işlevleri tanımlıdır ve durum döndürür', () => {
  assert.equal(typeof bootstrap.runBootstrap, 'function');
  assert.equal(typeof bootstrap.verifyFfmpeg, 'function');
  assert.equal(typeof bootstrap.verifyYtDlp, 'function');
  assert.equal(bootstrap.runBootstrap(), true);
});