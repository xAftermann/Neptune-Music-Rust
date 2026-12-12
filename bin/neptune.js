#!/usr/bin/env node
'use strict';

/**
 * Neptune Music CLI Giris Noktasi
 * Terminalden 'neptune' komutu verildiginde uygulamayi kaynak koddan baslatir.
 */

const path = require('path');
const startScript = path.join(__dirname, '..', 'scripts', 'start.js');

require(startScript);
