/**
 * Ritim Sahnesi — Prosedurel 2D Karakter Iskeletleri (2-Bone IK / FK) ve Neon Sahne Cizim Motoru:
 * Davulcu (kick pedali, trampet, hi-hat, tom ve sallanan crash zili),
 * Elektro / Akustik Gitarist (sap uzerinde kayan perde eli, asagi/yukari pena vurusu, solo pozu, headbang),
 * Bas Gitarist (kick ile kilitli groove, parmak cekisi) ve
 * DJ / Synth Performanscisi (donen cift pikap, isikli pad matrisi, drop aninda eller havada)
 * sahnelerini hem kompakt yuvada hem genisletilmis konser panelinde gercek zamanli cizer.
 */
(function () {
  'use strict';

  // Sifir-tahsisli 2 eklemli Ters Kinematik (Two-Bone Inverse Kinematics) cozucu
  const ikOut = { ex: 0, ey: 0, hx: 0, hy: 0 };
  function solveTwoBoneIK(sx, sy, tx, ty, L1, L2, bendDir) {
    let dx = tx - sx;
    let dy = ty - sy;
    let dist = Math.hypot(dx, dy);
    const maxReach = (L1 + L2) * 0.992;
    const minReach = Math.abs(L1 - L2) + 0.5;

    if (dist > maxReach) {
      const scale = maxReach / dist;
      dx *= scale;
      dy *= scale;
      dist = maxReach;
    } else if (dist < minReach) {
      const scale = minReach / Math.max(0.001, dist);
      dx *= scale;
      dy *= scale;
      dist = minReach;
    }

    const cosAngle = Math.max(-1, Math.min(1, (L1 * L1 + dist * dist - L2 * L2) / (2 * L1 * dist)));
    const baseAngle = Math.atan2(dy, dx);
    const offsetAngle = Math.acos(cosAngle) * (bendDir >= 0 ? 1 : -1);
    const shoulderAngle = baseAngle + offsetAngle;

    ikOut.ex = sx + Math.cos(shoulderAngle) * L1;
    ikOut.ey = sy + Math.sin(shoulderAngle) * L1;
    ikOut.hx = sx + dx;
    ikOut.hy = sy + dy;
    return ikOut;
  }

  function parseHexOrRgb(raw) {
    const s = String(raw || '').trim();
    if (s.startsWith('#')) {
      let hex = s.slice(1);
      if (hex.length === 3) hex = hex[0] + hex[0] + hex[1] + hex[1] + hex[2] + hex[2];
      const num = parseInt(hex, 16);
      if (!Number.isNaN(num)) {
        return { r: (num >> 16) & 255, g: (num >> 8) & 255, b: num & 255 };
      }
    }
    const m = s.match(/(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/);
    if (m) {
      return { r: Number(m[1]), g: Number(m[2]), b: Number(m[3]) };
    }
    return { r: 66, g: 184, b: 255 };
  }

  function rgba(c, a) {
    return `rgba(${c.r}, ${c.g}, ${c.b}, ${a.toFixed(3)})`;
  }

  class BeatStageRenderer {
    constructor() {
      this.accent = { r: 66, g: 184, b: 255 };
      this.secondary = { r: 255, g: 72, b: 148 };
      this.warm = { r: 255, g: 188, b: 66 };
      this.colorTick = 0;
      this.timeAcc = 0;
      this.cymbalPhase = 0;
      this.platterAngle = 0;
      this.styleOverride = 'auto';
      this.reducedMotion = false;
    }

    refreshThemeColors() {
      try {
        const cs = getComputedStyle(document.documentElement);
        const cham = cs.getPropertyValue('--chameleon-accent').trim();
        const green = cs.getPropertyValue('--green').trim();
        this.accent = parseHexOrRgb(cham || green || '#42b8ff');
        // Tamamlayici neon ikincil renk uret
        this.secondary = {
          r: Math.min(255, Math.max(90, 255 - Math.round(this.accent.r * 0.35) + 40)),
          g: Math.min(255, Math.max(65, Math.round(this.accent.b * 0.55))),
          b: Math.min(255, Math.max(120, Math.round(this.accent.r * 0.75 + 80)))
        };
      } catch {}
    }

    resolveActiveGenre(state) {
      if (this.styleOverride && this.styleOverride !== 'auto') {
        return this.styleOverride;
      }
      return state.genre || 'rock';
    }

    drawLimb(ctx, x1, y1, x2, y2, x3, y3, width, color) {
      ctx.strokeStyle = color;
      ctx.lineWidth = width;
      ctx.lineCap = 'round';
      ctx.lineJoin = 'round';
      ctx.beginPath();
      ctx.moveTo(x1, y1);
      ctx.lineTo(x2, y2);
      ctx.lineTo(x3, y3);
      ctx.stroke();
    }

    /**
     * DAVULCU + TAM DAVUL SETI (Kick + Pedal + Snare + Hi-Hat + Tom + Crash Zili)
     */
    drawDrummer(ctx, cx, floorY, scale, state, isAcoustic) {
      const playing = state.playing;
      const kickHit = state.kickImpact;
      const snareHit = state.snareImpact;
      const hatHit = state.hatImpact;
      const crashHit = state.crashImpact;
      const isDrumming = playing && (
        (state.drumsActivity || 0) >= 0.15 ||
        kickHit > 0.05 ||
        snareHit > 0.05 ||
        hatHit > 0.05 ||
        crashHit > 0.05
      );
      const groove = isDrumming && !this.reducedMotion
        ? Math.sin(state.beatPhase * Math.PI * 2) * (0.8 + state.energy * 1.1) * scale
        : 0;
      const acc = this.accent;
      const sec = this.secondary;

      // Cajon / Akustik vurmalilar varyanti
      if (isAcoustic) {
        const seatY = floorY - 22 * scale;
        // Cajon kutusu
        ctx.fillStyle = 'rgba(14, 18, 26, 0.92)';
        ctx.strokeStyle = rgba(this.warm, 0.75 + kickHit * 0.25);
        ctx.lineWidth = 1.6 * scale;
        ctx.beginPath();
        ctx.roundRect(cx - 10 * scale, floorY - 24 * scale, 20 * scale, 24 * scale, 3 * scale);
        ctx.fill();
        ctx.stroke();

        // Ses deligi halkasi
        ctx.strokeStyle = rgba(acc, 0.55 + kickHit * 0.45);
        ctx.beginPath();
        ctx.arc(cx + 2 * scale, floorY - 12 * scale, (4.2 + kickHit * 1.4) * scale, 0, Math.PI * 2);
        ctx.stroke();

        // Govde (öne egilerek cajon calan muzisyen)
        const hipX = cx - 4 * scale;
        const hipY = seatY;
        const shX = hipX + 6 * scale;
        const shY = hipY - 22 * scale + groove * 0.5;

        // Bacaklar
        this.drawLimb(ctx, hipX, hipY, cx + 11 * scale, floorY - 13 * scale, cx + 13 * scale, floorY - 1 * scale, 3.2 * scale, rgba(acc, 0.85));
        // Govde
        ctx.strokeStyle = '#e8f4ff';
        ctx.lineWidth = 3.8 * scale;
        ctx.beginPath();
        ctx.moveTo(hipX, hipY);
        ctx.lineTo(shX, shY);
        ctx.stroke();

        // Bas
        const headBob = isDrumming ? (kickHit * 1.2 + snareHit * 1.0) * scale : 0;
        ctx.fillStyle = '#090d14';
        ctx.strokeStyle = rgba(acc, 0.95);
        ctx.lineWidth = 1.8 * scale;
        ctx.beginPath();
        ctx.arc(shX + 2 * scale, shY - 7.5 * scale + headBob, 5.2 * scale, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();

        // Eller cajon on yuzune vurur (davul yoksa sabit dinlenir)
        const rHandY = floorY - 16 * scale + (isDrumming ? (-state.kickPrep * 3.5 + kickHit * 2.0) * scale : 0);
        const lHandY = floorY - 20 * scale + (isDrumming ? (-state.snarePrep * 3.5 + snareHit * 2.0) * scale : 0);
        const armR = solveTwoBoneIK(shX, shY + 2 * scale, cx + 8 * scale, rHandY, 12 * scale, 12 * scale, -1);
        this.drawLimb(ctx, shX, shY + 2 * scale, armR.ex, armR.ey, armR.hx, armR.hy, 2.5 * scale, '#ffffff');
        const armL = solveTwoBoneIK(shX, shY + 2 * scale, cx + 9 * scale, lHandY, 12 * scale, 12 * scale, -1);
        this.drawLimb(ctx, shX, shY + 2 * scale, armL.ex, armL.ey, armL.hx, armL.hy, 2.3 * scale, rgba(acc, 0.9));
        return;
      }

      // --- TAM AKUSTIK / ROCK DAVUL SETI ---
      const hipX = cx - 4 * scale;
      const hipY = floorY - 25 * scale;
      const shX = hipX + 1 * scale;
      const shY = hipY - 20 * scale + groove * 0.4;

      // Tabure ve bacak + kick pedali
      const pedalDown = isDrumming ? (kickHit * 2.2 - state.kickPrep * 1.0) * scale : 0;
      const footX = cx + 8 * scale;
      const footY = floorY - 3 * scale + pedalDown * 0.4;
      this.drawLimb(ctx, hipX, hipY, cx + 4 * scale, floorY - 13 * scale, footX, footY, 2.8 * scale, rgba(acc, 0.72));

      // Govde
      ctx.strokeStyle = '#eaf6ff';
      ctx.lineWidth = 3.8 * scale;
      ctx.lineCap = 'round';
      ctx.beginPath();
      ctx.moveTo(hipX, hipY);
      ctx.lineTo(shX, shY);
      ctx.stroke();

      // Bas (yalnizca gercek vuruslarda kontrollu bas sallama)
      const headDrop = isDrumming && !this.reducedMotion ? (kickHit * 1.2 + snareHit * 1.4) * scale : 0;
      const headX = shX + headDrop * 0.3;
      const headY = shY - 7.8 * scale + headDrop * 0.65;
      ctx.fillStyle = '#070b12';
      ctx.strokeStyle = rgba(acc, 0.96);
      ctx.lineWidth = 1.9 * scale;
      ctx.beginPath();
      ctx.arc(headX, headY, 5.3 * scale, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();

      // Enstruman hedef koordinatlari
      const kickCx = cx + 14 * scale;
      const kickCy = floorY - 13.5 * scale;
      const kickR = (12.2 + kickHit * 1.6) * scale;

      const snareX = cx - 16 * scale;
      const snareY = floorY - 23 * scale + snareHit * 1.2 * scale;

      const tomX = cx + 6 * scale;
      const tomY = floorY - 31 * scale;

      const hatX = cx - 25 * scale;
      const hatY = floorY - 33 * scale + hatHit * 0.9 * scale;

      const crashX = cx + 23 * scale;
      const crashY = floorY - 43 * scale;

      // Sol kol + Sol baget (Snare veya Fill sirasinda Tom vurusu; davul yoksa sakin durur)
      const leftTargetX = isDrumming && state.isInFill && Math.sin(this.timeAcc * 22) > 0 ? tomX : snareX + 2 * scale;
      const leftBaseY = isDrumming && state.isInFill && Math.sin(this.timeAcc * 22) > 0 ? tomY : snareY;
      const lLift = isDrumming ? (state.snarePrep * 5.2 - snareHit * 2.2) * scale : 0;
      const lTipX = leftTargetX;
      const lTipY = leftBaseY - 2 * scale - lLift;
      const lHandX = lTipX + 4 * scale;
      const lHandY = lTipY - 3.5 * scale - (isDrumming ? state.snarePrep * 1.5 * scale : 0);
      const lArm = solveTwoBoneIK(shX - 3 * scale, shY + 2 * scale, lHandX, lHandY, 12 * scale, 11.5 * scale, 1);
      this.drawLimb(ctx, shX - 3 * scale, shY + 2 * scale, lArm.ex, lArm.ey, lArm.hx, lArm.hy, 2.4 * scale, rgba(acc, 0.92));

      // Sol baget
      ctx.strokeStyle = '#ffffff';
      ctx.lineWidth = 1.4 * scale;
      ctx.beginPath();
      ctx.moveTo(lArm.hx, lArm.hy);
      ctx.lineTo(lTipX, lTipY);
      ctx.stroke();

      // Sag kol + Sag baget (Crash vurusu varsa Crash ziline, yoksa Hi-Hat veya Fill'de Tom'a gider)
      let rTargetX = hatX + 3 * scale;
      let rBaseY = hatY;
      let rLift = isDrumming ? (state.hatPrep * 4.2 - hatHit * 1.8) * scale : 0;
      if (isDrumming && crashHit > 0.45) {
        rTargetX = crashX - 2 * scale;
        rBaseY = crashY + 1 * scale;
        rLift = (1 - crashHit) * 3.5 * scale;
      } else if (isDrumming && state.isInFill) {
        rTargetX = tomX + 3 * scale;
        rBaseY = tomY;
        rLift = Math.abs(Math.cos(this.timeAcc * 24)) * 5.5 * scale;
      }
      const rTipX = rTargetX;
      const rTipY = rBaseY - 2 * scale - rLift;
      const rHandX = rTipX + (rTargetX < shX ? 5 : -4) * scale;
      const rHandY = rTipY - 3.5 * scale;
      const rArm = solveTwoBoneIK(shX + 3 * scale, shY + 2 * scale, rHandX, rHandY, 12.5 * scale, 12 * scale, -1);
      this.drawLimb(ctx, shX + 3 * scale, shY + 2 * scale, rArm.ex, rArm.ey, rArm.hx, rArm.hy, 2.5 * scale, '#ffffff');

      // Sag baget
      ctx.strokeStyle = rgba(this.warm, 0.95);
      ctx.lineWidth = 1.4 * scale;
      ctx.beginPath();
      ctx.moveTo(rArm.hx, rArm.hy);
      ctx.lineTo(rTipX, rTipY);
      ctx.stroke();

      // Sehpalar (ince metalik cizgiler)
      ctx.strokeStyle = 'rgba(180, 210, 240, 0.35)';
      ctx.lineWidth = 1.2 * scale;
      ctx.beginPath();
      ctx.moveTo(hatX, floorY);
      ctx.lineTo(hatX, hatY + 2 * scale);
      ctx.moveTo(snareX, floorY);
      ctx.lineTo(snareX, snareY + 4 * scale);
      ctx.moveTo(crashX, floorY);
      ctx.lineTo(crashX, crashY);
      ctx.stroke();

      // Ust Tom davulu
      ctx.fillStyle = '#0a0f18';
      ctx.strokeStyle = rgba(acc, 0.72);
      ctx.lineWidth = 1.4 * scale;
      ctx.beginPath();
      ctx.roundRect(tomX - 6.5 * scale, tomY, 13 * scale, 7.5 * scale, 2 * scale);
      ctx.fill();
      ctx.stroke();

      // Snare (Trampet) govdesi + vurusta parlama
      ctx.fillStyle = snareHit > 0.25 ? rgba(sec, 0.28 + snareHit * 0.4) : '#0b101a';
      ctx.strokeStyle = snareHit > 0.2 ? rgba(sec, 0.95) : rgba(acc, 0.8);
      ctx.lineWidth = (1.5 + snareHit * 1.0) * scale;
      ctx.beginPath();
      ctx.roundRect(snareX - 8 * scale, snareY, 16 * scale, 6.2 * scale, 2 * scale);
      ctx.fill();
      ctx.stroke();

      if (snareHit > 0.35 && !this.reducedMotion) {
        ctx.strokeStyle = rgba(sec, snareHit * 0.75);
        ctx.lineWidth = 1.2 * scale;
        ctx.beginPath();
        ctx.ellipse(snareX, snareY, (9 + (1 - snareHit) * 7) * scale, 3.2 * scale, 0, 0, Math.PI * 2);
        ctx.stroke();
      }

      // Bas Davul (Kick Drum) — on yuzeyi ve sok halkasi
      ctx.fillStyle = '#070a11';
      ctx.strokeStyle = rgba(acc, 0.85 + kickHit * 0.15);
      ctx.lineWidth = (2.0 + kickHit * 1.3) * scale;
      ctx.beginPath();
      ctx.arc(kickCx, kickCy, kickR, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();

      // Ic rezonans halkasi
      ctx.strokeStyle = kickHit > 0.15 ? rgba(sec, 0.45 + kickHit * 0.55) : rgba(acc, 0.32);
      ctx.lineWidth = 1.2 * scale;
      ctx.beginPath();
      ctx.arc(kickCx, kickCy, kickR * 0.52, 0, Math.PI * 2);
      ctx.stroke();

      if (kickHit > 0.3 && !this.reducedMotion) {
        ctx.strokeStyle = rgba(acc, kickHit * 0.65);
        ctx.lineWidth = 1.3 * scale;
        ctx.beginPath();
        ctx.arc(kickCx, kickCy, kickR + (1 - kickHit) * 9 * scale, 0, Math.PI * 2);
        ctx.stroke();
      }

      // Hi-Hat cift zil
      ctx.strokeStyle = hatHit > 0.2 ? rgba(this.warm, 0.98) : 'rgba(235, 210, 145, 0.75)';
      ctx.lineWidth = (1.6 + hatHit * 0.8) * scale;
      const hatGap = (1.2 - Math.min(1, hatHit) * 0.9) * scale;
      ctx.beginPath();
      ctx.moveTo(hatX - 7.5 * scale, hatY - hatGap);
      ctx.lineTo(hatX + 7.5 * scale, hatY - hatGap);
      ctx.moveTo(hatX - 7.5 * scale, hatY + hatGap);
      ctx.lineTo(hatX + 7.5 * scale, hatY + hatGap);
      ctx.stroke();

      // Crash Zili (egimli ve vuruldugunda acisal salinim yapan zil)
      const tilt = -0.18 + (this.reducedMotion ? 0 : Math.sin(this.cymbalPhase) * crashHit * 0.36);
      ctx.save();
      ctx.translate(crashX, crashY);
      ctx.rotate(tilt);
      ctx.strokeStyle = crashHit > 0.15 ? rgba(this.warm, 1) : 'rgba(240, 205, 130, 0.82)';
      ctx.lineWidth = (1.8 + crashHit * 1.1) * scale;
      ctx.beginPath();
      ctx.moveTo(-9.5 * scale, 0);
      ctx.quadraticCurveTo(0, -2.4 * scale, 9.5 * scale, 0);
      ctx.stroke();
      if (crashHit > 0.25 && !this.reducedMotion) {
        ctx.strokeStyle = rgba(this.warm, crashHit * 0.55);
        ctx.lineWidth = 1.0 * scale;
        ctx.beginPath();
        ctx.ellipse(0, 0, (11 + (1 - crashHit) * 6) * scale, 3.2 * scale, 0, 0, Math.PI * 2);
        ctx.stroke();
      }
      ctx.restore();
    }

    /**
     * ELEKTRO GITARIST / AKUSTIK GITARIST / BAS GITARIST
     * role: 'electric' | 'acoustic' | 'bass'
     */
    drawStringPlayer(ctx, cx, floorY, scale, state, role) {
      const playing = state.playing;
      const isBass = role === 'bass';
      const isAcoustic = role === 'acoustic';
      const acc = isBass ? this.secondary : this.accent;

      const hit = isBass ? state.bassImpact : state.guitarImpact;
      const prep = isBass ? state.bassPrep : state.guitarPrep;
      const instAct = isBass ? (state.bassActivity || 0) : (state.guitarActivity || 0);
      const isStrumming = playing && (instAct >= 0.18 || hit > 0.05 || prep > 0.05);
      const isSolo = !isBass && isStrumming && state.isSolo;
      const isHighSection = isStrumming && (state.section === 'chorus' || state.section === 'drop' || isSolo);

      const bounce = isStrumming && !this.reducedMotion
        ? Math.abs(Math.sin(state.beatPhase * Math.PI)) * (0.7 + state.energy * 1.1) * Math.min(1, instAct + 0.2) * scale
        : 0;

      const stanceHalf = (isHighSection ? 9.5 : 8.2) * scale;
      const hipX = cx + (isStrumming && !this.reducedMotion ? Math.sin(state.barPhase * Math.PI * 2) * 0.6 * scale : 0);
      const hipY = floorY - 25 * scale + bounce * 0.55;

      // Solo sirasinda geriye hafif yaslanip gitari yukari dikme pozu
      const torsoLean = isSolo ? -2.5 * scale : (isHighSection ? 1.4 * scale : 0.6 * scale);
      const shX = hipX + torsoLean;
      const shY = hipY - 21 * scale + bounce * 0.3;

      // Bacaklar (diz kirilmali rock durusu)
      const lKneeX = hipX - stanceHalf * 0.72;
      const lKneeY = floorY - 12.5 * scale + bounce * 0.25;
      const rKneeX = hipX + stanceHalf * 0.78;
      const rKneeY = floorY - 12.5 * scale + bounce * 0.25;
      this.drawLimb(ctx, hipX - 2 * scale, hipY, lKneeX, lKneeY, cx - stanceHalf, floorY - 1 * scale, 2.9 * scale, rgba(acc, 0.82));
      this.drawLimb(ctx, hipX + 2 * scale, hipY, rKneeX, rKneeY, cx + stanceHalf, floorY - 1 * scale, 2.9 * scale, rgba(acc, 0.82));

      // Govde
      ctx.strokeStyle = '#edf7ff';
      ctx.lineWidth = 4.0 * scale;
      ctx.lineCap = 'round';
      ctx.beginPath();
      ctx.moveTo(hipX, hipY);
      ctx.lineTo(shX, shY);
      ctx.stroke();

      // Bas (yalnizca gercek vuruslarda hafif kafa sallama)
      const headDrop = isStrumming && !this.reducedMotion ? hit * 1.5 * scale : 0;
      const headX = shX + (isSolo ? -1.2 * scale : headDrop * 0.35);
      const headY = shY - 7.8 * scale + headDrop * 0.65;

      ctx.fillStyle = '#070b12';
      ctx.strokeStyle = rgba(acc, 0.98);
      ctx.lineWidth = 1.9 * scale;
      ctx.beginPath();
      ctx.arc(headX, headY, 5.2 * scale, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();

      // --- GITAR / BAS GOVDESI VE SAP KONUMU ---
      const neckAngle = isSolo ? -0.62 : isBass ? -0.34 : -0.42; // Yukari dogru sap acisi (radyan)
      const bodyX = hipX - 3.5 * scale;
      const bodyY = hipY - 3.5 * scale;
      const neckLen = (isBass ? 26 : 22) * scale;

      ctx.save();
      ctx.translate(bodyX, bodyY);
      ctx.rotate(neckAngle);

      if (isAcoustic) {
        // Akustik gitar sekiz-sekilli klasik govde + ses deligi
        ctx.fillStyle = '#0c111b';
        ctx.strokeStyle = rgba(this.warm, 0.92);
        ctx.lineWidth = 1.7 * scale;
        ctx.beginPath();
        ctx.ellipse(-4 * scale, 0, 7.5 * scale, 5.8 * scale, 0, 0, Math.PI * 2);
        ctx.ellipse(3.5 * scale, 0, 5.5 * scale, 4.4 * scale, 0, 0, Math.PI * 2);
        ctx.fill();
        ctx.stroke();

        ctx.strokeStyle = rgba(acc, 0.7);
        ctx.lineWidth = 1.1 * scale;
        ctx.beginPath();
        ctx.arc(1.5 * scale, 0, 2.2 * scale, 0, Math.PI * 2);
        ctx.stroke();
      } else if (isBass) {
        // Bas gitar: asimetrik modern konturlu govde
        ctx.fillStyle = '#090d16';
        ctx.strokeStyle = rgba(acc, 0.92);
        ctx.lineWidth = 1.7 * scale;
        ctx.beginPath();
        ctx.moveTo(-10 * scale, -4.5 * scale);
        ctx.quadraticCurveTo(2 * scale, -6.5 * scale, 7 * scale, -2.5 * scale);
        ctx.lineTo(6 * scale, 2.5 * scale);
        ctx.quadraticCurveTo(-1 * scale, 6 * scale, -9.5 * scale, 4 * scale);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
      } else {
        // Elektro Gitar: ikonik keskin boynuzlu Strat/Superstrat neon govde
        ctx.fillStyle = hit > 0.25 ? rgba(acc, 0.22 + hit * 0.25) : '#080c15';
        ctx.strokeStyle = hit > 0.2 ? '#ffffff' : rgba(acc, 0.96);
        ctx.lineWidth = (1.7 + hit * 0.7) * scale;
        ctx.beginPath();
        ctx.moveTo(-10.5 * scale, -4.8 * scale);
        ctx.lineTo(-2 * scale, -5.6 * scale);
        ctx.lineTo(7.5 * scale, -4.2 * scale); // ust boynuz
        ctx.lineTo(3.8 * scale, -1.2 * scale);
        ctx.lineTo(6.5 * scale, 3.6 * scale);  // alt boynuz
        ctx.lineTo(-2.5 * scale, 5.2 * scale);
        ctx.lineTo(-10 * scale, 3.8 * scale);
        ctx.closePath();
        ctx.fill();
        ctx.stroke();
      }

      // Gitar Sapi (Neck) + Headstock
      const localNeckLen = isBass ? 26 * scale : 22 * scale;
      ctx.strokeStyle = '#ddeeff';
      ctx.lineWidth = 2.1 * scale;
      ctx.beginPath();
      ctx.moveTo(3 * scale, 0);
      ctx.lineTo(localNeckLen, 0);
      ctx.stroke();

      // Burguluk (Headstock)
      ctx.strokeStyle = rgba(acc, 0.95);
      ctx.lineWidth = 2.4 * scale;
      ctx.beginPath();
      ctx.moveTo(localNeckLen, 0);
      ctx.lineTo(localNeckLen + 3.8 * scale, -1.2 * scale);
      ctx.stroke();

      // Pena vurusu sirasinda tel titresim dalgasi
      if (hit > 0.2 && !this.reducedMotion) {
        const vib = Math.sin(this.timeAcc * 55) * hit * 1.4 * scale;
        ctx.strokeStyle = rgba(this.warm, hit * 0.9);
        ctx.lineWidth = 1.0 * scale;
        ctx.beginPath();
        ctx.moveTo(-4 * scale, 0);
        ctx.quadraticCurveTo(localNeckLen * 0.45, vib, localNeckLen, 0);
        ctx.stroke();
      }
      ctx.restore();

      // --- SOL KOL (SAP / PERDE ELI — yalnizca tel vurusu varken perde degistirir) ---
      const fretRatio = isBass ? 0.35 + (state.fretPos * 0.45) : 0.25 + (state.fretPos * 0.62);
      const along = isSolo ? 0.35 + Math.sin(this.timeAcc * 6) * 0.08 : (1 - fretRatio * 0.65);
      const fretHandX = bodyX + Math.cos(neckAngle) * (neckLen * Math.max(0.28, Math.min(0.92, along)));
      const fretHandY = bodyY + Math.sin(neckAngle) * (neckLen * Math.max(0.28, Math.min(0.92, along))) + 1.2 * scale;
      const fretArm = solveTwoBoneIK(shX + 2 * scale, shY + 2.5 * scale, fretHandX, fretHandY, 12.5 * scale, 12 * scale, 1);
      this.drawLimb(ctx, shX + 2 * scale, shY + 2.5 * scale, fretArm.ex, fretArm.ey, fretArm.hx, fretArm.hy, 2.3 * scale, rgba(acc, 0.9));

      // --- SAG KOL (PENA / STRUMMING ELI — gitar/bas yoksa sabit dinlenir!) ---
      const strokeSign = state.guitarStrokeDir || 1;
      const strumOffset = isStrumming
        ? (-prep * 2.6 + hit * 3.0 * strokeSign) * scale
        : 0;
      const pickHandX = bodyX - 2.5 * scale + strumOffset * 0.25;
      const pickHandY = bodyY - 1.0 * scale + strumOffset;
      const pickArm = solveTwoBoneIK(shX - 3 * scale, shY + 2.5 * scale, pickHandX, pickHandY, 12 * scale, 11.5 * scale, -1);
      this.drawLimb(ctx, shX - 3 * scale, shY + 2.5 * scale, pickArm.ex, pickArm.ey, pickArm.hx, pickArm.hy, 2.5 * scale, '#ffffff');

      // Pena vurus kivilcim halkasi
      if (isStrumming && hit > 0.42 && !this.reducedMotion) {
        ctx.strokeStyle = rgba(isBass ? acc : this.warm, hit * 0.75);
        ctx.lineWidth = 1.2 * scale;
        ctx.beginPath();
        ctx.arc(bodyX - 2 * scale, bodyY, (4.5 + (1 - hit) * 6) * scale, 0, Math.PI * 2);
        ctx.stroke();
      }
    }

    /**
     * DJ / SYNTH PERFORMANSCISI (Cift Pikap + Isikli Pad Matrisi)
     */
    drawDjPerformer(ctx, cx, floorY, scale, state) {
      const playing = state.playing;
      const acc = this.accent;
      const sec = this.secondary;
      const isDjActive = playing && (state.energy >= 0.12 || state.kickImpact > 0.05 || state.snareImpact > 0.05);
      const bounce = isDjActive && !this.reducedMotion
        ? Math.abs(Math.sin(state.beatPhase * Math.PI)) * (0.6 + state.energy * 1.0) * scale
        : 0;

      const deskY = floorY - 22 * scale;
      const shX = cx;
      const shY = deskY - 19 * scale + bounce * 0.5;

      // Govde (kabin arkasinda)
      ctx.strokeStyle = '#eaf6ff';
      ctx.lineWidth = 4.0 * scale;
      ctx.beginPath();
      ctx.moveTo(cx, deskY + 2 * scale);
      ctx.lineTo(shX, shY);
      ctx.stroke();

      // Bas + Kulaklik kemeri
      const headY = shY - 7.5 * scale + (isDjActive ? state.kickImpact * 1.2 * scale : 0);
      ctx.fillStyle = '#070b12';
      ctx.strokeStyle = rgba(acc, 0.98);
      ctx.lineWidth = 1.9 * scale;
      ctx.beginPath();
      ctx.arc(shX, headY, 5.3 * scale, 0, Math.PI * 2);
      ctx.fill();
      ctx.stroke();

      // DJ Kulakligi
      ctx.strokeStyle = rgba(sec, 0.95);
      ctx.lineWidth = 2.0 * scale;
      ctx.beginPath();
      ctx.arc(shX, headY - 0.5 * scale, 6.4 * scale, Math.PI * 1.1, Math.PI * 1.9);
      ctx.stroke();

      // Kollar: Yalnizca gercek vuruslarda pikap ve pad uzerinde kontrollu hareket eder
      const leftDeckX = cx - 12 * scale;
      const rightDeckX = cx + 12 * scale;

      const lHandX = leftDeckX + (isDjActive ? state.hatImpact * 1.5 * scale : 0);
      const lHandY = deskY - 2.5 * scale + (isDjActive ? (-state.snarePrep * 1.8 + state.snareImpact * 1.4) * scale : 0);
      const lArm = solveTwoBoneIK(shX - 4 * scale, shY + 2 * scale, lHandX, lHandY, 12.5 * scale, 12 * scale, -1);
      this.drawLimb(ctx, shX - 4 * scale, shY + 2 * scale, lArm.ex, lArm.ey, lArm.hx, lArm.hy, 2.4 * scale, rgba(acc, 0.92));

      const rHandX = rightDeckX - 2 * scale;
      const rHandY = deskY - 2.5 * scale + (isDjActive ? (-state.kickPrep * 2.0 + state.kickImpact * 1.5) * scale : 0);
      const rArm = solveTwoBoneIK(shX + 4 * scale, shY + 2 * scale, rHandX, rHandY, 12.5 * scale, 12 * scale, 1);
      this.drawLimb(ctx, shX + 4 * scale, shY + 2 * scale, rArm.ex, rArm.ey, rArm.hx, rArm.hy, 2.5 * scale, '#ffffff');

      // DJ Kabini (On yuzeyinde 8-pedli neon matris + ustte donen pikap diskleri)
      ctx.fillStyle = 'rgba(8, 12, 20, 0.95)';
      ctx.strokeStyle = rgba(acc, 0.85 + state.kickImpact * 0.15);
      ctx.lineWidth = 1.6 * scale;
      ctx.beginPath();
      ctx.roundRect(cx - 22 * scale, deskY, 44 * scale, 21 * scale, 3 * scale);
      ctx.fill();
      ctx.stroke();

      // Ustte 2 adet pikap plak (platter) cizgisi
      ctx.strokeStyle = rgba(sec, 0.9);
      ctx.lineWidth = 1.6 * scale;
      ctx.beginPath();
      ctx.moveTo(leftDeckX - 6 * scale, deskY - 1.5 * scale);
      ctx.lineTo(leftDeckX + 6 * scale, deskY - 1.5 * scale);
      ctx.moveTo(rightDeckX - 6 * scale, deskY - 1.5 * scale);
      ctx.lineTo(rightDeckX + 6 * scale, deskY - 1.5 * scale);
      ctx.stroke();

      // On yuzdeki 2x4 Drum Pad ısıklari (ritimle yanip soner)
      const padW = 6.2 * scale;
      const padH = 4.5 * scale;
      const startX = cx - 15.5 * scale;
      const startY = deskY + 4.8 * scale;
      for (let r = 0; r < 2; r++) {
        for (let c = 0; c < 4; c++) {
          const idx = r * 4 + c;
          let lit = 0.18;
          if (idx === 0 || idx === 4) lit += state.kickImpact * 0.82;
          else if (idx === 1 || idx === 5) lit += state.snareImpact * 0.82;
          else if (idx === 2 || idx === 6) lit += state.hatImpact * 0.82;
          else lit += state.guitarImpact * 0.82;

          ctx.fillStyle = idx % 2 === 0 ? rgba(acc, Math.min(1, lit)) : rgba(sec, Math.min(1, lit));
          ctx.fillRect(startX + c * (padW + 2.2 * scale), startY + r * (padH + 2.4 * scale), padW, padH);
        }
      }
    }

    /**
     * Sahne isiklari, perspektif zemini ve konser seyircisi
     */
    drawStageBackdrop(ctx, w, h, floorY, state, expanded) {
      const acc = this.accent;
      const sec = this.secondary;
      const pulse = state.playing ? state.kickImpact * 0.35 + state.snareImpact * 0.2 + state.energy * 0.2 : 0.08;

      // Arka plan radyal sahne atmosferi
      const bgGrad = ctx.createRadialGradient(w * 0.5, floorY, 4, w * 0.5, floorY * 0.6, w * 0.72);
      bgGrad.addColorStop(0, rgba(acc, 0.14 + pulse * 0.2));
      bgGrad.addColorStop(0.55, rgba(sec, 0.05 + pulse * 0.08));
      bgGrad.addColorStop(1, 'rgba(4, 7, 13, 0)');
      ctx.fillStyle = bgGrad;
      ctx.fillRect(0, 0, w, h);

      // Ust spot isik konileri (sakin ve yumusak atmosferik aydinlatma)
      const beamCount = expanded ? 3 : 2;
      for (let i = 0; i < beamCount; i++) {
        const bx = w * ((i + 1) / (beamCount + 1));
        const sway = !this.reducedMotion && state.playing && state.energy > 0.25
          ? Math.sin(this.timeAcc * 0.85 + i * 2.1) * (expanded ? 6 : 2)
          : 0;
        const col = i % 2 === 0 ? acc : sec;
        const alpha = (expanded ? 0.09 : 0.06) + pulse * (expanded ? 0.14 : 0.08);
        const beamGrad = ctx.createLinearGradient(bx, 0, bx + sway, floorY);
        beamGrad.addColorStop(0, rgba(col, alpha * 1.4));
        beamGrad.addColorStop(1, rgba(col, 0));

        ctx.fillStyle = beamGrad;
        ctx.beginPath();
        ctx.moveTo(bx - (expanded ? 6 : 3), 0);
        ctx.lineTo(bx + (expanded ? 6 : 3), 0);
        ctx.lineTo(bx + sway + (expanded ? 54 : 22), floorY);
        ctx.lineTo(bx + sway - (expanded ? 54 : 22), floorY);
        ctx.closePath();
        ctx.fill();
      }

      // Solo bolumunde gitarist ustune parlak odak spotu
      if (state.isSolo && state.playing && (state.guitarActivity || 0) >= 0.18) {
        const soloX = expanded ? w * 0.76 : w * 0.28;
        const soloGrad = ctx.createLinearGradient(soloX, 0, soloX, floorY);
        soloGrad.addColorStop(0, rgba(this.warm, 0.32));
        soloGrad.addColorStop(1, rgba(this.warm, 0.04));
        ctx.fillStyle = soloGrad;
        ctx.beginPath();
        ctx.moveTo(soloX - 8, 0);
        ctx.lineTo(soloX + 8, 0);
        ctx.lineTo(soloX + 38, floorY);
        ctx.lineTo(soloX - 38, floorY);
        ctx.closePath();
        ctx.fill();
      }

      // Sahne zemin cizgisi + neon parlama
      ctx.strokeStyle = rgba(acc, 0.38 + state.kickImpact * 0.35);
      ctx.lineWidth = expanded ? 1.6 : 1.1;
      ctx.beginPath();
      ctx.moveTo(4, floorY);
      ctx.lineTo(w - 4, floorY);
      ctx.stroke();

      if (expanded) {
        // Perspektif zemin izgarasi
        ctx.strokeStyle = rgba(acc, 0.12 + pulse * 0.08);
        ctx.lineWidth = 1;
        for (let i = -3; i <= 3; i++) {
          const topX = w * 0.5 + i * 38;
          const botX = w * 0.5 + i * 68;
          ctx.beginPath();
          ctx.moveTo(topX, floorY);
          ctx.lineTo(botX, h);
          ctx.stroke();
        }
      }
    }

    drawCrowdOverlay(ctx, w, h, state) {
      if (this.reducedMotion) return;
      const jumpBase = state.playing && (state.drumsActivity || 0) >= 0.2 ? state.kickImpact * 2.2 : 0;

      ctx.fillStyle = 'rgba(3, 5, 10, 0.92)';
      const heads = 11;
      for (let i = 0; i < heads; i++) {
        const cx = (w / heads) * (i + 0.5);
        const jump = jumpBase * (0.65 + (i % 3) * 0.15);
        const headY = h - 7 - jump;

        // Omuz silueti
        ctx.beginPath();
        ctx.ellipse(cx, h + 4 - jump * 0.5, 15, 12, 0, Math.PI, 0);
        ctx.fill();

        // Bas silueti
        ctx.beginPath();
        ctx.arc(cx, headY, 5.8, 0, Math.PI * 2);
        ctx.fill();
      }
    }

    /**
     * Ana kare cizim girisi.
     * @param {CanvasRenderingContext2D} ctx
     * @param {number} width Mantiksal CSS piksel genisligi
     * @param {number} height Mantiksal CSS piksel yuksekligi
     * @param {object} state BeatStageEngine durumu
     * @param {number} dtSec
     * @param {boolean} expanded Genisletilmis konser sahnesi mi?
     */
    render(ctx, width, height, state, dtSec, expanded) {
      if (!ctx || width <= 0 || height <= 0) return;

      this.colorTick++;
      if (this.colorTick === 1 || this.colorTick % 45 === 0) {
        this.refreshThemeColors();
      }

      this.timeAcc += dtSec;
      if (state.playing) {
        this.cymbalPhase += dtSec * 26;
        this.platterAngle += dtSec * 4.5;
      }

      ctx.clearRect(0, 0, width, height);

      const genre = this.resolveActiveGenre(state);
      const floorY = expanded ? height - 24 : height - 4;
      this.drawStageBackdrop(ctx, width, height, floorY, state, expanded);

      if (!expanded) {
        // --- KOMPAKT ALT BAR SAHNESI (2 kisilik net ve okunakli kadro) ---
        const sc = Math.min(width / 152, height / 52) * 0.78;
        if (genre === 'electronic' || genre === 'hiphop') {
          this.drawDjPerformer(ctx, width * 0.30, floorY, sc * 0.95, state);
          this.drawDrummer(ctx, width * 0.73, floorY, sc * 0.94, state, false);
        } else if (genre === 'acoustic') {
          this.drawStringPlayer(ctx, width * 0.30, floorY, sc * 0.96, state, 'acoustic');
          this.drawDrummer(ctx, width * 0.74, floorY, sc * 0.96, state, true);
        } else {
          // Rock / Varsayilan: Solda Elektro Gitarist, Sagda Tam Davulcu
          this.drawStringPlayer(ctx, width * 0.29, floorY, sc * 0.96, state, 'electric');
          this.drawDrummer(ctx, width * 0.73, floorY, sc * 0.94, state, false);
        }
      } else {
        // --- GENISLETILMIS KONSER SAHNESI (3 kisilik tam grup + seyirci) ---
        const sc = Math.min(width / 400, height / 216) * 2.15;
        if (genre === 'electronic') {
          this.drawStringPlayer(ctx, width * 0.20, floorY - 2, sc * 0.88, state, 'bass');
          this.drawDrummer(ctx, width * 0.50, floorY - 6, sc * 0.92, state, false);
          this.drawDjPerformer(ctx, width * 0.80, floorY, sc * 0.95, state);
        } else if (genre === 'hiphop') {
          this.drawStringPlayer(ctx, width * 0.21, floorY - 2, sc * 0.90, state, 'bass');
          this.drawDrummer(ctx, width * 0.51, floorY - 5, sc * 0.92, state, false);
          this.drawDjPerformer(ctx, width * 0.80, floorY, sc * 0.95, state);
        } else if (genre === 'acoustic') {
          this.drawStringPlayer(ctx, width * 0.21, floorY - 2, sc * 0.90, state, 'bass');
          this.drawDrummer(ctx, width * 0.50, floorY - 4, sc * 0.95, state, true);
          this.drawStringPlayer(ctx, width * 0.78, floorY, sc * 0.96, state, 'acoustic');
        } else {
          // Rock / Metal: Bas Gitarist (Sol) + Tam Davul Seti (Orta Arka) + Lead Elektro Gitarist (Sag On)
          this.drawStringPlayer(ctx, width * 0.20, floorY - 2, sc * 0.90, state, 'bass');
          this.drawDrummer(ctx, width * 0.50, floorY - 6, sc * 0.94, state, false);
          this.drawStringPlayer(ctx, width * 0.78, floorY + 1, sc * 0.98, state, 'electric');
        }

        this.drawCrowdOverlay(ctx, width, height, state);
      }
    }
  }

  window.__NeptuneBeatStageRenderer = BeatStageRenderer;
})();
