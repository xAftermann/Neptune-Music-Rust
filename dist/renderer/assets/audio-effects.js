(() => {
  'use strict';

  const audio = document.getElementById('audio-el');
  if (!audio) return;

  const MODES = [
    { id: 'normal', name: 'Normal', desc: 'Orijinal Ses Kaydı', rate: 1.0, pitch: true },
    { id: 'nightcore', name: 'Nightcore', desc: '1.25× Hızlandırılmış & Tiz Vokal', rate: 1.25, pitch: false },
    { id: 'slowed', name: 'Slowed + Reverb', desc: '0.85× Yavaşlatılmış & Derin Salon Yankısı', rate: 0.85, pitch: false },
    { id: 'bassboost', name: 'Bass Boost', desc: 'Güçlü Sub-Bas Vuruşları (+8dB)', rate: 1.0, pitch: true },
    { id: 'karaoke', name: 'Karaoke', desc: 'Merkez Vokal Kısma / Enstrümantal', rate: 1.0, pitch: true }
  ];

  // Panel metinleri. Dil değişince panel yeniden çevrilir (applyFxTexts).
  const FX_TEXTS = {
    tr: {
      handle: 'Yüksekliği ayarlamak için yukarı/aşağı sürükleyin', modesTitle: 'Özel Ses Modları',
      'mode.normal': 'Orijinal Ses Kaydı', 'mode.nightcore': '1.25× Hızlandırılmış & Tiz Vokal', 'mode.slowed': '0.85× Yavaşlatılmış & Derin Salon Yankısı',
      'mode.bassboost': 'Güçlü Sub-Bas Vuruşları (+8dB)', 'mode.karaoke': 'Merkez Vokal Kısma / Enstrümantal',
      fineTitle: 'İnce Ayarlar & Stüdyo', live: 'CANLI FX', reverb: 'Yankı (Reverb)', reverbDown: 'Yankıyı azalt', reverbUp: 'Yankıyı artır',
      bass: 'Bas Artışı (Bass)', bassDown: 'Bası azalt', bassUp: 'Bası artır', speed: 'Özel Hız (Tempo)', tempoWave: 'Canlı tempo hızı',
      speedDown: 'Hızı azalt', speedUp: 'Hızı artır', pitch: 'Perde (Pitch / Ton)', natural: 'Doğal', pitchDown: 'Perdeyi düşür', pitchUp: 'Perdeyi yükselt',
      loudness: 'Ses Dengeleme (Loudness)', on: 'AÇIK', off: 'KAPALI', loudnessDesc: 'Şarkılar arası ani ses patlamalarını kompresörle otomatik dengeler.',
      balance: 'Kanal Dengesi (L/R)', center: 'Merkez', leftVal: 'Sol %{n}', rightVal: 'Sağ %{n}', panLeft: 'Sola kaydır', panRight: 'Sağa kaydır',
      width: '3D Sahne Genişliği', widthDown: 'Genişliği azalt', widthUp: 'Genişliği artır', reset: 'FX Ayarlarını Sıfırla (Normal)',
      btnTitle: 'Ses Modu: {name} ({desc}) — Tıkla ve değiştir'
    },
    en: {
      handle: 'Drag up or down to resize', modesTitle: 'Sound Modes',
      'mode.normal': 'Original recording', 'mode.nightcore': '1.25× faster with brighter vocals', 'mode.slowed': '0.85× slower with deep hall reverb',
      'mode.bassboost': 'Strong sub-bass hits (+8dB)', 'mode.karaoke': 'Center vocal removal / Instrumental',
      fineTitle: 'Fine Tuning & Studio', live: 'LIVE FX', reverb: 'Reverb', reverbDown: 'Less reverb', reverbUp: 'More reverb',
      bass: 'Bass Boost', bassDown: 'Less bass', bassUp: 'More bass', speed: 'Custom Speed (Tempo)', tempoWave: 'Live tempo',
      speedDown: 'Slower', speedUp: 'Faster', pitch: 'Pitch', natural: 'Natural', pitchDown: 'Lower pitch', pitchUp: 'Higher pitch',
      loudness: 'Loudness Normalization', on: 'ON', off: 'OFF', loudnessDesc: 'Automatically evens out sudden volume jumps between songs with a compressor.',
      balance: 'Channel Balance (L/R)', center: 'Center', leftVal: 'Left {n}%', rightVal: 'Right {n}%', panLeft: 'Pan left', panRight: 'Pan right',
      width: '3D Stage Width', widthDown: 'Narrower', widthUp: 'Wider', reset: 'Reset FX Settings (Normal)',
      btnTitle: 'Sound mode: {name} ({desc}) — click to change'
    },
    hu: {
      handle: 'Húzd fel vagy le a magasság állításához', modesTitle: 'Hangmódok',
      'mode.normal': 'Eredeti felvétel', 'mode.nightcore': '1,25× gyorsabb, magasabb vokál', 'mode.slowed': '0,85× lassabb, mély termi zengés',
      'mode.bassboost': 'Erős mélybasszus (+8dB)', 'mode.karaoke': 'Középső vokál elnémítása / Instrumentális',
      fineTitle: 'Finomhangolás és stúdió', live: 'ÉLŐ FX', reverb: 'Zengés (Reverb)', reverbDown: 'Kevesebb zengés', reverbUp: 'Több zengés',
      bass: 'Basszuskiemelés', bassDown: 'Kevesebb basszus', bassUp: 'Több basszus', speed: 'Egyéni sebesség (tempó)', tempoWave: 'Élő tempó',
      speedDown: 'Lassabb', speedUp: 'Gyorsabb', pitch: 'Hangmagasság', natural: 'Természetes', pitchDown: 'Mélyebbre', pitchUp: 'Magasabbra',
      loudness: 'Hangerő-kiegyenlítés', on: 'BE', off: 'KI', loudnessDesc: 'Kompresszorral automatikusan kiegyenlíti a dalok közötti hirtelen hangerőugrásokat.',
      balance: 'Csatornaegyensúly (B/J)', center: 'Közép', leftVal: 'Bal {n}%', rightVal: 'Jobb {n}%', panLeft: 'Balra', panRight: 'Jobbra',
      width: '3D színpadszélesség', widthDown: 'Szűkebb', widthUp: 'Szélesebb', reset: 'FX-beállítások visszaállítása (Normál)',
      btnTitle: 'Hangmód: {name} ({desc}) — kattints a váltáshoz'
    },
    ru: {
      handle: 'Потяните вверх или вниз, чтобы изменить высоту', modesTitle: 'Звуковые режимы',
      'mode.normal': 'Оригинальная запись', 'mode.nightcore': 'Ускорение 1.25× и высокий вокал', 'mode.slowed': 'Замедление 0.85× и глубокая реверберация',
      'mode.bassboost': 'Мощный суббас (+8 дБ)', 'mode.karaoke': 'Подавление вокала по центру / Инструментал',
      fineTitle: 'Тонкая настройка и студия', live: 'LIVE FX', reverb: 'Реверберация', reverbDown: 'Меньше реверберации', reverbUp: 'Больше реверберации',
      bass: 'Усиление баса', bassDown: 'Меньше баса', bassUp: 'Больше баса', speed: 'Своя скорость (темп)', tempoWave: 'Текущий темп',
      speedDown: 'Медленнее', speedUp: 'Быстрее', pitch: 'Высота тона', natural: 'Исходная', pitchDown: 'Ниже', pitchUp: 'Выше',
      loudness: 'Выравнивание громкости', on: 'ВКЛ', off: 'ВЫКЛ', loudnessDesc: 'Компрессор автоматически сглаживает резкие скачки громкости между песнями.',
      balance: 'Баланс каналов (Л/П)', center: 'Центр', leftVal: 'Лево {n}%', rightVal: 'Право {n}%', panLeft: 'Влево', panRight: 'Вправо',
      width: 'Ширина 3D-сцены', widthDown: 'Уже', widthUp: 'Шире', reset: 'Сбросить настройки FX (Normal)',
      btnTitle: 'Звуковой режим: {name} ({desc}) — нажмите, чтобы сменить'
    }
  };
  function FX(key, vars) {
    const lang = (typeof window.__neptuneGetLang === 'function' && window.__neptuneGetLang()) || 'tr';
    let text = (FX_TEXTS[lang] || FX_TEXTS.en)[key] ?? FX_TEXTS.tr[key] ?? key;
    if (vars) for (const [k, v] of Object.entries(vars)) text = text.split('{' + k + '}').join(v);
    return text;
  }
  const modeDesc = (mode) => FX('mode.' + mode.id);
  // Türkçede yüzde işareti sayıdan önce gelir (%40), diğer dillerde sonra (40%).
  const pct = (n) => (((typeof window.__neptuneGetLang === 'function' && window.__neptuneGetLang()) || 'tr') === 'tr' ? `%${n}` : `${n}%`);
  const panText = (pan) => (pan === 0 ? FX('center') : FX(pan < 0 ? 'leftVal' : 'rightVal', { n: Math.round(Math.abs(pan) * 100) }));
  const pitchText = (st) => (st === 0 ? `0 st (${FX('natural')})` : (st > 0 ? `+${st} st` : `${st} st`));
  function applyFxTexts() {
    document.querySelectorAll('#audio-fx-menu [data-fx]').forEach((el) => { el.textContent = FX(el.getAttribute('data-fx')); });
    document.querySelectorAll('#audio-fx-menu [data-fx-title]').forEach((el) => { el.title = FX(el.getAttribute('data-fx-title')); });
    const naturalPill = document.querySelector('.audio-fx-pitch-pill[data-semitones="0"]');
    if (naturalPill) naturalPill.textContent = `0 (${FX('natural')})`;
    updateFxUi();
  }
  window.addEventListener('neptune:language-changed', () => applyFxTexts());


  let currentMode = 'normal';
  let customSettings = {
    reverb: 42,
    bassBoost: 8,
    nightcoreRate: 1.25,
    slowedRate: 0.85,
    customRate: 1.0,
    speed: 1.0,
    pitchSemitones: 0,
    loudnessNormalization: false,
    stereoPan: 0.0,
    stereoWidth: 0
  };

  let fxNodesInitialized = false;
  let fxInputNode = null;
  let fxMixBus = null;
  let preMasterNode = null;
  let fxOutputNode = null;
  let stereoPannerNode = null;
  let stereoWidenerDelay = null;
  let stereoWidenerGain = null;
  let dryGain = null;
  let bassFilter = null;
  let reverbGain = null;
  let convolver = null;
  let karaokeGain = null;
  let nightcoreFilter = null;
  let saveDebounceTimer = null;

  // Dynamics Compressor Nodes (Loudness Normalization)
  let dynamicsCompressor = null;
  let compressorMakeupGain = null;
  let compressorBypassGain = null;

  // Independent Pitch Shifter Nodes (Dual-Delay Modulation)
  let pitchDryGain = null;
  let pitchWetGain = null;
  let pitchDelay1 = null;
  let pitchDelay2 = null;
  let pitchGain1 = null;
  let pitchGain2 = null;
  let pitchModSplitter = null;
  let pitchModSource = null;
  let pitchModDirection = null; // 'up' | 'down' | null
  let pitchUpBuffer = null;
  let pitchDownBuffer = null;

  // Algorithmic impulse response for lush hall reverb
  function createImpulseResponse(ctx, duration = 2.4, decay = 2.0) {
    const rate = ctx.sampleRate;
    const length = Math.floor(rate * duration);
    const impulse = ctx.createBuffer(2, length, rate);
    const left = impulse.getChannelData(0);
    const right = impulse.getChannelData(1);

    for (let i = 0; i < length; i++) {
      const n = i / length;
      const factor = Math.exp(-n * decay * 3.2);
      const noiseL = (Math.random() * 2 - 1) * factor;
      const noiseR = (Math.random() * 2 - 1) * factor;
      left[i] = noiseL;
      right[i] = noiseR;
    }
    return impulse;
  }

  // Pre-generate Hann-windowed dual-delay modulation buffers
  function createPitchModulationBuffers(ctx) {
    const rate = ctx.sampleRate;
    const Tw = 0.050; // 50ms time window
    const N = rate; // 1.0s buffer length for 1 Hz base playback rate

    const upBuf = ctx.createBuffer(4, N, rate);
    const upD1 = upBuf.getChannelData(0);
    const upG1 = upBuf.getChannelData(1);
    const upD2 = upBuf.getChannelData(2);
    const upG2 = upBuf.getChannelData(3);

    for (let i = 0; i < N; i++) {
      const t = i / N;
      // Phase 1: ramp decreases from Tw to 0 (pitch up)
      upD1[i] = (1 - t) * Tw;
      upG1[i] = 0.5 * (1 - Math.cos(2 * Math.PI * t));

      // Phase 2: shifted by 0.5 cycle
      const t2 = (t + 0.5) % 1.0;
      upD2[i] = (1 - t2) * Tw;
      upG2[i] = 0.5 * (1 - Math.cos(2 * Math.PI * t2));
    }

    const downBuf = ctx.createBuffer(4, N, rate);
    const downD1 = downBuf.getChannelData(0);
    const downG1 = downBuf.getChannelData(1);
    const downD2 = downBuf.getChannelData(2);
    const downG2 = downBuf.getChannelData(3);

    for (let i = 0; i < N; i++) {
      const t = i / N;
      // Phase 1: ramp increases from 0 to Tw (pitch down)
      downD1[i] = t * Tw;
      downG1[i] = 0.5 * (1 - Math.cos(2 * Math.PI * t));

      // Phase 2: shifted by 0.5 cycle
      const t2 = (t + 0.5) % 1.0;
      downD2[i] = t2 * Tw;
      downG2[i] = 0.5 * (1 - Math.cos(2 * Math.PI * t2));
    }

    return { upBuf, downBuf };
  }

  function initAudioNodes() {
    if (fxNodesInitialized) return true;
    const ctx = window.__neptuneAudioCtx;
    const nodes = window.__neptuneAudioNodes;
    if (!ctx || !nodes || !nodes.gainNode) return false;

    try {
      fxInputNode = ctx.createGain();
      fxMixBus = ctx.createGain();
      preMasterNode = ctx.createGain();
      fxOutputNode = ctx.createGain();

      // Sınırlayıcılı ortak çıkış (output-limiter.js); yoksa doğrudan ses kartı.
      const out = window.__neptuneAudioOut || ctx.destination;

      try {
        nodes.gainNode.disconnect(out);
      } catch (e) {
        // In case not directly connected
      }
      nodes.gainNode.connect(fxInputNode);
      fxOutputNode.connect(out);

      // --- Dry Path with Bass Boost ---
      bassFilter = ctx.createBiquadFilter();
      bassFilter.type = 'lowshelf';
      bassFilter.frequency.value = 120;
      bassFilter.gain.value = 0.0;

      dryGain = ctx.createGain();
      dryGain.gain.value = 1.0;

      fxInputNode.connect(bassFilter);
      bassFilter.connect(dryGain);
      dryGain.connect(fxMixBus);

      // --- Nightcore EQ Sparkle ---
      nightcoreFilter = ctx.createBiquadFilter();
      nightcoreFilter.type = 'highshelf';
      nightcoreFilter.frequency.value = 6500;
      nightcoreFilter.gain.value = 0.0;
      fxInputNode.connect(nightcoreFilter);
      nightcoreFilter.connect(fxMixBus);

      // --- Slowed Reverb Path ---
      convolver = ctx.createConvolver();
      convolver.buffer = createImpulseResponse(ctx, 2.5, 2.2);

      const reverbLowpass = ctx.createBiquadFilter();
      reverbLowpass.type = 'lowpass';
      reverbLowpass.frequency.value = 3600;

      reverbGain = ctx.createGain();
      reverbGain.gain.value = 0.0;

      fxInputNode.connect(reverbLowpass);
      reverbLowpass.connect(convolver);
      convolver.connect(reverbGain);
      reverbGain.connect(fxMixBus);

      // --- Karaoke Mid-Side Vocal Cut Path ---
      const splitter = ctx.createChannelSplitter(2);
      const merger = ctx.createChannelMerger(2);
      karaokeGain = ctx.createGain();
      karaokeGain.gain.value = 0.0;

      // Bass preservation (<250Hz, mono)
      const bassLowpassL = ctx.createBiquadFilter();
      bassLowpassL.type = 'lowpass';
      bassLowpassL.frequency.value = 250;

      const bassLowpassR = ctx.createBiquadFilter();
      bassLowpassR.type = 'lowpass';
      bassLowpassR.frequency.value = 250;

      // Highs preservation (>4500Hz)
      const highsHighpassL = ctx.createBiquadFilter();
      highsHighpassL.type = 'highpass';
      highsHighpassL.frequency.value = 4500;

      const highsHighpassR = ctx.createBiquadFilter();
      highsHighpassR.type = 'highpass';
      highsHighpassR.frequency.value = 4500;

      // Mid vocal band (250Hz - 4500Hz)
      const midBandL = ctx.createBiquadFilter();
      midBandL.type = 'bandpass';
      midBandL.frequency.value = 1400;
      midBandL.Q.value = 0.7;

      const midBandR = ctx.createBiquadFilter();
      midBandR.type = 'bandpass';
      midBandR.frequency.value = 1400;
      midBandR.Q.value = 0.7;

      // Invert mid band phase
      const invertL = ctx.createGain();
      invertL.gain.value = -0.92;
      const invertR = ctx.createGain();
      invertR.gain.value = -0.92;

      // Cross subtraction for center vocal elimination
      const subL = ctx.createGain();
      const subR = ctx.createGain();

      fxInputNode.connect(splitter);

      splitter.connect(bassLowpassL, 0);
      splitter.connect(bassLowpassR, 1);
      splitter.connect(highsHighpassL, 0);
      splitter.connect(highsHighpassR, 1);
      splitter.connect(midBandL, 0);
      splitter.connect(midBandR, 1);

      midBandL.connect(subL);
      midBandR.connect(invertR);
      invertR.connect(subL);

      midBandR.connect(subR);
      midBandL.connect(invertL);
      invertL.connect(subR);

      bassLowpassL.connect(merger, 0, 0);
      highsHighpassL.connect(merger, 0, 0);
      subL.connect(merger, 0, 0);

      bassLowpassR.connect(merger, 0, 1);
      highsHighpassR.connect(merger, 0, 1);
      subR.connect(merger, 0, 1);

      merger.connect(karaokeGain);
      karaokeGain.connect(fxMixBus);

      // --- Independent Pitch Shifter (Dual-Delay Modulation) ---
      const { upBuf, downBuf } = createPitchModulationBuffers(ctx);
      pitchUpBuffer = upBuf;
      pitchDownBuffer = downBuf;

      pitchDryGain = ctx.createGain();
      pitchDryGain.gain.value = 1.0;

      pitchWetGain = ctx.createGain();
      pitchWetGain.gain.value = 0.0;

      pitchDelay1 = ctx.createDelay(0.1);
      pitchDelay2 = ctx.createDelay(0.1);
      pitchDelay1.delayTime.value = 0;
      pitchDelay2.delayTime.value = 0;

      pitchGain1 = ctx.createGain();
      pitchGain2 = ctx.createGain();
      pitchGain1.gain.value = 0;
      pitchGain2.gain.value = 0;

      // Dry path connects to preMaster
      fxMixBus.connect(pitchDryGain);
      pitchDryGain.connect(preMasterNode);

      // Wet modulated delay path
      fxMixBus.connect(pitchDelay1);
      fxMixBus.connect(pitchDelay2);
      pitchDelay1.connect(pitchGain1);
      pitchDelay2.connect(pitchGain2);
      pitchGain1.connect(pitchWetGain);
      pitchGain2.connect(pitchWetGain);
      pitchWetGain.connect(preMasterNode);

      // 4-channel splitter for delayTime and gain AudioParams
      pitchModSplitter = ctx.createChannelSplitter(4);
      pitchModSplitter.connect(pitchDelay1.delayTime, 0);
      pitchModSplitter.connect(pitchGain1.gain, 1);
      pitchModSplitter.connect(pitchDelay2.delayTime, 2);
      pitchModSplitter.connect(pitchGain2.gain, 3);

      // --- Dynamics Compressor (Real-Time Loudness Normalization) ---
      dynamicsCompressor = ctx.createDynamicsCompressor();
      dynamicsCompressor.threshold.setValueAtTime(-24, ctx.currentTime);
      dynamicsCompressor.knee.setValueAtTime(12, ctx.currentTime);
      dynamicsCompressor.ratio.setValueAtTime(4.0, ctx.currentTime);
      dynamicsCompressor.attack.setValueAtTime(0.005, ctx.currentTime);
      dynamicsCompressor.release.setValueAtTime(0.25, ctx.currentTime);

      compressorMakeupGain = ctx.createGain();
      compressorMakeupGain.gain.value = customSettings.loudnessNormalization ? 1.35 : 0.0;

      compressorBypassGain = ctx.createGain();
      compressorBypassGain.gain.value = customSettings.loudnessNormalization ? 0.0 : 1.0;

      preMasterNode.connect(dynamicsCompressor);
      dynamicsCompressor.connect(compressorMakeupGain);
      compressorMakeupGain.connect(fxOutputNode);

      preMasterNode.connect(compressorBypassGain);
      compressorBypassGain.connect(fxOutputNode);

      // Stereo Panner & 3D Spatial Widener
      if (typeof ctx.createStereoPanner === 'function') {
        stereoPannerNode = ctx.createStereoPanner();
        stereoPannerNode.pan.value = Number(customSettings.stereoPan) || 0;
      }

      stereoWidenerDelay = ctx.createDelay(0.05);
      stereoWidenerDelay.delayTime.value = 0.018;
      stereoWidenerGain = ctx.createGain();
      stereoWidenerGain.gain.value = Math.max(0, Math.min(1, (Number(customSettings.stereoWidth) || 0) / 100)) * 0.45;

      try { fxOutputNode.disconnect(); } catch {}

      if (stereoPannerNode) {
        fxOutputNode.connect(stereoPannerNode);
        stereoPannerNode.connect(out);
      } else {
        fxOutputNode.connect(out);
      }

      fxOutputNode.connect(stereoWidenerDelay);
      stereoWidenerDelay.connect(stereoWidenerGain);
      stereoWidenerGain.connect(out);

      if (nodes) {
        nodes.preMasterNode = preMasterNode;
        nodes.preMaster = preMasterNode;
        nodes.fxMixBus = fxMixBus;
      }

      fxNodesInitialized = true;
      applyActiveGains();
      return true;
    } catch (e) {
      console.warn('[AudioFX] Web Audio dugumleri baslatilamadi:', e);
      return false;
    }
  }

  function applyActivePitchShifter() {
    if (!fxNodesInitialized) return;
    const ctx = window.__neptuneAudioCtx;
    if (!ctx) return;
    const t = ctx.currentTime;
    const semitones = Number(customSettings.pitchSemitones) || 0;

    if (semitones === 0) {
      pitchDryGain.gain.setTargetAtTime(1.0, t, 0.04);
      pitchWetGain.gain.setTargetAtTime(0.0, t, 0.04);
      if (pitchModSource) {
        try {
          pitchModSource.stop();
          pitchModSource.disconnect();
        } catch (e) {}
        pitchModSource = null;
        pitchModDirection = null;
      }
      return;
    }

    const pitchRatio = Math.pow(2, semitones / 12);
    const Tw = 0.050;
    const slope = 1 - pitchRatio;
    const modFreq = Math.max(0.1, Math.abs(slope) / Tw);
    const targetDirection = semitones > 0 ? 'up' : 'down';

    // Crossfade wet/dry
    pitchDryGain.gain.setTargetAtTime(0.0, t, 0.04);
    pitchWetGain.gain.setTargetAtTime(1.0, t, 0.04);

    if (pitchModSource && pitchModDirection === targetDirection) {
      pitchModSource.playbackRate.setTargetAtTime(modFreq, t, 0.03);
    } else {
      if (pitchModSource) {
        try {
          pitchModSource.stop();
          pitchModSource.disconnect();
        } catch (e) {}
        pitchModSource = null;
      }

      const targetBuffer = targetDirection === 'up' ? pitchUpBuffer : pitchDownBuffer;
      if (!targetBuffer) return;

      pitchModSource = ctx.createBufferSource();
      pitchModSource.buffer = targetBuffer;
      pitchModSource.loop = true;
      pitchModSource.playbackRate.value = modFreq;
      pitchModSource.connect(pitchModSplitter);
      pitchModSource.start(0);
      pitchModDirection = targetDirection;
    }
  }

  function applyActiveGains() {
    if (!fxNodesInitialized) return;
    const ctx = window.__neptuneAudioCtx;
    if (!ctx) return;
    const t = ctx.currentTime;

    const calcReverbGain = Math.max(0, Math.min(1, (customSettings.reverb / 100) * 0.75));
    const calcBassGain = Math.max(0, Math.min(15, Number(customSettings.bassBoost) || 8));

    if (currentMode === 'normal') {
      dryGain.gain.setTargetAtTime(1.0, t, 0.05);
      bassFilter.gain.setTargetAtTime(0.0, t, 0.05);
      nightcoreFilter.gain.setTargetAtTime(0.0, t, 0.05);
      reverbGain.gain.setTargetAtTime(0.0, t, 0.05);
      karaokeGain.gain.setTargetAtTime(0.0, t, 0.05);
    } else if (currentMode === 'nightcore') {
      dryGain.gain.setTargetAtTime(0.7, t, 0.05);
      bassFilter.gain.setTargetAtTime(0.0, t, 0.05);
      nightcoreFilter.gain.setTargetAtTime(3.5, t, 0.05);
      reverbGain.gain.setTargetAtTime(0.0, t, 0.05);
      karaokeGain.gain.setTargetAtTime(0.0, t, 0.05);
    } else if (currentMode === 'slowed') {
      dryGain.gain.setTargetAtTime(0.78, t, 0.05);
      bassFilter.gain.setTargetAtTime(0.0, t, 0.05);
      nightcoreFilter.gain.setTargetAtTime(-1.5, t, 0.05);
      reverbGain.gain.setTargetAtTime(calcReverbGain, t, 0.05);
      karaokeGain.gain.setTargetAtTime(0.0, t, 0.05);
    } else if (currentMode === 'bassboost') {
      dryGain.gain.setTargetAtTime(1.0, t, 0.05);
      bassFilter.gain.setTargetAtTime(calcBassGain, t, 0.05);
      nightcoreFilter.gain.setTargetAtTime(0.0, t, 0.05);
      reverbGain.gain.setTargetAtTime(0.0, t, 0.05);
      karaokeGain.gain.setTargetAtTime(0.0, t, 0.05);
    } else if (currentMode === 'karaoke') {
      dryGain.gain.setTargetAtTime(0.0, t, 0.05);
      bassFilter.gain.setTargetAtTime(0.0, t, 0.05);
      nightcoreFilter.gain.setTargetAtTime(0.0, t, 0.05);
      reverbGain.gain.setTargetAtTime(0.0, t, 0.05);
      karaokeGain.gain.setTargetAtTime(1.15, t, 0.05);
    }

    // Loudness Normalization active vs bypass crossfade
    if (compressorBypassGain && compressorMakeupGain) {
      if (customSettings.loudnessNormalization) {
        compressorBypassGain.gain.setTargetAtTime(0.0, t, 0.05);
        compressorMakeupGain.gain.setTargetAtTime(1.35, t, 0.05);
      } else {
        compressorBypassGain.gain.setTargetAtTime(1.0, t, 0.05);
        compressorMakeupGain.gain.setTargetAtTime(0.0, t, 0.05);
      }
    }

    // Independent Pitch Shifter
    applyActivePitchShifter();

    // Stereo Panner & 3D Spatial Widener
    if (stereoPannerNode) {
      stereoPannerNode.pan.setTargetAtTime(Math.max(-1, Math.min(1, Number(customSettings.stereoPan) || 0)), t, 0.05);
    }
    if (stereoWidenerGain) {
      const calcWidth = Math.max(0, Math.min(1, (Number(customSettings.stereoWidth) || 0) / 100)) * 0.45;
      stereoWidenerGain.gain.setTargetAtTime(calcWidth, t, 0.05);
    }
  }

  function persistFxState() {
    if (saveDebounceTimer) clearTimeout(saveDebounceTimer);
    saveDebounceTimer = setTimeout(() => {
      saveDebounceTimer = null;
      try {
        localStorage.setItem('neptune_audio_fx_mode', currentMode);
        localStorage.setItem('neptune_audio_fx_custom', JSON.stringify(customSettings));
        if (customSettings.loudnessNormalization !== undefined) {
          localStorage.setItem('neptune_loudness_normalization', String(customSettings.loudnessNormalization));
        }
        if (window.neptune?.setSettings) {
          window.neptune.setSettings({
            audioFxMode: currentMode,
            audioFxCustom: { ...customSettings },
            loudnessNormalization: Boolean(customSettings.loudnessNormalization)
          });
        }
      } catch (e) {
        console.warn('[AudioFX] Ayarlar kaydedilemedi:', e);
      }
    }, 250);
  }

  function getEffectiveRate() {
    if (currentMode === 'nightcore') return Number(customSettings.nightcoreRate) || 1.25;
    if (currentMode === 'slowed') return Number(customSettings.slowedRate) || 0.85;
    if (currentMode === 'normal') return Number(customSettings.customRate) || 1.0;
    if (customSettings.customRate && Number(customSettings.customRate) > 0) return Number(customSettings.customRate);
    if (customSettings.speed && Number(customSettings.speed) > 0) return Number(customSettings.speed);
    if (audio && typeof audio.playbackRate === 'number' && audio.playbackRate > 0) return audio.playbackRate;
    return 1.0;
  }

  function setSpeedRate(newRate, { syncPlayer = true } = {}) {
    const normalized = Math.max(0.5, Math.min(2.0, Math.round(Number(newRate) * 20) / 20));
    if (currentMode === 'nightcore') {
      customSettings.nightcoreRate = normalized;
    } else if (currentMode === 'slowed') {
      customSettings.slowedRate = normalized;
    }
    customSettings.customRate = normalized;
    customSettings.speed = normalized;

    if (syncPlayer && window.__neptuneApplyPlaybackRate) {
      window.__neptuneApplyPlaybackRate(normalized, { notify: true, isManual: true, fromFx: true });
    } else {
      const mode = MODES.find((m) => m.id === currentMode) || MODES[0];
      audio.preservesPitch = mode.pitch;
      audio.webkitPreservesPitch = mode.pitch;
      audio.playbackRate = normalized;
      audio.defaultPlaybackRate = normalized;
    }

    updateFxUi();
    persistFxState();
  }

  function setPitchSemitones(semitones) {
    const clamped = Math.max(-12, Math.min(12, Math.round(Number(semitones) || 0)));
    customSettings.pitchSemitones = clamped;
    if (!fxNodesInitialized) initAudioNodes();
    applyActivePitchShifter();
    updateFxUi();
    persistFxState();
  }

  function setLoudnessNormalization(enabled) {
    customSettings.loudnessNormalization = Boolean(enabled);
    if (!fxNodesInitialized) initAudioNodes();
    applyActiveGains();
    updateFxUi();
    persistFxState();
  }

  function setStereoPan(pan) {
    const clamped = Math.max(-1.0, Math.min(1.0, Math.round(Number(pan) * 100) / 100));
    customSettings.stereoPan = clamped;
    if (!fxNodesInitialized) initAudioNodes();
    applyActiveGains();
    updateFxUi();
    persistFxState();
  }

  function setStereoWidth(width) {
    const clamped = Math.max(0, Math.min(100, Math.round(Number(width) || 0)));
    customSettings.stereoWidth = clamped;
    if (!fxNodesInitialized) initAudioNodes();
    applyActiveGains();
    updateFxUi();
    persistFxState();
  }

  function applyFxMode(modeId, { skipSave = false } = {}) {
    currentMode = modeId;
    const mode = MODES.find((m) => m.id === modeId) || MODES[0];
    initAudioNodes();
    applyActiveGains();

    let targetRate = 1.0;
    if (modeId === 'nightcore') {
      targetRate = Number(customSettings.nightcoreRate) || 1.25;
      customSettings.customRate = targetRate;
      customSettings.speed = targetRate;
    } else if (modeId === 'slowed') {
      targetRate = Number(customSettings.slowedRate) || 0.85;
      customSettings.customRate = targetRate;
      customSettings.speed = targetRate;
    } else if (modeId === 'normal') {
      targetRate = 1.0;
      customSettings.customRate = 1.0;
      customSettings.speed = 1.0;
    } else if (mode.rate === 1.0) {
      targetRate = 1.0;
      customSettings.customRate = 1.0;
      customSettings.speed = 1.0;
    } else if (customSettings.customRate && Number(customSettings.customRate) > 0) {
      targetRate = Number(customSettings.customRate);
    } else {
      targetRate = mode.rate || 1.0;
    }

    if (window.__neptuneApplyPlaybackRate) {
      window.__neptuneApplyPlaybackRate(targetRate, { notify: true, isManual: true, fromFx: true, persist: (modeId === 'normal') });
    } else {
      audio.preservesPitch = mode.pitch;
      audio.webkitPreservesPitch = mode.pitch;
      audio.playbackRate = targetRate;
      audio.defaultPlaybackRate = targetRate;
    }

    updateFxUi();
    if (!skipSave) {
      persistFxState();
    }
  }

  function updateFxUi() {
    const btn = document.getElementById('audio-fx-btn');
    if (btn) {
      const mode = MODES.find((m) => m.id === currentMode) || MODES[0];
      btn.textContent = `FX: ${mode.name}`;
      btn.classList.toggle('active', currentMode !== 'normal');
      btn.title = FX('btnTitle', { name: mode.name, desc: modeDesc(mode) });
    }

    const menuItems = document.querySelectorAll('.audio-fx-item');
    menuItems.forEach((item) => {
      const id = item.getAttribute('data-mode');
      item.classList.toggle('active', id === currentMode);
    });

    const reverbValEl = document.getElementById('audio-fx-reverb-val');
    const bassValEl = document.getElementById('audio-fx-bass-val');
    const speedValEl = document.getElementById('audio-fx-speed-val');
    const reverbSlider = document.getElementById('audio-fx-reverb-slider');
    const bassSlider = document.getElementById('audio-fx-bass-slider');
    const speedSlider = document.getElementById('audio-fx-speed-slider');

    if (reverbValEl && reverbSlider) {
      reverbValEl.textContent = pct(customSettings.reverb);
      reverbSlider.value = String(customSettings.reverb);
    }
    if (bassValEl && bassSlider) {
      bassValEl.textContent = `+${customSettings.bassBoost}dB`;
      bassSlider.value = String(customSettings.bassBoost);
    }
    if (speedValEl && speedSlider) {
      const currentRate = getEffectiveRate();
      speedValEl.textContent = `${Number(currentRate).toFixed(2)}×`;
      speedSlider.value = String(currentRate);

      // Trigger pop animation on value badge
      speedValEl.classList.remove('audio-fx-val-pulse');
      void speedValEl.offsetWidth;
      speedValEl.classList.add('audio-fx-val-pulse');

      // Update animated tempo wave bounce speed
      const wave = document.getElementById('audio-fx-tempo-wave');
      if (wave) {
        const dur = Math.max(0.18, 0.85 / currentRate).toFixed(2);
        wave.querySelectorAll('.tempo-bar').forEach((bar) => {
          bar.style.animationDuration = `${dur}s`;
        });
      }

      // Update preset pills active highlight
      const pills = document.querySelectorAll('.audio-fx-pill');
      pills.forEach((pill) => {
        const r = Number(pill.getAttribute('data-rate'));
        pill.classList.toggle('active', Math.abs(r - currentRate) < 0.03);
      });
    }

    // Update Pitch UI
    const pitchValEl = document.getElementById('audio-fx-pitch-val');
    const pitchSlider = document.getElementById('audio-fx-pitch-slider');
    if (pitchValEl && pitchSlider) {
      const st = Number(customSettings.pitchSemitones) || 0;
      pitchValEl.textContent = pitchText(st);
      pitchSlider.value = String(st);

      pitchValEl.classList.remove('audio-fx-val-pulse');
      void pitchValEl.offsetWidth;
      pitchValEl.classList.add('audio-fx-val-pulse');

      const pitchPills = document.querySelectorAll('.audio-fx-pitch-pill');
      pitchPills.forEach((pill) => {
        const val = Number(pill.getAttribute('data-semitones'));
        pill.classList.toggle('active', val === st);
      });
    }

    // Update Loudness Toggle in Audio FX Menu and Settings Panel
    const isNorm = Boolean(customSettings.loudnessNormalization);
    const loudnessBtn = document.getElementById('audio-fx-loudness-toggle-btn');
    if (loudnessBtn) {
      loudnessBtn.textContent = isNorm ? FX('on') : FX('off');
      loudnessBtn.classList.toggle('active', isNorm);
    }
    const settingsToggle = document.getElementById('loudness-normalization-toggle');
    if (settingsToggle) {
      settingsToggle.checked = isNorm;
    }

    // Update Stereo Pan and Width UI
    const panValEl = document.getElementById('audio-fx-pan-val');
    const panSlider = document.getElementById('audio-fx-pan-slider');
    if (panValEl && panSlider) {
      const pan = Number(customSettings.stereoPan) || 0;
      panValEl.textContent = panText(pan);
      panSlider.value = String(pan);
    }

    const widthValEl = document.getElementById('audio-fx-width-val');
    const widthSlider = document.getElementById('audio-fx-width-slider');
    if (widthValEl && widthSlider) {
      const width = Number(customSettings.stereoWidth) || 0;
      widthValEl.textContent = pct(width);
      widthSlider.value = String(width);
    }
  }

  function setupUi() {
    const mode8dBtn = document.getElementById('mode-8d-btn');
    if (!mode8dBtn) return;
    if (document.getElementById('audio-fx-btn')) return;

    const fxBtn = document.createElement('button');
    fxBtn.id = 'audio-fx-btn';
    fxBtn.className = 'toggle-btn audio-fx-btn';
    fxBtn.title = FX('btnTitle', { name: (MODES.find((m) => m.id === currentMode) || MODES[0]).name, desc: modeDesc(MODES.find((m) => m.id === currentMode) || MODES[0]) });
    const initialModeObj = MODES.find((m) => m.id === currentMode) || MODES[0];
    fxBtn.textContent = `FX: ${initialModeObj.name}`;
    if (currentMode !== 'normal') fxBtn.classList.add('active');

    mode8dBtn.parentNode.insertBefore(fxBtn, mode8dBtn.nextSibling);

    const MODE_ICONS = {
      normal: `<svg class="audio-fx-mode-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M2 12c2.5-6.5 5-6.5 7.5 0s5 6.5 7.5 0 3.5-3 5-3"/><circle cx="12" cy="12" r="1.5"/></svg>`,
      nightcore: `<svg class="audio-fx-mode-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M13 2L3 14h8l-2 8 12-13h-8l2-7z"/></svg>`,
      slowed: `<svg class="audio-fx-mode-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9.5"/><circle cx="12" cy="12" r="3.2"/><path d="M12 2.5a9.5 9.5 0 0 1 5.5 2"/><path d="M6.5 17.5a9.5 9.5 0 0 1-2-5.5"/></svg>`,
      bassboost: `<svg class="audio-fx-mode-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="9"/><circle cx="12" cy="12" r="5"/><circle cx="12" cy="12" r="2"/><path d="M4.5 4.5l2.5 2.5M19.5 4.5l-2.5 2.5M4.5 19.5l2.5-2.5M19.5 19.5l-2.5-2.5"/></svg>`,
      karaoke: `<svg class="audio-fx-mode-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="2" width="6" height="11" rx="3"/><path d="M5 10a7 7 0 0 0 14 0M12 17v4M8 21h8"/></svg>`
    };

    const menu = document.createElement('div');
    menu.id = 'audio-fx-menu';
    menu.className = 'audio-fx-menu';
    menu.hidden = true;
    menu.innerHTML = `
      <div class="audio-fx-resize-handle" id="audio-fx-resize-handle" data-fx-title="handle" title="${FX('handle')}">
        <span class="audio-fx-resize-bar"></span>
      </div>
      <div class="audio-fx-scroll-body" id="audio-fx-scroll-body">
        <div class="audio-fx-menu-title">
          <svg class="audio-fx-icon" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><line x1="4" y1="21" x2="4" y2="14"/><line x1="4" y1="10" x2="4" y2="3"/><line x1="12" y1="21" x2="12" y2="12"/><line x1="12" y1="8" x2="12" y2="3"/><line x1="20" y1="21" x2="20" y2="16"/><line x1="20" y1="12" x2="20" y2="3"/><circle cx="4" cy="12" r="2"/><circle cx="12" cy="10" r="2"/><circle cx="20" cy="14" r="2"/></svg>
          <span data-fx="modesTitle">${FX('modesTitle')}</span>
        </div>
        ${MODES.map((m) => `
          <button class="audio-fx-item${m.id === currentMode ? ' active' : ''}" data-mode="${m.id}">
            <div class="audio-fx-item-header">
              ${MODE_ICONS[m.id] || ''}
              <div class="audio-fx-item-label">${m.name}</div>
            </div>
            <div class="audio-fx-item-desc" data-fx="mode.${m.id}">${modeDesc(m)}</div>
          </button>
        `).join('')}

        <div class="audio-fx-sliders-wrap">
          <div class="audio-fx-fine-title-row">
            <div class="audio-fx-menu-title" style="padding:0;" data-fx="fineTitle">${FX('fineTitle')}</div>
            <span class="audio-fx-live-badge" data-fx="live">${FX('live')}</span>
          </div>
          
          <div class="audio-fx-slider-row">
            <div class="audio-fx-slider-header">
              <span class="audio-fx-slider-label">
                <svg class="audio-fx-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 15v-6l4-2 4 4 4-5 6 3v6"/><path d="M3 19h18M7 19v-2M11 19v-2M15 19v-2M19 19v-2"/></svg>
                <span data-fx="reverb">${FX('reverb')}</span>
              </span>
              <span id="audio-fx-reverb-val" class="audio-fx-slider-val">${pct(customSettings.reverb)}</span>
            </div>
            <div class="audio-fx-stepper-wrap">
              <button type="button" class="audio-fx-step-btn" id="audio-fx-reverb-down" data-fx-title="reverbDown" title="${FX('reverbDown')}">‹</button>
              <div class="audio-fx-slider-container">
                <input type="range" id="audio-fx-reverb-slider" class="audio-fx-slider" min="0" max="100" step="5" value="${customSettings.reverb}" />
              </div>
              <button type="button" class="audio-fx-step-btn" id="audio-fx-reverb-up" data-fx-title="reverbUp" title="${FX('reverbUp')}">›</button>
            </div>
          </div>

          <div class="audio-fx-slider-row">
            <div class="audio-fx-slider-header">
              <span class="audio-fx-slider-label">
                <svg class="audio-fx-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><ellipse cx="12" cy="12" rx="9" ry="8.5"/><path d="M6 12c1.5-3 3-3 4.5 0s3 3 4.5 0 2-2 3-2"/><line x1="12" y1="3.5" x2="12" y2="6.5"/><line x1="12" y1="17.5" x2="12" y2="20.5"/></svg>
                <span data-fx="bass">${FX('bass')}</span>
              </span>
              <span id="audio-fx-bass-val" class="audio-fx-slider-val">+${customSettings.bassBoost}dB</span>
            </div>
            <div class="audio-fx-stepper-wrap">
              <button type="button" class="audio-fx-step-btn" id="audio-fx-bass-down" data-fx-title="bassDown" title="${FX('bassDown')}">‹</button>
              <div class="audio-fx-slider-container">
                <input type="range" id="audio-fx-bass-slider" class="audio-fx-slider" min="0" max="15" step="1" value="${customSettings.bassBoost}" />
              </div>
              <button type="button" class="audio-fx-step-btn" id="audio-fx-bass-up" data-fx-title="bassUp" title="${FX('bassUp')}">›</button>
            </div>
          </div>

          <div class="audio-fx-slider-row audio-fx-tempo-card">
            <div class="audio-fx-slider-header">
              <span class="audio-fx-slider-label">
                <svg class="audio-fx-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M7 22l4-18h2l4 18H7z"/><line x1="12" y1="13" x2="18.5" y2="6.5"/><circle cx="17.5" cy="7.5" r="1.5"/><line x1="8.5" y1="16" x2="15.5" y2="16"/></svg>
                <span data-fx="speed">${FX('speed')}</span>
              </span>
              <span id="audio-fx-speed-val" class="audio-fx-slider-val audio-fx-val-pulse">1.00×</span>
            </div>

            <div class="audio-fx-tempo-wave" id="audio-fx-tempo-wave" data-fx-title="tempoWave" title="${FX('tempoWave')}">
              <span class="tempo-bar bar-1"></span>
              <span class="tempo-bar bar-2"></span>
              <span class="tempo-bar bar-3"></span>
              <span class="tempo-bar bar-4"></span>
              <span class="tempo-bar bar-5"></span>
              <span class="tempo-bar bar-6"></span>
              <span class="tempo-bar bar-7"></span>
            </div>

            <div class="audio-fx-stepper-wrap">
              <button type="button" class="audio-fx-step-btn" id="audio-fx-speed-down" data-fx-title="speedDown" title="${FX('speedDown')}">‹</button>
              <div class="audio-fx-slider-container">
                <input type="range" id="audio-fx-speed-slider" class="audio-fx-slider" min="0.5" max="2.0" step="0.05" value="1.0" />
              </div>
              <button type="button" class="audio-fx-step-btn" id="audio-fx-speed-up" data-fx-title="speedUp" title="${FX('speedUp')}">›</button>
            </div>

            <div class="audio-fx-pills-row">
              <button type="button" class="audio-fx-pill" data-rate="0.85">0.85×</button>
              <button type="button" class="audio-fx-pill" data-rate="1.00">1.00×</button>
              <button type="button" class="audio-fx-pill" data-rate="1.25">1.25×</button>
              <button type="button" class="audio-fx-pill" data-rate="1.50">1.50×</button>
              <button type="button" class="audio-fx-pill" data-rate="1.75">1.75×</button>
            </div>
          </div>

          <div class="audio-fx-slider-row audio-fx-pitch-card">
            <div class="audio-fx-slider-header">
              <span class="audio-fx-slider-label">
                <svg class="audio-fx-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M9 3v7a3 3 0 0 0 6 0V3"/><line x1="12" y1="13" x2="12" y2="21"/><circle cx="12" cy="21.5" r="1"/><path d="M6 6c-.5 1-.5 2 0 3M18 6c.5 1 .5 2 0 3"/></svg>
                <span data-fx="pitch">${FX('pitch')}</span>
              </span>
              <span id="audio-fx-pitch-val" class="audio-fx-slider-val audio-fx-val-pulse">${pitchText(Number(customSettings.pitchSemitones) || 0)}</span>
            </div>

            <div class="audio-fx-stepper-wrap">
              <button type="button" class="audio-fx-step-btn" id="audio-fx-pitch-down" data-fx-title="pitchDown" title="${FX('pitchDown')}">‹</button>
              <div class="audio-fx-slider-container">
                <input type="range" id="audio-fx-pitch-slider" class="audio-fx-slider" min="-12" max="12" step="1" value="${customSettings.pitchSemitones || 0}" />
              </div>
              <button type="button" class="audio-fx-step-btn" id="audio-fx-pitch-up" data-fx-title="pitchUp" title="${FX('pitchUp')}">›</button>
            </div>

            <div class="audio-fx-pills-row">
              <button type="button" class="audio-fx-pitch-pill" data-semitones="-2">-2 st</button>
              <button type="button" class="audio-fx-pitch-pill" data-semitones="-1">-1 st</button>
              <button type="button" class="audio-fx-pitch-pill" data-semitones="0">0 (${FX('natural')})</button>
              <button type="button" class="audio-fx-pitch-pill" data-semitones="1">+1 st</button>
              <button type="button" class="audio-fx-pitch-pill" data-semitones="2">+2 st</button>
            </div>
          </div>

          <div class="audio-fx-slider-row audio-fx-loudness-card">
            <div class="audio-fx-slider-header">
              <span class="audio-fx-slider-label">
                <svg class="audio-fx-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 9.5v5h3.8l4.7 4.2V5.3L6.8 9.5H3z"/><path d="M15.5 8.5c1.2 1 1.9 2.2 1.9 3.5s-.7 2.5-1.9 3.5"/><path d="M18.8 5.8c2.1 1.8 3.2 4 3.2 6.2s-1.1 4.4-3.2 6.2"/></svg>
                <span data-fx="loudness">${FX('loudness')}</span>
              </span>
              <button type="button" id="audio-fx-loudness-toggle-btn" class="audio-fx-mini-toggle${customSettings.loudnessNormalization ? ' active' : ''}">
                ${customSettings.loudnessNormalization ? FX('on') : FX('off')}
              </button>
            </div>
            <div class="audio-fx-card-desc" data-fx="loudnessDesc">${FX('loudnessDesc')}</div>
          </div>

          <div class="audio-fx-slider-row audio-fx-balance-card">
            <div class="audio-fx-slider-header">
              <span class="audio-fx-slider-label">
                <svg class="audio-fx-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3 12h18M12 3v18"/></svg>
                <span data-fx="balance">${FX('balance')}</span>
              </span>
              <span id="audio-fx-pan-val" class="audio-fx-slider-val">${panText(Number(customSettings.stereoPan) || 0)}</span>
            </div>
            <div class="audio-fx-stepper-wrap">
              <button type="button" class="audio-fx-step-btn" id="audio-fx-pan-left" data-fx-title="panLeft" title="${FX('panLeft')}">L</button>
              <div class="audio-fx-slider-container">
                <input type="range" id="audio-fx-pan-slider" class="audio-fx-slider" min="-1.0" max="1.0" step="0.05" value="${customSettings.stereoPan || 0}" />
              </div>
              <button type="button" class="audio-fx-step-btn" id="audio-fx-pan-right" data-fx-title="panRight" title="${FX('panRight')}">R</button>
            </div>
          </div>

          <div class="audio-fx-slider-row audio-fx-widener-card">
            <div class="audio-fx-slider-header">
              <span class="audio-fx-slider-label">
                <svg class="audio-fx-icon" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><circle cx="12" cy="12" r="10"/><path d="M8 12a4 4 0 0 1 8 0"/></svg>
                <span data-fx="width">${FX('width')}</span>
              </span>
              <span id="audio-fx-width-val" class="audio-fx-slider-val">${pct(customSettings.stereoWidth || 0)}</span>
            </div>
            <div class="audio-fx-stepper-wrap">
              <button type="button" class="audio-fx-step-btn" id="audio-fx-width-down" data-fx-title="widthDown" title="${FX('widthDown')}">‹</button>
              <div class="audio-fx-slider-container">
                <input type="range" id="audio-fx-width-slider" class="audio-fx-slider" min="0" max="100" step="5" value="${customSettings.stereoWidth || 0}" />
              </div>
              <button type="button" class="audio-fx-step-btn" id="audio-fx-width-up" data-fx-title="widthUp" title="${FX('widthUp')}">›</button>
            </div>
          </div>

          <button type="button" id="audio-fx-reset-btn" class="audio-fx-reset-btn">
            <svg class="audio-fx-reset-icon" width="13" height="13" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"><path d="M3.5 12a8.5 8.5 0 1 0 2.5-6L2 10"/><path d="M2 4v6h6"/></svg>
            <span data-fx="reset">${FX('reset')}</span>
          </button>
        </div>
      </div>
    `;
    document.body.appendChild(menu);

    const positionAndClampMenu = () => {
      const rect = fxBtn.getBoundingClientRect();
      const menuWidth = 292;
      const leftPos = Math.max(10, Math.min(window.innerWidth - menuWidth - 10, rect.left - 20));
      const maxHeight = Math.max(240, window.innerHeight - 110);
      menu.style.maxHeight = `${maxHeight}px`;

      let savedH = parseInt(localStorage.getItem('neptune_fx_menu_height'), 10);
      let targetH = Number.isFinite(savedH) && savedH >= 240 ? savedH : 540;
      targetH = Math.min(targetH, maxHeight);
      menu.style.height = `${targetH}px`;
      menu.style.left = `${leftPos}px`;
      menu.style.bottom = `${Math.max(70, window.innerHeight - rect.top + 8)}px`;
    };

    fxBtn.addEventListener('click', (e) => {
      e.stopPropagation();
      positionAndClampMenu();
      menu.hidden = !menu.hidden;
      if (!menu.hidden) updateFxUi();
    });

    window.addEventListener('resize', () => {
      if (!menu.hidden) positionAndClampMenu();
    });

    // Top resize handle logic
    const resizeHandle = menu.querySelector('#audio-fx-resize-handle');
    if (resizeHandle) {
      resizeHandle.addEventListener('mousedown', (e) => {
        e.preventDefault();
        e.stopPropagation();
        resizeHandle.classList.add('active');
        document.body.style.cursor = 'ns-resize';
        const startY = e.clientY;
        const startHeight = menu.getBoundingClientRect().height;

        function onMouseMove(ev) {
          const delta = startY - ev.clientY;
          const maxH = Math.max(240, window.innerHeight - 110);
          const newH = Math.max(240, Math.min(maxH, startHeight + delta));
          menu.style.height = `${newH}px`;
        }

        function onMouseUp() {
          resizeHandle.classList.remove('active');
          document.body.style.cursor = '';
          document.removeEventListener('mousemove', onMouseMove);
          document.removeEventListener('mouseup', onMouseUp);
          const finalH = Math.round(menu.getBoundingClientRect().height);
          try {
            localStorage.setItem('neptune_fx_menu_height', String(finalH));
          } catch {}
        }

        document.addEventListener('mousemove', onMouseMove);
        document.addEventListener('mouseup', onMouseUp);
      });
    }

    menu.querySelectorAll('.audio-fx-item').forEach((item) => {
      item.addEventListener('click', () => {
        const mode = item.getAttribute('data-mode');
        applyFxMode(mode);
        menu.hidden = true;
      });
    });

    // Reverb controls
    const reverbSlider = document.getElementById('audio-fx-reverb-slider');
    reverbSlider?.addEventListener('input', (e) => {
      customSettings.reverb = Number(e.target.value);
      applyActiveGains();
      updateFxUi();
      persistFxState();
    });
    document.getElementById('audio-fx-reverb-down')?.addEventListener('click', (e) => {
      e.stopPropagation();
      customSettings.reverb = Math.max(0, Math.min(100, (Number(customSettings.reverb) || 40) - 5));
      applyActiveGains();
      updateFxUi();
      persistFxState();
    });
    document.getElementById('audio-fx-reverb-up')?.addEventListener('click', (e) => {
      e.stopPropagation();
      customSettings.reverb = Math.max(0, Math.min(100, (Number(customSettings.reverb) || 40) + 5));
      applyActiveGains();
      updateFxUi();
      persistFxState();
    });

    // Bass controls
    const bassSlider = document.getElementById('audio-fx-bass-slider');
    bassSlider?.addEventListener('input', (e) => {
      customSettings.bassBoost = Number(e.target.value);
      applyActiveGains();
      updateFxUi();
      persistFxState();
    });
    document.getElementById('audio-fx-bass-down')?.addEventListener('click', (e) => {
      e.stopPropagation();
      customSettings.bassBoost = Math.max(0, Math.min(15, (Number(customSettings.bassBoost) || 8) - 1));
      applyActiveGains();
      updateFxUi();
      persistFxState();
    });
    document.getElementById('audio-fx-bass-up')?.addEventListener('click', (e) => {
      e.stopPropagation();
      customSettings.bassBoost = Math.max(0, Math.min(15, (Number(customSettings.bassBoost) || 8) + 1));
      applyActiveGains();
      updateFxUi();
      persistFxState();
    });

    // Speed controls
    const speedSlider = document.getElementById('audio-fx-speed-slider');
    speedSlider?.addEventListener('input', (e) => {
      const val = Number(e.target.value);
      setSpeedRate(val, { syncPlayer: true });
    });
    document.getElementById('audio-fx-speed-down')?.addEventListener('click', (e) => {
      e.stopPropagation();
      const current = getEffectiveRate();
      setSpeedRate(current - 0.05, { syncPlayer: true });
    });
    document.getElementById('audio-fx-speed-up')?.addEventListener('click', (e) => {
      e.stopPropagation();
      const current = getEffectiveRate();
      setSpeedRate(current + 0.05, { syncPlayer: true });
    });

    menu.querySelectorAll('.audio-fx-pill').forEach((pill) => {
      pill.addEventListener('click', (e) => {
        e.stopPropagation();
        const rate = Number(pill.getAttribute('data-rate'));
        if (rate > 0) setSpeedRate(rate, { syncPlayer: true });
      });
    });

    // Pitch controls
    const pitchSlider = document.getElementById('audio-fx-pitch-slider');
    pitchSlider?.addEventListener('input', (e) => {
      const val = Number(e.target.value);
      setPitchSemitones(val);
    });
    document.getElementById('audio-fx-pitch-down')?.addEventListener('click', (e) => {
      e.stopPropagation();
      const current = Number(customSettings.pitchSemitones) || 0;
      setPitchSemitones(current - 1);
    });
    document.getElementById('audio-fx-pitch-up')?.addEventListener('click', (e) => {
      e.stopPropagation();
      const current = Number(customSettings.pitchSemitones) || 0;
      setPitchSemitones(current + 1);
    });
    menu.querySelectorAll('.audio-fx-pitch-pill').forEach((pill) => {
      pill.addEventListener('click', (e) => {
        e.stopPropagation();
        const semitones = Number(pill.getAttribute('data-semitones'));
        setPitchSemitones(semitones);
      });
    });

    // Loudness Normalization toggle in menu
    const loudnessBtn = document.getElementById('audio-fx-loudness-toggle-btn');
    loudnessBtn?.addEventListener('click', (e) => {
      e.stopPropagation();
      setLoudnessNormalization(!customSettings.loudnessNormalization);
    });

    // Settings panel loudness toggle sync
    const settingsToggle = document.getElementById('loudness-normalization-toggle');
    settingsToggle?.addEventListener('change', (e) => {
      setLoudnessNormalization(e.target.checked);
    });

    // Stereo Pan controls
    const panSlider = document.getElementById('audio-fx-pan-slider');
    panSlider?.addEventListener('input', (e) => {
      setStereoPan(Number(e.target.value));
    });
    document.getElementById('audio-fx-pan-left')?.addEventListener('click', (e) => {
      e.stopPropagation();
      const current = Number(customSettings.stereoPan) || 0;
      setStereoPan(current - 0.1);
    });
    document.getElementById('audio-fx-pan-center')?.addEventListener('click', (e) => {
      e.stopPropagation();
      setStereoPan(0);
    });
    document.getElementById('audio-fx-pan-right')?.addEventListener('click', (e) => {
      e.stopPropagation();
      const current = Number(customSettings.stereoPan) || 0;
      setStereoPan(current + 0.1);
    });

    // Stereo Width controls
    const widthSlider = document.getElementById('audio-fx-width-slider');
    widthSlider?.addEventListener('input', (e) => {
      setStereoWidth(Number(e.target.value));
    });
    document.getElementById('audio-fx-width-down')?.addEventListener('click', (e) => {
      e.stopPropagation();
      const current = Number(customSettings.stereoWidth) || 0;
      setStereoWidth(current - 10);
    });
    document.getElementById('audio-fx-width-up')?.addEventListener('click', (e) => {
      e.stopPropagation();
      const current = Number(customSettings.stereoWidth) || 0;
      setStereoWidth(current + 10);
    });

    // Reset button
    const resetBtn = document.getElementById('audio-fx-reset-btn');
    resetBtn?.addEventListener('click', () => {
      customSettings = {
        reverb: 42,
        bassBoost: 8,
        nightcoreRate: 1.25,
        slowedRate: 0.85,
        customRate: 1.0,
        speed: 1.0,
        pitchSemitones: 0,
        loudnessNormalization: false,
        stereoPan: 0.0,
        stereoWidth: 0
      };
      applyFxMode('normal');
      if (window.__neptuneApplyPlaybackRate) {
        window.__neptuneApplyPlaybackRate(1.0, { notify: true, isManual: true, fromFx: true });
      }
      menu.hidden = true;
    });

    document.addEventListener('click', (e) => {
      if (!menu.contains(e.target) && e.target !== fxBtn) {
        menu.hidden = true;
      }
    });

    updateFxUi();
  }

  async function loadSavedFxState() {
    try {
      let savedMode = localStorage.getItem('neptune_audio_fx_mode');
      let savedCustom = null;
      let savedNorm = localStorage.getItem('neptune_loudness_normalization');
      try {
        const raw = localStorage.getItem('neptune_audio_fx_custom');
        if (raw) savedCustom = JSON.parse(raw);
      } catch {}

      if (window.neptune?.getSettings) {
        const settings = await window.neptune.getSettings();
        if (settings?.audioFxMode) savedMode = settings.audioFxMode;
        if (settings?.audioFxCustom && typeof settings.audioFxCustom === 'object') {
          savedCustom = { ...savedCustom, ...settings.audioFxCustom };
        }
        if (typeof settings?.loudnessNormalization === 'boolean') {
          savedNorm = settings.loudnessNormalization;
        }
      }

      if (savedCustom) {
        customSettings = { ...customSettings, ...savedCustom };
        if (savedCustom.speed && !savedCustom.customRate) {
          customSettings.customRate = Number(savedCustom.speed) || 1.0;
        }
      }
      if (savedNorm !== null && savedNorm !== undefined) {
        customSettings.loudnessNormalization = savedNorm === true || savedNorm === 'true';
      }

      if (savedMode && MODES.some((m) => m.id === savedMode)) {
        applyFxMode(savedMode, { skipSave: true });
      } else {
        updateFxUi();
      }
    } catch (e) {
      console.warn('[AudioFX] Kayitli durum okunamadi:', e);
    }
  }

  // Window API for other modules
  window.__neptuneAudioFx = {
    getMode: () => currentMode,
    setMode: (m) => applyFxMode(m),
    isFxActive: () => currentMode !== 'normal',
    getFixedRate: () => {
      if (currentMode === 'nightcore') return customSettings.nightcoreRate || 1.25;
      if (currentMode === 'slowed') return customSettings.slowedRate || 0.85;
      return null;
    },
    getPreservePitch: () => {
      if (currentMode === 'nightcore' || currentMode === 'slowed') return false;
      return true;
    },
    setRate: (rate) => {
      setSpeedRate(rate, { syncPlayer: false });
    },
    setCustomRate: (rate) => {
      setSpeedRate(rate, { syncPlayer: false });
    },
    syncRate: (rate) => {
      const normalized = Math.max(0.5, Math.min(2.0, Math.round(Number(rate) * 20) / 20));
      if (currentMode === 'nightcore') customSettings.nightcoreRate = normalized;
      else if (currentMode === 'slowed') customSettings.slowedRate = normalized;
      customSettings.customRate = normalized;
      customSettings.speed = normalized;
      updateFxUi();
    },
    getPitchSemitones: () => Number(customSettings.pitchSemitones) || 0,
    setPitchSemitones: (st) => setPitchSemitones(st),
    getLoudnessNormalization: () => Boolean(customSettings.loudnessNormalization),
    setLoudnessNormalization: (norm) => setLoudnessNormalization(norm),
    getStereoPan: () => Number(customSettings.stereoPan) || 0,
    setStereoPan: (pan) => setStereoPan(pan),
    getStereoWidth: () => Number(customSettings.stereoWidth) || 0,
    setStereoWidth: (w) => setStereoWidth(w),
    getCompressorNode: () => dynamicsCompressor
  };

  if (document.readyState === 'loading') {
    document.addEventListener('DOMContentLoaded', () => {
      setupUi();
      loadSavedFxState();
    });
  } else {
    setupUi();
    loadSavedFxState();
  }

  // 2C: Web Audio Context idle suspend (20s of pause) to reduce OS/audio DSP wakeups
  let audioCtxIdleTimer = null;
  function handleAudioPauseIdle() {
    if (audioCtxIdleTimer) clearTimeout(audioCtxIdleTimer);
    audioCtxIdleTimer = setTimeout(() => {
      const ctx = window.__neptuneAudioCtx;
      if (ctx && ctx.state === 'running' && audio.paused) {
        ctx.suspend().catch(() => {});
      }
    }, 20000);
  }

  function handleAudioResumeActive() {
    if (audioCtxIdleTimer) {
      clearTimeout(audioCtxIdleTimer);
      audioCtxIdleTimer = null;
    }
    const ctx = window.__neptuneAudioCtx;
    if (ctx && ctx.state === 'suspended') {
      ctx.resume().catch(() => {});
    }
  }

  audio.addEventListener('play', handleAudioResumeActive);
  audio.addEventListener('playing', handleAudioResumeActive);
  audio.addEventListener('pause', handleAudioPauseIdle);
  audio.addEventListener('ended', handleAudioPauseIdle);

  // Donanım ses çıkış kalkanı: cihaz değişiminde (kulaklık takılıp çıkarıldığında) ve uyku sonrası uyanmada otomatik resume
  if (typeof navigator !== 'undefined' && navigator.mediaDevices && typeof navigator.mediaDevices.addEventListener === 'function') {
    navigator.mediaDevices.addEventListener('devicechange', () => {
      const ctx = window.__neptuneAudioCtx;
      if (ctx && ctx.state === 'suspended' && !audio.paused) {
        ctx.resume().catch(() => {});
      }
    });
  }

  // AudioContext durum koruyucusu
  function watchAudioContextState() {
    const ctx = window.__neptuneAudioCtx;
    if (ctx && !ctx.__neptuneStateWatcher) {
      ctx.__neptuneStateWatcher = true;
      ctx.addEventListener('statechange', () => {
        if (ctx.state === 'suspended' && !audio.paused) {
          ctx.resume().catch(() => {});
        }
      });
    }
  }

  document.addEventListener('click', () => {
    initAudioNodes();
    watchAudioContextState();
  }, { once: true });
  audio.addEventListener('play', () => {
    initAudioNodes();
    watchAudioContextState();
  }, { once: true });
})();
