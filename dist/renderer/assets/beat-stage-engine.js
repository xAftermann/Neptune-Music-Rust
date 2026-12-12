/**
 * Ritim Sahnesi — Gercek Zamanli 2048-FFT Onset Dedektoru (Katman A) ve
 * Ongorulu Beatmap Zamanlayicisi (Katman B Hibrit Motoru).
 *
 * Mevcut spektrum gorsellestirici analizorune (fftSize=256) dokunmadan
 * window.__neptuneAudioNodes.gainNode uzerinden yan dal (side-branch) AnalyserNode
 * olusturur. Kare icinde nesne tahsisi yapmaz (sifir GC takilmasi).
 */
(function () {
  'use strict';

  const FFT_SIZE = 2048;
  const BIN_COUNT = FFT_SIZE / 2; // 1024
  const RING_LEN = 64;

  // Sabit siralama yardimcisi (sabit uzunluklu kucuk tamponda medyan)
  function fastMedian(src, count, ringIdx, scratch) {
    if (count <= 0) return 0;
    for (let i = 0; i < count; i++) {
      scratch[i] = src[i];
    }
    for (let i = 1; i < count; i++) {
      const v = scratch[i];
      let j = i - 1;
      while (j >= 0 && scratch[j] > v) {
        scratch[j + 1] = scratch[j];
        j--;
      }
      scratch[j + 1] = v;
    }
    const mid = count >> 1;
    return (count & 1) === 1 ? scratch[mid] : 0.5 * (scratch[mid - 1] + scratch[mid]);
  }

  // Sirali dizide target'tan buyuk veya esit ilk indeks (O(log N))
  function lowerBound(arr, target) {
    let lo = 0;
    let hi = arr.length;
    while (lo < hi) {
      const mid = (lo + hi) >>> 1;
      if (arr[mid] < target) lo = mid + 1;
      else hi = mid;
    }
    return lo;
  }

  class AdaptiveBandGate {
    constructor(baseK, refractoryMs, minFlux) {
      this.baseK = baseK;
      this.refractoryMs = refractoryMs;
      this.minFlux = minFlux;
      this.ring = new Float32Array(RING_LEN);
      this.scratch = new Float32Array(RING_LEN);
      this.devScratch = new Float32Array(RING_LEN);
      this.writeIdx = 0;
      this.count = 0;
      this.lastHitMs = -99999;
    }

    reset() {
      this.writeIdx = 0;
      this.count = 0;
      this.lastHitMs = -99999;
    }

    pushAndCheck(flux, nowMs, sensitivity) {
      const med = this.count >= 8 ? fastMedian(this.ring, this.count, this.writeIdx, this.scratch) : 0;
      let mad = 0.01;
      if (this.count >= 8) {
        for (let i = 0; i < this.count; i++) {
          this.devScratch[i] = Math.abs(this.ring[i] - med);
        }
        mad = Math.max(0.006, fastMedian(this.devScratch, this.count, 0, this.scratch) * 1.4826);
      }

      this.ring[this.writeIdx] = flux;
      this.writeIdx = (this.writeIdx + 1) % RING_LEN;
      if (this.count < RING_LEN) this.count++;

      // Yuksek hassasiyet (1.5) -> daha dusuk esik carpani; dusuk hassasiyet (0.5) -> daha siki esik
      const sensScale = Math.max(0.55, Math.min(1.65, 1.55 - (sensitivity - 0.5) * 0.9));
      const threshold = med + this.baseK * sensScale * mad;

      if (flux > Math.max(this.minFlux * sensScale, threshold) && nowMs - this.lastHitMs >= this.refractoryMs) {
        this.lastHitMs = nowMs;
        const excess = flux - threshold;
        const strength = Math.min(1, 0.42 + excess / Math.max(0.04, threshold * 1.5));
        return strength;
      }
      return 0;
    }
  }

  class BeatStageEngine {
    constructor() {
      this.analyser = null;
      this.connectedGain = null;
      this.freqDb = new Float32Array(BIN_COUNT);
      this.timeDom = new Float32Array(FFT_SIZE);
      this.prevLin = new Float32Array(BIN_COUNT);
      this.hasPrevFrame = false;

      this.kickGate = new AdaptiveBandGate(2.75, 135, 0.068);
      this.snareGate = new AdaptiveBandGate(2.85, 145, 0.072);
      this.hatGate = new AdaptiveBandGate(2.65, 95, 0.055);
      this.guitarGate = new AdaptiveBandGate(2.75, 135, 0.065);
      this.bassGate = new AdaptiveBandGate(2.7, 135, 0.065);

      this.sensitivity = 1.0;
      this.beatmap = null;
      this.beatmapTrackId = null;

      // Canli IOI (beatmap yokken tempo tahmini)
      this.liveHitTimes = new Float64Array(16);
      this.liveHitCount = 0;
      this.liveHitIdx = 0;
      this.liveIoiScratch = new Float32Array(16);
      this.liveBpm = 120;
      this.lastLiveBeatMs = 0;
      this.liveBeatCounter = 0;
      this.guitarStrokeDir = 1; // +1 asagi pena, -1 yukari pena

      // Son islenen beatmap indeksleri (tekrarli olay yayinini onlemek icin)
      this.lastEmittedBeatIdx = -1;
      this.lastGuitarHitIdx = -1;
      this.lastSeekTime = 0;

      // Disa aktarilan sifir-tahsisli durum nesnesi (her karede yerinde guncellenir)
      this.state = {
        playing: false,
        hasBeatmap: false,
        aiClassified: false,
        bpm: 120,
        section: 'idle',
        genre: 'rock',
        isInFill: false,
        isSolo: false,
        rms: 0,
        energy: 0,
        beatPhase: 0, // 0..1 vurus faz dongusu
        barPhase: 0,  // 0..1 4 vurusluk olcu fazi
        // Uzuv hazirlik (0..1 kalkis) ve darbe/sekme (0..1 vurus siddeti) degerleri
        kickPrep: 0,
        kickImpact: 0,
        snarePrep: 0,
        snareImpact: 0,
        hatPrep: 0,
        hatImpact: 0,
        crashImpact: 0,
        guitarPrep: 0,
        guitarImpact: 0,
        guitarStrokeDir: 1,
        fretPos: 0.35, // 0 (acik tel / ust sap) .. 1 (ince perde / govdeye yakin)
        bassPrep: 0,
        bassImpact: 0,
        // Surekli aktivite zarflari (0..1)
        drumsActivity: 0,
        guitarActivity: 0,
        bassActivity: 0,
        instruments: ['electric_guitar', 'drums', 'bass']
      };
    }

    ensureAnalyser() {
      const ctx = window.__neptuneAudioCtx;
      const gainNode = window.__neptuneAudioNodes?.gainNode;
      if (!ctx || !gainNode) return null;

      if (this.analyser && this.connectedGain === gainNode) {
        return this.analyser;
      }

      this.detachAnalyser();
      try {
        const an = ctx.createAnalyser();
        an.fftSize = FFT_SIZE;
        an.smoothingTimeConstant = 0.0;
        an.minDecibels = -92;
        an.maxDecibels = -8;
        gainNode.connect(an);
        this.analyser = an;
        this.connectedGain = gainNode;
        window.__neptuneRhythmAnalyser = an;
      } catch {
        this.analyser = null;
      }
      return this.analyser;
    }

    detachAnalyser() {
      if (this.analyser && this.connectedGain) {
        try {
          this.connectedGain.disconnect(this.analyser);
        } catch {}
      }
      this.analyser = null;
      this.connectedGain = null;
      this.hasPrevFrame = false;
    }

    setSensitivity(val) {
      const n = Number(val);
      if (Number.isFinite(n)) {
        this.sensitivity = Math.min(1.5, Math.max(0.5, n));
      }
    }

    setBeatmap(trackId, beatmap) {
      this.beatmapTrackId = trackId || null;
      this.beatmap = beatmap && typeof beatmap === 'object' ? beatmap : null;
      this.lastEmittedBeatIdx = -1;
      if (this.beatmap) {
        this.state.hasBeatmap = true;
        this.state.aiClassified = Boolean(this.beatmap.aiClassified);
        this.state.bpm = this.beatmap.bpm || 120;
        this.state.genre = this.beatmap.genre || 'rock';
        if (Array.isArray(this.beatmap.instruments) && this.beatmap.instruments.length > 0) {
          this.state.instruments = this.beatmap.instruments;
        }
      } else {
        this.state.hasBeatmap = false;
        this.state.aiClassified = false;
      }
    }

    onSeekOrTrackChange() {
      this.hasPrevFrame = false;
      this.kickGate.reset();
      this.snareGate.reset();
      this.hatGate.reset();
      this.guitarGate.reset();
      this.bassGate.reset();
      this.lastEmittedBeatIdx = -1;
    }

    recordLivePulse(nowMs) {
      this.liveHitTimes[this.liveHitIdx] = nowMs;
      this.liveHitIdx = (this.liveHitIdx + 1) % 16;
      if (this.liveHitCount < 16) this.liveHitCount++;
      this.lastLiveBeatMs = nowMs;
      this.liveBeatCounter++;

      if (this.liveHitCount >= 4) {
        // Kronolojik sirali zamanlardan ardisik IOI surelerini cikar
        let ioiLen = 0;
        const oldestIdx = this.liveHitCount < 16 ? 0 : this.liveHitIdx;
        let prevT = this.liveHitTimes[oldestIdx];
        for (let i = 1; i < this.liveHitCount; i++) {
          const curT = this.liveHitTimes[(oldestIdx + i) % 16];
          let dt = curT - prevT;
          prevT = curT;
          if (dt >= 240 && dt <= 1200) {
            // 50..250 BPM araligina normalize et
            if (dt < 310) dt *= 2;
            else if (dt > 960) dt *= 0.5;
            this.liveIoiScratch[ioiLen++] = dt;
          }
        }
        if (ioiLen >= 3) {
          const medMs = fastMedian(this.liveIoiScratch, ioiLen, 0, this.kickGate.scratch);
          if (medMs > 260 && medMs < 1100) {
            const targetBpm = 60000 / medMs;
            this.liveBpm = Math.round((this.liveBpm * 0.72 + targetBpm * 0.28) * 10) / 10;
          }
        }
      }
    }

    /**
     * Bir sonraki olay dizisinden hazirlik (anticipation) ve darbe (impact) degerini hesaplar.
     */
    evalEventTrack(times, tAudio, prepWindowAudioSec, decayAudioSec) {
      if (!times || times.length === 0) return { prep: 0, impact: 0, hitIdx: -1 };
      const idx = lowerBound(times, tAudio);
      let prep = 0;
      let impact = 0;
      let hitIdx = -1;

      // Yaklasan vurus icin hazirlik kalkisi (baget/pena yukari kalkar)
      if (idx < times.length) {
        const timeToNext = times[idx] - tAudio;
        if (timeToNext >= 0 && timeToNext <= prepWindowAudioSec) {
          const u = 1 - timeToNext / prepWindowAudioSec;
          // Yumusak ivmelenen kalkis egrisi
          prep = u * u * (3 - 2 * u);
        }
      }

      // Gecmis en yakin vurus icin darbe ve yaylanma sonumu
      if (idx > 0) {
        const elapsed = tAudio - times[idx - 1];
        if (elapsed >= 0 && elapsed <= decayAudioSec) {
          impact = Math.exp(-elapsed / (decayAudioSec * 0.28));
          hitIdx = idx - 1;
        }
      }

      return { prep, impact, hitIdx };
    }

    /**
     * Her animasyon karesinde cagrilir. Sifir nesne tahsisiyle this.state'i gunceller.
     */
    step(audioEl, nowMs, dtSec) {
      const st = this.state;
      const isPlaying = Boolean(audioEl && !audioEl.paused && !audioEl.ended && audioEl.readyState >= 2);
      st.playing = isPlaying;

      const decayFast = Math.exp(-dtSec * 14);
      const decayMed = Math.exp(-dtSec * 8);
      const decaySlow = Math.exp(-dtSec * 4.5);

      if (!isPlaying) {
        st.rms *= decayMed;
        st.energy *= decaySlow;
        st.kickPrep *= decayFast;
        st.kickImpact *= decayFast;
        st.snarePrep *= decayFast;
        st.snareImpact *= decayFast;
        st.hatPrep *= decayFast;
        st.hatImpact *= decayFast;
        st.crashImpact *= decaySlow;
        st.guitarPrep *= decayFast;
        st.guitarImpact *= decayFast;
        st.bassPrep *= decayFast;
        st.bassImpact *= decayFast;
        st.isInFill = false;
        if (!this.beatmap) st.section = 'idle';
        return st;
      }

      // --- KATMAN A: Gercek Zamanli 2048 FFT Analizi ---
      const analyser = this.ensureAnalyser();
      const ctx = window.__neptuneAudioCtx;
      const sampleRate = ctx?.sampleRate || 48000;
      const binHz = sampleRate / FFT_SIZE;

      let liveKickHit = 0;
      let liveSnareHit = 0;
      let liveHatHit = 0;
      let liveGuitarHit = 0;
      let liveBassHit = 0;
      let frameRms = 0;

      if (analyser) {
        analyser.getFloatTimeDomainData(this.timeDom);
        let sq = 0;
        for (let i = 0; i < FFT_SIZE; i += 2) {
          const s = this.timeDom[i];
          sq += s * s;
        }
        frameRms = Math.sqrt(sq / (FFT_SIZE / 2));

        analyser.getFloatFrequencyData(this.freqDb);

        const kLo = Math.max(1, Math.round(38 / binHz));
        const kHi = Math.min(BIN_COUNT - 1, Math.round(125 / binHz));
        const sBodyLo = Math.max(1, Math.round(155 / binHz));
        const sBodyHi = Math.min(BIN_COUNT - 1, Math.round(410 / binHz));
        const sWireLo = Math.max(1, Math.round(1800 / binHz));
        const sWireHi = Math.min(BIN_COUNT - 1, Math.round(5800 / binHz));
        const hatLo = Math.max(1, Math.round(6800 / binHz));
        const hatHi = Math.min(BIN_COUNT - 1, Math.round(15500 / binHz));
        const bassLo = Math.max(1, Math.round(48 / binHz));
        const bassHi = Math.min(BIN_COUNT - 1, Math.round(240 / binHz));
        const gtrLo = Math.max(1, Math.round(220 / binHz));
        const gtrHi = Math.min(BIN_COUNT - 1, Math.round(3800 / binHz));

        let kFlux = 0;
        let sBodyFlux = 0;
        let sWireFlux = 0;
        let sWireMag = 0;
        let hFlux = 0;
        let hMag = 0;
        let bFlux = 0;
        let bMag = 0;
        let gFlux = 0;
        let gMag = 0;
        let peakGtrBin = gtrLo;
        let peakGtrVal = 0;

        const maxBin = Math.min(BIN_COUNT - 1, hatHi);
        for (let b = 1; b <= maxBin; b++) {
          const db = this.freqDb[b];
          // -92..-8 dB -> 0..1 dogrusal olcekli buyukluk
          const normDb = db <= -92 ? 0 : (db + 92) / 84;
          const lin = normDb * normDb;
          const prev = this.hasPrevFrame ? this.prevLin[b] : lin;
          const diff = lin > prev ? lin - prev : 0;
          this.prevLin[b] = lin;

          if (b >= kLo && b <= kHi) {
            kFlux += diff;
          }
          if (b >= sBodyLo && b <= sBodyHi) {
            sBodyFlux += diff;
          }
          if (b >= sWireLo && b <= sWireHi) {
            sWireFlux += diff;
            sWireMag += lin;
          }
          if (b >= hatLo && b <= hatHi) {
            hFlux += diff;
            hMag += lin;
          }
          if (b >= bassLo && b <= bassHi) {
            bFlux += diff;
            bMag += lin;
          }
          if (b >= gtrLo && b <= gtrHi) {
            gFlux += diff;
            gMag += lin;
            if (lin > peakGtrVal) {
              peakGtrVal = lin;
              peakGtrBin = b;
            }
          }
        }
        this.hasPrevFrame = true;

        kFlux /= Math.max(1, kHi - kLo + 1);
        sBodyFlux /= Math.max(1, sBodyHi - sBodyLo + 1);
        sWireFlux /= Math.max(1, sWireHi - sWireLo + 1);
        sWireMag /= Math.max(1, sWireHi - sWireLo + 1);
        hFlux /= Math.max(1, hatHi - hatLo + 1);
        hMag /= Math.max(1, hatHi - hatLo + 1);
        bFlux /= Math.max(1, bassHi - bassLo + 1);
        bMag /= Math.max(1, bassHi - bassLo + 1);
        gFlux /= Math.max(1, gtrHi - gtrLo + 1);
        gMag /= Math.max(1, gtrHi - gtrLo + 1);

        const snCombined = sWireMag > 0.02 ? (0.45 * sBodyFlux + 0.55 * sWireFlux * 1.6) : 0;
        const gtrPluckFlux = sWireFlux > 0.008 ? gFlux : gFlux * 0.25;
        liveKickHit = this.kickGate.pushAndCheck(kFlux, nowMs, this.sensitivity);
        liveSnareHit = this.snareGate.pushAndCheck(snCombined, nowMs, this.sensitivity);
        liveHatHit = this.hatGate.pushAndCheck(hFlux, nowMs, this.sensitivity);
        liveGuitarHit = this.guitarGate.pushAndCheck(gtrPluckFlux, nowMs, this.sensitivity);
        liveBassHit = this.bassGate.pushAndCheck(bFlux, nowMs, this.sensitivity);

        if (liveKickHit > 0.55 || liveSnareHit > 0.55) {
          this.recordLivePulse(nowMs);
        }
        if (liveHatHit > 0.82 && hMag > 0.18) {
          st.crashImpact = Math.max(st.crashImpact, 0.85);
        }

        // Beatmap yokken canli aktivite ve sap (fret) pozisyonu guncellemesi (yalnizca gercek vuruslarda yukselir)
        if (!this.beatmap) {
          const targetDrums = Math.max(liveKickHit, liveSnareHit, liveHatHit * 0.85);
          const targetGtr = liveGuitarHit;
          const targetBass = Math.max(liveBassHit, liveKickHit * 0.6);
          st.drumsActivity = targetDrums > st.drumsActivity
            ? targetDrums
            : st.drumsActivity * Math.exp(-dtSec * 3.5);
          st.guitarActivity = targetGtr > st.guitarActivity
            ? targetGtr
            : st.guitarActivity * Math.exp(-dtSec * 3.5);
          st.bassActivity = targetBass > st.bassActivity
            ? targetBass
            : st.bassActivity * Math.exp(-dtSec * 3.5);

          if (liveGuitarHit > 0.4 && peakGtrVal > 0.05) {
            const hz = Math.max(110, peakGtrBin * binHz);
            const normFret = Math.min(1, Math.max(0, Math.log2(hz / 196) / 2.6));
            st.fretPos += (normFret - st.fretPos) * Math.min(1, dtSec * 6);
          }
        }
      }

      st.rms += (frameRms - st.rms) * Math.min(1, dtSec * 12);
      const liveEnergy = Math.min(1, st.rms * 3.4);

      // --- KATMAN B + A: Ongorulu Zamanlama ve Birlestirme ---
      const rate = Math.max(0.5, Math.min(2.0, audioEl.playbackRate || 1));
      const latencySec = (Number(ctx?.outputLatency) || 0) + (Number(ctx?.baseLatency) || 0);
      const tAudio = Math.max(0, (audioEl.currentTime || 0) - latencySec);
      const prepAudioSec = 0.08 * rate;
      const decayAudioSec = 0.14 * rate;

      const bm = this.beatmap;
      if (bm && Array.isArray(bm.beats) && bm.beats.length > 0) {
        st.hasBeatmap = true;
        st.bpm = Math.round(bm.bpm * rate * 10) / 10;

        // Vurus fazi (0..1) ve olcu fazi (0..1)
        const bIdx = lowerBound(bm.beats, tAudio);
        const prevBeat = bIdx > 0 ? bm.beats[bIdx - 1] : 0;
        const nextBeat = bIdx < bm.beats.length ? bm.beats[bIdx] : prevBeat + 60 / Math.max(40, bm.bpm);
        const span = Math.max(0.12, nextBeat - prevBeat);
        st.beatPhase = Math.min(1, Math.max(0, (tAudio - prevBeat) / span));
        st.barPhase = (((bIdx > 0 ? bIdx - 1 : 0) % 4) + st.beatPhase) / 4;

        // Yeni vurus gerceklestiginde neptune:beat olayi yayinla
        if (bIdx - 1 !== this.lastEmittedBeatIdx && bIdx > 0 && Math.abs(tAudio - prevBeat) < 0.09) {
          this.lastEmittedBeatIdx = bIdx - 1;
          try {
            window.dispatchEvent(new CustomEvent('neptune:beat', {
              detail: {
                beatIndex: bIdx - 1,
                bpm: st.bpm,
                section: st.section,
                energy: st.energy,
                isDownbeat: Array.isArray(bm.downbeats) && bm.downbeats.includes(prevBeat)
              }
            }));
          } catch {}
        }

        // Bolum (section) bul
        let curSec = 'verse';
        let secEnergy = liveEnergy;
        if (Array.isArray(bm.sections)) {
          for (let i = 0; i < bm.sections.length; i++) {
            const s = bm.sections[i];
            if (tAudio >= s.start && tAudio <= s.end) {
              curSec = s.label || 'verse';
              secEnergy = Math.max(liveEnergy * 0.7, s.energy || 0.5);
              break;
            }
          }
        }
        st.section = curSec;
        st.isSolo = curSec === 'solo';
        st.energy += (secEnergy - st.energy) * Math.min(1, dtSec * 4);

        // Fill kontrolu
        let inFill = false;
        if (bm.drums && Array.isArray(bm.drums.fills)) {
          for (let i = 0; i < bm.drums.fills.length; i++) {
            const fl = bm.drums.fills[i];
            if (tAudio >= fl.start && tAudio <= fl.end) {
              inFill = true;
              break;
            }
          }
        }
        st.isInFill = inFill;

        // Enstruman aktivite egrileri ve sap pozisyonu
        let aIdx = 0;
        if (bm.activity && bm.activity.step > 0) {
          aIdx = Math.min(
            (bm.activity.drums?.length || 1) - 1,
            Math.max(0, Math.floor(tAudio / bm.activity.step))
          );
          st.drumsActivity = bm.activity.drums ? (bm.activity.drums[aIdx] ?? 0) : 0;
          st.guitarActivity = bm.activity.guitar ? (bm.activity.guitar[aIdx] ?? 0) : 0;
          st.bassActivity = bm.activity.bass ? (bm.activity.bass[aIdx] ?? 0) : 0;
        }

        // Sessizlik ve enstruman varlik kapilari: o bolumde ilgili enstruman yoksa tamamen suskun (0) kalir
        const silenceGate = st.rms < 0.0025 ? 0 : 1.0;
        const drumActiveGate = st.drumsActivity >= 0.12 ? silenceGate : 0;
        const hasGuitarInBand =
          !Array.isArray(st.instruments) ||
          st.instruments.includes('electric_guitar') ||
          st.instruments.includes('acoustic_guitar');
        const guitarActiveGate = (hasGuitarInBand && st.guitarActivity >= 0.15) ? silenceGate : 0;
        const bassActiveGate = st.bassActivity >= 0.15 ? silenceGate : 0;

        // Davul haritasi (yalnizca gercek kick / snare / hat / crash olaylarinda vurur, yapay 8'lik izgara yok)
        const kEv = this.evalEventTrack(bm.drums?.kick, tAudio, prepAudioSec, decayAudioSec);
        const sEv = this.evalEventTrack(bm.drums?.snare, tAudio, prepAudioSec, decayAudioSec);
        const hEv = this.evalEventTrack(bm.drums?.hat, tAudio, prepAudioSec * 0.75, decayAudioSec * 0.75);
        const cEv = this.evalEventTrack(bm.drums?.crash, tAudio, prepAudioSec, decayAudioSec * 2.0);

        st.kickPrep = kEv.prep * drumActiveGate;
        st.kickImpact = Math.max(kEv.impact * drumActiveGate, drumActiveGate > 0 && liveKickHit > 0.65 ? liveKickHit * 0.75 : 0);

        st.snarePrep = sEv.prep * drumActiveGate;
        st.snareImpact = Math.max(sEv.impact * drumActiveGate, drumActiveGate > 0 && liveSnareHit > 0.65 ? liveSnareHit * 0.75 : 0);

        st.hatPrep = hEv.prep * drumActiveGate;
        st.hatImpact = Math.max(hEv.impact * drumActiveGate, drumActiveGate > 0 && liveHatHit > 0.65 ? liveHatHit * 0.7 : 0);

        st.crashImpact = Math.max(st.crashImpact * decaySlow, cEv.impact * drumActiveGate);

        // Gitar ve Bas: genel tempo vurus izgarasi (bm.beats) yerine yalnizca gercek pena/tel onsetleriyle tetiklenir
        const gtrTrack = bm.guitarOnsets || bm.drums?.guitar || [];
        const bassTrack = bm.bassOnsets || bm.drums?.bass || [];
        const gEv = this.evalEventTrack(gtrTrack, tAudio, prepAudioSec, decayAudioSec);
        const bsEv = this.evalEventTrack(bassTrack, tAudio, prepAudioSec, decayAudioSec);

        const gScale = st.guitarActivity * guitarActiveGate;
        st.guitarPrep = gEv.prep * gScale;
        st.guitarImpact = Math.max(gEv.impact * gScale, guitarActiveGate > 0 && liveGuitarHit > 0.65 ? liveGuitarHit * 0.75 : 0);
        if (st.guitarImpact > 0.35 && gEv.hitIdx >= 0 && gEv.hitIdx !== this.lastGuitarHitIdx) {
          this.lastGuitarHitIdx = gEv.hitIdx;
          this.guitarStrokeDir = -this.guitarStrokeDir;
          st.guitarStrokeDir = this.guitarStrokeDir;
        }

        const bScale = st.bassActivity * bassActiveGate;
        st.bassPrep = bsEv.prep * bScale;
        st.bassImpact = Math.max(bsEv.impact * bScale, bassActiveGate > 0 && liveBassHit > 0.65 ? liveBassHit * 0.75 : 0);

        // Sol el sap (fret) pozisyonu yalnizca gercekten gitar veya bas tel vurusu oldugunda degisir
        if ((st.guitarImpact > 0.25 || st.bassImpact > 0.25) && bm.activity?.dominantPitch) {
          const pc = bm.activity.dominantPitch[aIdx] ?? 4;
          const targetFret = (pc % 12) / 11;
          st.fretPos += (targetFret - st.fretPos) * Math.min(1, dtSec * 6);
        }
      } else {
        // --- SAF CANLI MOD (Akis sarkilari veya beatmap henuz hazirlanirken) ---
        st.hasBeatmap = false;
        st.bpm = Math.round(this.liveBpm * rate * 10) / 10;
        st.energy += (liveEnergy - st.energy) * Math.min(1, dtSec * 5);
        st.section = st.energy > 0.68 ? 'chorus' : st.energy < 0.22 ? 'intro' : 'verse';
        st.isSolo = false;
        st.isInFill = false;

        const periodMs = 60000 / Math.max(55, st.bpm);
        const sinceLastMs = nowMs - this.lastLiveBeatMs;
        const phase = periodMs > 0 ? (sinceLastMs % periodMs) / periodMs : 0;
        st.beatPhase = Math.min(1, Math.max(0, phase));
        st.barPhase = ((this.liveBeatCounter % 4) + st.beatPhase) / 4;

        // Canli modda sahte tahmini baget/pena kaldirma (predPrep) yapilmaz; yalnizca gercek esik asildiginda vurulur
        st.kickPrep = 0;
        st.kickImpact = liveKickHit > 0 ? liveKickHit : st.kickImpact * decayFast;

        st.snarePrep = 0;
        st.snareImpact = liveSnareHit > 0 ? liveSnareHit : st.snareImpact * decayFast;

        st.hatPrep = 0;
        st.hatImpact = liveHatHit > 0 ? liveHatHit : st.hatImpact * decayFast;
        st.crashImpact *= decaySlow;

        st.guitarPrep = 0;
        if (liveGuitarHit > 0) {
          st.guitarImpact = liveGuitarHit;
          this.guitarStrokeDir = -this.guitarStrokeDir;
          st.guitarStrokeDir = this.guitarStrokeDir;
        } else {
          st.guitarImpact *= decayFast;
        }

        st.bassPrep = 0;
        st.bassImpact = liveBassHit > 0 ? liveBassHit : st.bassImpact * decayFast;
      }

      return st;
    }
  }

  window.__NeptuneBeatStageEngine = BeatStageEngine;
})();
