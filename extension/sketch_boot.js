(() => {
  // Sketch Reveal (Canny-style Chroma+Luma edge extraction + 8-seed bloom) + Starfield Boot HUD for Chrome
  let revealRaf = 0;
  let revealCleanup = null;
  let bootTimers = [];
  let bootClockTimer = null;
  let bootHexTimer = null;
  let bootKeyHandler = null;
  let bootAudio = null;

  function clearReveal() {
    if (revealRaf) {
      cancelAnimationFrame(revealRaf);
      revealRaf = 0;
    }
    if (typeof revealCleanup === 'function') {
      try { revealCleanup(); } catch {}
      revealCleanup = null;
    }
    document.body.classList.remove('hydro-revealing');
  }

  function parseObjPosRatio(posStr) {
    const parts = String(posStr || '50% 50%').trim().split(/\s+/);
    const mapTok = (tok, def) => {
      if (!tok) return def;
      if (tok === 'left' || tok === 'top') return 0;
      if (tok === 'center') return 0.5;
      if (tok === 'right' || tok === 'bottom') return 1;
      if (tok.endsWith('%')) {
        const v = parseFloat(tok);
        return Number.isFinite(v) ? Math.max(0, Math.min(1, v / 100)) : def;
      }
      return def;
    };
    return [mapTok(parts[0], 0.5), mapTok(parts[1] || parts[0], 0.5)];
  }

  function simplifyChainRDPFlat(ptsX, ptsY, count, epsSq) {
    if (count <= 3) {
      const out = new Float32Array(count * 2);
      for (let i = 0; i < count; i++) {
        out[i * 2] = ptsX[i];
        out[i * 2 + 1] = ptsY[i];
      }
      return out;
    }
    const keep = new Uint8Array(count);
    keep[0] = 1;
    keep[count - 1] = 1;
    const stack = [[0, count - 1]];
    while (stack.length > 0) {
      const [s, e] = stack.pop();
      if (e - s <= 1) continue;
      const ax = ptsX[s], ay = ptsY[s];
      const dx = ptsX[e] - ax, dy = ptsY[e] - ay;
      const lenSq = dx * dx + dy * dy;
      let maxD = 0, maxI = -1;
      for (let i = s + 1; i < e; i++) {
        const px = ptsX[i] - ax, py = ptsY[i] - ay;
        let dSq;
        if (lenSq < 1e-9) dSq = px * px + py * py;
        else {
          const t = Math.max(0, Math.min(1, (px * dx + py * dy) / lenSq));
          const cx = px - t * dx, cy = py - t * dy;
          dSq = cx * cx + cy * cy;
        }
        if (dSq > maxD) { maxD = dSq; maxI = i; }
      }
      if (maxD > epsSq && maxI > s) {
        keep[maxI] = 1;
        stack.push([s, maxI], [maxI, e]);
      }
    }
    let kept = 0;
    for (let i = 0; i < count; i++) if (keep[i]) kept++;
    const out = new Float32Array(kept * 2);
    let k = 0;
    for (let i = 0; i < count; i++) {
      if (keep[i]) { out[k++] = ptsX[i]; out[k++] = ptsY[i]; }
    }
    return out;
  }

  function extractStrokesJS(mediaEl, targetW = 1280, targetH = 800, objPosStr = '50% 50%', maxStrokes = 1150) {
    const strokes = [];
    try {
      const srcW = mediaEl && (mediaEl.videoWidth || mediaEl.naturalWidth || 0);
      const srcH = mediaEl && (mediaEl.videoHeight || mediaEl.naturalHeight || 0);
      if (srcW > 0 && srcH > 0) {
        const viewAspect = Math.max(0.4, Math.min(3.5, targetW / Math.max(1, targetH)));
        const w = 820;
        const h = Math.max(220, Math.round(w / viewAspect));
        const off = document.createElement('canvas');
        off.width = w;
        off.height = h;
        const octx = off.getContext('2d', { willReadFrequently: true });
        if (octx) {
          const [rx, ry] = parseObjPosRatio(objPosStr);
          const srcAspect = srcW / srcH;
          let sx = 0, sy = 0, sw = srcW, sh = srcH;
          if (srcAspect > viewAspect) {
            sw = srcH * viewAspect;
            sx = Math.max(0, (srcW - sw) * rx);
          } else if (srcAspect < viewAspect) {
            sh = srcW / viewAspect;
            sy = Math.max(0, (srcH - sh) * ry);
          }
          octx.imageSmoothingEnabled = true;
          octx.imageSmoothingQuality = 'medium';
          octx.drawImage(mediaEl, sx, sy, sw, sh, 0, 0, w, h);

          const data = octx.getImageData(0, 0, w, h).data;
          off.width = 0;
          off.height = 0;
          const totalPx = w * h;
          const mag = new Uint16Array(totalPx);
          const dirBin = new Uint8Array(totalPx);
          let maxMag = 8;
          const rowBytes = w * 4;
          for (let y = 2; y < h - 2; y++) {
            const row = y * w;
            const rTop = (y - 1) * rowBytes, rMid = y * rowBytes, rBot = (y + 1) * rowBytes;
            let p0 = rTop + 4, p1 = rMid + 4, p2 = rBot + 4;
            let sR0 = data[p0] + 2 * data[p1] + data[p2], dR0 = data[p2] - data[p0];
            let sG0 = data[p0 + 1] + 2 * data[p1 + 1] + data[p2 + 1], dG0 = data[p2 + 1] - data[p0 + 1];
            let sB0 = data[p0 + 2] + 2 * data[p1 + 2] + data[p2 + 2], dB0 = data[p2 + 2] - data[p0 + 2];
            p0 += 4; p1 += 4; p2 += 4;
            let sR1 = data[p0] + 2 * data[p1] + data[p2], dR1 = data[p2] - data[p0];
            let sG1 = data[p0 + 1] + 2 * data[p1 + 1] + data[p2 + 1], dG1 = data[p2 + 1] - data[p0 + 1];
            let sB1 = data[p0 + 2] + 2 * data[p1 + 2] + data[p2 + 2], dB1 = data[p2 + 2] - data[p0 + 2];

            for (let x = 2; x < w - 2; x++) {
              const rxPos = (x + 1) * 4;
              const q0 = rTop + rxPos, q1 = rMid + rxPos, q2 = rBot + rxPos;
              const sR2 = data[q0] + 2 * data[q1] + data[q2], dR2 = data[q2] - data[q0];
              const sG2 = data[q0 + 1] + 2 * data[q1 + 1] + data[q2 + 1], dG2 = data[q2 + 1] - data[q0 + 1];
              const sB2 = data[q0 + 2] + 2 * data[q1 + 2] + data[q2 + 2], dB2 = data[q2 + 2] - data[q0 + 2];
              const gxR = sR2 - sR0, gyR = dR0 + 2 * dR1 + dR2;
              const gxG = sG2 - sG0, gyG = dG0 + 2 * dG1 + dG2;
              const gxB = sB2 - sB0, gyB = dB0 + 2 * dB1 + dB2;
              sR0 = sR1; sR1 = sR2; dR0 = dR1; dR1 = dR2;
              sG0 = sG1; sG1 = sG2; dG0 = dG1; dG1 = dG2;
              sB0 = sB1; sB1 = sB2; dB0 = dB1; dB1 = dB2;

              const gxL = 0.299 * gxR + 0.587 * gxG + 0.114 * gxB;
              const gyL = 0.299 * gyR + 0.587 * gyG + 0.114 * gyB;
              const gx1 = gxR - gxG, gy1 = gyR - gyG;
              const gx2 = 0.5 * (gxR + gxG) - gxB, gy2 = 0.5 * (gyR + gyG) - gyB;
              const lSq = gxL * gxL + gyL * gyL, c1Sq = gx1 * gx1 + gy1 * gy1, c2Sq = gx2 * gx2 + gy2 * gy2;
              const m = Math.sqrt(lSq + 0.90 * (c1Sq + c2Sq));
              const mScaled = m > 8191 ? 65535 : Math.round(m * 8);
              const idx = row + x;
              mag[idx] = mScaled;
              if (mScaled > maxMag) maxMag = mScaled;

              let gx = gxL, gy = gyL;
              if (0.90 * c1Sq > lSq && c1Sq >= c2Sq) { gx = gx1; gy = gy1; }
              else if (0.90 * c2Sq > lSq && c2Sq > c1Sq) { gx = gx2; gy = gy2; }
              const ax = Math.abs(gx), ay = Math.abs(gy);
              dirBin[idx] = ax > ay * 2.414 ? 0 : (ay > ax * 2.414 ? 2 : ((gx * gy >= 0) ? 1 : 3));
            }
          }

          const nms = new Uint16Array(totalPx);
          const bins = new Int32Array(128);
          const GRID_X = 8, GRID_Y = 5;
          const tileMax = new Uint16Array(GRID_X * GRID_Y);
          let nmsCount = 0;
          const margin = 3;
          const noiseFloor = 7 * 8;
          for (let y = margin; y < h - margin; y++) {
            const row = y * w;
            const ty = Math.min(GRID_Y - 1, Math.floor((y * GRID_Y) / h));
            for (let x = margin; x < w - margin; x++) {
              const i = row + x;
              const m = mag[i];
              if (m < noiseFloor) continue;
              const d = dirBin[i];
              let m1 = 0, m2 = 0;
              if (d === 0) { m1 = mag[i - 1]; m2 = mag[i + 1]; }
              else if (d === 2) { m1 = mag[i - w]; m2 = mag[i + w]; }
              else if (d === 1) { m1 = mag[i - w - 1]; m2 = mag[i + w + 1]; }
              else { m1 = mag[i - w + 1]; m2 = mag[i + w - 1]; }
              if (m >= m1 && m >= m2) {
                nms[i] = m;
                bins[Math.min(127, Math.floor((m / maxMag) * 127))]++;
                nmsCount++;
                const tIdx = ty * GRID_X + Math.min(GRID_X - 1, Math.floor((x * GRID_X) / w));
                if (m > tileMax[tIdx]) tileMax[tIdx] = m;
              }
            }
          }

          let targetEdges = Math.max(120, Math.floor(nmsCount * 0.16));
          let hiBin = 22;
          for (let b = 127; b >= 1; b--) {
            targetEdges -= bins[b];
            if (targetEdges <= 0) { hiBin = b; break; }
          }
          const hiThresh = Math.max(20 * 8, (hiBin / 127) * maxMag);
          const loThresh = Math.max(10 * 8, hiThresh * 0.34);

          const tileSeed = new Uint16Array(GRID_X * GRID_Y);
          const tileFollow = new Uint16Array(GRID_X * GRID_Y);
          for (let ty = 0; ty < GRID_Y; ty++) {
            for (let tx = 0; tx < GRID_X; tx++) {
              const tIdx = ty * GRID_X + tx;
              const nx = (tx + 0.5) / GRID_X, ny = (ty + 0.5) / GRID_Y;
              const inFocal = nx >= 0.25 && nx <= 0.75 && ny >= 0.20 && ny <= 0.78;
              const tmax = tileMax[tIdx];
              const minFloor = inFocal ? 22 * 8 : 26 * 8;
              const adaptCap = inFocal ? hiThresh * 0.30 : hiThresh * 0.34;
              const seed = tmax < minFloor ? 65535 : Math.max(minFloor, Math.min(adaptCap, tmax * 0.20));
              tileSeed[tIdx] = Math.round(seed);
              tileFollow[tIdx] = Math.max(7 * 8, Math.round(seed * 0.42));
            }
          }

          const visited = dirBin;
          visited.fill(0);
          const dirs = [[-1, -1], [0, -1], [1, -1], [1, 0], [1, 1], [0, 1], [-1, 1], [-1, 0]];
          const candidates = [];
          const MAX_HALF = 130;
          const fwdX = new Int16Array(MAX_HALF), fwdY = new Int16Array(MAX_HALF);
          const revX = new Int16Array(MAX_HALF), revY = new Int16Array(MAX_HALF);
          const chainX = new Float32Array(MAX_HALF * 2 + 2), chainY = new Float32Array(MAX_HALF * 2 + 2);
          const smX = new Float32Array(MAX_HALF * 2 + 2), smY = new Float32Array(MAX_HALF * 2 + 2);

          function traceHalf(startX, startY, initDx, initDy, minEdge, outX, outY) {
            let cx = startX, cy = startY, tanX = initDx, tanY = initDy, steps = 0, energy = 0;
            while (steps < MAX_HALF) {
              let bestX = -1, bestY = -1, bestScore = -1;
              const tanLen = (tanX === 0 && tanY === 0) ? 0 : Math.hypot(tanX, tanY);
              for (let d = 0; d < 8; d++) {
                const dx = dirs[d][0], dy = dirs[d][1];
                const dot = tanLen === 0 ? 1 : (dx * tanX + dy * tanY);
                if (tanLen > 0 && dot < -0.18 * tanLen) continue;
                const nx = cx + dx, ny = cy + dy;
                if (nx < margin || nx >= w - margin || ny < margin || ny >= h - margin) continue;
                const ni = ny * w + nx;
                const nVal = nms[ni];
                if (visited[ni] || nVal < minEdge) continue;
                const sc = nVal * (tanLen === 0 ? 1.0 : (1.0 + 0.55 * (dot / tanLen)));
                if (sc > bestScore) { bestScore = sc; bestX = nx; bestY = ny; }
              }
              if (bestX < 0 && tanLen > 0) {
                const ux = Math.round(tanX / tanLen), uy = Math.round(tanY / tanLen);
                const gx2 = cx + ux * 2, gy2 = cy + uy * 2;
                if (gx2 >= margin && gx2 < w - margin && gy2 >= margin && gy2 < h - margin) {
                  const gi = gy2 * w + gx2;
                  if (!visited[gi] && nms[gi] >= minEdge * 0.85) { bestX = gx2; bestY = gy2; }
                }
              }
              if (bestX < 0) break;
              const bi = bestY * w + bestX;
              visited[bi] = 1;
              outX[steps] = bestX;
              outY[steps] = bestY;
              energy += nms[bi];
              const stepX = bestX - cx, stepY = bestY - cy;
              tanX = tanLen === 0 ? stepX : (tanX * 0.52 + stepX * 0.48);
              tanY = tanLen === 0 ? stepY : (tanY * 0.52 + stepY * 0.48);
              cx = bestX; cy = bestY; steps++;
            }
            return { len: steps, energy };
          }

          function collectPass(mode) {
            for (let y = margin; y < h - margin; y++) {
              const ty = Math.min(GRID_Y - 1, Math.floor((y * GRID_Y) / h));
              for (let x = margin; x < w - margin; x++) {
                const sIdx = y * w + x;
                if (visited[sIdx]) continue;
                const val = nms[sIdx];
                let seedThresh, followThresh;
                if (mode === 1) {
                  const tIdx = ty * GRID_X + Math.min(GRID_X - 1, Math.floor((x * GRID_X) / w));
                  seedThresh = tileSeed[tIdx]; followThresh = tileFollow[tIdx];
                } else if (mode === 2) {
                  seedThresh = 21 * 8; followThresh = 9 * 8;
                } else {
                  seedThresh = hiThresh; followThresh = loThresh;
                }
                if (val < seedThresh) continue;
                visited[sIdx] = 1;
                const fwd = traceHalf(x, y, 0, 0, followThresh, fwdX, fwdY);
                let rev = { len: 0, energy: 0 };
                if (fwd.len > 0) rev = traceHalf(x, y, x - fwdX[0], y - fwdY[0], followThresh, revX, revY);

                const totalLen = rev.len + 1 + fwd.len;
                const avgEnergy = (val + fwd.energy + rev.energy) / totalLen;
                if (mode === 2 ? totalLen < 18 : totalLen < (avgEnergy >= Math.max(48 * 8, hiThresh * 0.50) ? 3 : 6)) continue;

                let p = 0;
                for (let i = rev.len - 1; i >= 0; i--) { chainX[p] = revX[i]; chainY[p] = revY[i]; p++; }
                chainX[p] = x; chainY[p] = y; p++;
                for (let i = 0; i < fwd.len; i++) { chainX[p] = fwdX[i]; chainY[p] = fwdY[i]; p++; }

                smX[0] = chainX[0]; smY[0] = chainY[0];
                smX[totalLen - 1] = chainX[totalLen - 1]; smY[totalLen - 1] = chainY[totalLen - 1];
                for (let i = 1; i < totalLen - 1; i++) {
                  smX[i] = 0.25 * chainX[i - 1] + 0.5 * chainX[i] + 0.25 * chainX[i + 1];
                  smY[i] = 0.25 * chainY[i - 1] + 0.5 * chainY[i] + 0.25 * chainY[i + 1];
                }
                const flatPx = simplifyChainRDPFlat(smX, smY, totalLen, 0.72);
                const vertCount = flatPx.length / 2;
                if (vertCount < 2) continue;
                for (let i = 0; i < flatPx.length; i += 2) {
                  flatPx[i] /= w;
                  flatPx[i + 1] /= h;
                }
                const midIdx = Math.floor(vertCount / 2) * 2;
                const nx = flatPx[midIdx], ny = flatPx[midIdx + 1];
                const distSq = (nx - 0.5) * (nx - 0.5) * 1.3 + (ny - 0.45) * (ny - 0.45) * 1.4;
                const gentleBias = 0.68 + 0.70 * Math.exp(-distSq / 0.22);
                flatPx.w = Math.max(0.18, Math.min(1, avgEnergy / Math.max(1, hiThresh * 1.45)));
                const cTx = Math.min(GRID_X - 1, Math.floor(nx * GRID_X));
                const cTy = Math.min(GRID_Y - 1, Math.floor(ny * GRID_Y));
                candidates.push({
                  pts: flatPx,
                  score: avgEnergy * Math.pow(totalLen, 0.72) * gentleBias,
                  distCenter: Math.hypot(nx - 0.5, ny - 0.43),
                  cell: cTy * GRID_X + cTx
                });
              }
            }
          }

          collectPass(0);
          collectPass(1);
          collectPass(2);
          candidates.sort((a, b) => b.score - a.score);
          const picked = [];
          const used = new Uint8Array(candidates.length);
          const cellCounts = new Int32Array(GRID_X * GRID_Y);
          const cellQuota = Math.max(10, Math.floor((maxStrokes * 0.60) / (GRID_X * GRID_Y)));
          for (let i = 0; i < candidates.length && picked.length < maxStrokes; i++) {
            const c = candidates[i];
            if (cellCounts[c.cell] < cellQuota) {
              cellCounts[c.cell]++; used[i] = 1; picked.push(c);
            }
          }
          for (let i = 0; i < candidates.length && picked.length < maxStrokes; i++) {
            if (!used[i]) picked.push(candidates[i]);
          }
          picked.sort((a, b) => a.distCenter - b.distCenter);
          for (let i = 0; i < picked.length; i++) strokes.push(picked[i].pts);
        }
      }
    } catch {}

    if (strokes.length < 18) {
      for (let i = 0; i < 42; i++) {
        const t = i / 42;
        const bx = 0.14 + 0.72 * ((i * 37) % 100) / 100;
        const by = 0.16 + 0.68 * ((i * 53) % 100) / 100;
        const len = 0.08 + 0.14 * Math.sin(t * Math.PI);
        const ang = (i * 0.7) % Math.PI;
        const fallback = new Float32Array([
          bx, by,
          bx + Math.cos(ang) * len * 0.5, by + Math.sin(ang) * len * 0.5 - 0.03,
          bx + Math.cos(ang) * len, by + Math.sin(ang) * len
        ]);
        fallback.w = 0.65;
        strokes.push(fallback);
      }
    }
    return strokes;
  }

  function createBloomSeeds() {
    const baseRegions = [
      [54, 42], [26, 28], [74, 66], [24, 72],
      [76, 26], [46, 74], [16, 46], [84, 48]
    ];
    return baseRegions.map(([bx, by], idx) => ({
      x: Math.max(10, Math.min(90, bx + (Math.random() - 0.5) * 14)),
      y: Math.max(10, Math.min(90, by + (Math.random() - 0.5) * 14)),
      delay: idx === 0 ? 0 : idx < 3 ? 0.1 + idx * 0.1 : 0.28 + (idx - 3) * 0.08,
      speed: 0.95 + Math.random() * 0.2
    }));
  }

  function triggerSketchReveal(activeMedia, bgPosStr) {
    clearReveal();
    const canvas = document.getElementById('sketch-reveal-canvas');
    if (!canvas) return;
    document.body.classList.add('hydro-revealing');
    canvas.style.display = 'block';

    const dpr = Math.min(1.25, window.devicePixelRatio || 1);
    const cw = Math.max(320, Math.round(window.innerWidth * dpr));
    const ch = Math.max(240, Math.round(window.innerHeight * dpr));
    canvas.width = cw;
    canvas.height = ch;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let strokes = extractStrokesJS(activeMedia, window.innerWidth, window.innerHeight, bgPosStr || '50% 50%', 1150);
    const seeds = createBloomSeeds();

    let cacheCanvas = document.createElement('canvas');
    cacheCanvas.width = cw;
    cacheCanvas.height = ch;
    let cacheCtx = cacheCanvas.getContext('2d');
    if (cacheCtx) {
      cacheCtx.fillStyle = '#06080e';
      cacheCtx.fillRect(0, 0, cw, ch);
      cacheCtx.lineCap = 'round';
      cacheCtx.lineJoin = 'round';
    }
    let drawnSettled = 0;
    let fullCacheReady = false;

    revealCleanup = () => {
      strokes = null;
      if (cacheCanvas) {
        cacheCanvas.width = 0;
        cacheCanvas.height = 0;
        cacheCanvas = null;
        cacheCtx = null;
      }
      canvas.width = 0;
      canvas.height = 0;
      canvas.style.display = 'none';
    };

    const sketchDur = 1550;
    const bloomDur = 1550;
    const start = performance.now();

    function strokeOnePath(targetCtx, pts, wFactor, isFresh) {
      if (!pts || pts.length < 4) return;
      const vertCount = pts.length >> 1;
      const alpha = isFresh ? 0.95 : (0.46 + 0.40 * wFactor);
      targetCtx.strokeStyle = isFresh ? `rgba(255,255,255,${alpha})` : `rgba(224,238,255,${alpha.toFixed(2)})`;
      targetCtx.lineWidth = (0.64 + 0.78 * wFactor) * dpr;
      targetCtx.beginPath();
      targetCtx.moveTo(pts[0] * cw, pts[1] * ch);
      if (vertCount === 2) {
        targetCtx.lineTo(pts[2] * cw, pts[3] * ch);
      } else {
        for (let k = 1; k < vertCount - 1; k++) {
          const xk = pts[k * 2] * cw, yk = pts[k * 2 + 1] * ch;
          const mx = (xk + pts[k * 2 + 2] * cw) * 0.5;
          const my = (yk + pts[k * 2 + 3] * ch) * 0.5;
          targetCtx.quadraticCurveTo(xk, yk, mx, my);
        }
        const last = (vertCount - 1) * 2;
        targetCtx.lineTo(pts[last] * cw, pts[last + 1] * ch);
      }
      targetCtx.stroke();
    }

    function drawStrokesProgress(p) {
      const total = strokes ? strokes.length : 0;
      const count = p >= 1 ? total : Math.max(1, Math.floor(total * p));
      if (cacheCtx && cacheCanvas) {
        if (p >= 1) {
          if (!fullCacheReady && strokes) {
            for (let i = drawnSettled; i < total; i++) {
              const pts = strokes[i];
              strokeOnePath(cacheCtx, pts, (pts && typeof pts.w === 'number') ? pts.w : 0.6, false);
            }
            drawnSettled = total;
            fullCacheReady = true;
          }
          ctx.clearRect(0, 0, cw, ch);
          ctx.drawImage(cacheCanvas, 0, 0);
          return;
        }
        if (!strokes) return;
        const settleLimit = Math.max(0, count - 18);
        while (drawnSettled < settleLimit) {
          const pts = strokes[drawnSettled];
          strokeOnePath(cacheCtx, pts, (pts && typeof pts.w === 'number') ? pts.w : 0.6, false);
          drawnSettled++;
        }
        ctx.clearRect(0, 0, cw, ch);
        ctx.drawImage(cacheCanvas, 0, 0);
        ctx.save();
        ctx.lineCap = 'round';
        ctx.lineJoin = 'round';
        for (let i = drawnSettled; i < count; i++) {
          const pts = strokes[i];
          strokeOnePath(ctx, pts, (pts && typeof pts.w === 'number') ? pts.w : 0.6, true);
        }
        ctx.restore();
      }
    }

    function applySeedBloom(bp) {
      const diag = Math.hypot(cw, ch);
      ctx.save();
      ctx.globalCompositeOperation = 'destination-out';
      for (let i = 0; i < seeds.length; i++) {
        const sd = seeds[i];
        const raw = (bp - sd.delay) / (1 - sd.delay);
        if (raw <= 0) continue;
        const lp = Math.min(1, raw * sd.speed);
        const eased = lp < 0.5 ? 2 * lp * lp : 1 - Math.pow(-2 * lp + 2, 2) / 2;
        const rad = eased * diag * 0.46;
        const cx = (sd.x / 100) * cw, cy = (sd.y / 100) * ch;
        const g = ctx.createRadialGradient(cx, cy, Math.max(0, rad * 0.45), cx, cy, Math.max(1, rad));
        g.addColorStop(0, 'rgba(0,0,0,1)');
        g.addColorStop(0.7, 'rgba(0,0,0,0.85)');
        g.addColorStop(1, 'rgba(0,0,0,0)');
        ctx.fillStyle = g;
        ctx.beginPath();
        ctx.arc(cx, cy, rad, 0, Math.PI * 2);
        ctx.fill();
      }
      ctx.restore();
    }

    drawStrokesProgress(0.01);
    function step(now) {
      const elapsed = now - start;
      if (elapsed <= sketchDur) {
        drawStrokesProgress(Math.min(1, elapsed / sketchDur));
      } else {
        const bp = Math.min(1, (elapsed - sketchDur) / bloomDur);
        drawStrokesProgress(1);
        if (fullCacheReady) strokes = null;
        applySeedBloom(bp);
      }
      if (elapsed < sketchDur + bloomDur) {
        revealRaf = requestAnimationFrame(step);
      } else {
        revealRaf = 0;
        clearReveal();
      }
    }
    revealRaf = requestAnimationFrame(step);
  }

  function clearBootTimers() {
    bootTimers.forEach((id) => clearTimeout(id));
    bootTimers = [];
    if (bootClockTimer) { clearInterval(bootClockTimer); bootClockTimer = null; }
    if (bootHexTimer) { clearInterval(bootHexTimer); bootHexTimer = null; }
    if (bootKeyHandler) { window.removeEventListener('keydown', bootKeyHandler, true); bootKeyHandler = null; }
  }

  function stopBootAudio() {
    if (bootAudio) {
      try { bootAudio.pause(); bootAudio.currentTime = 0; } catch {}
      bootAudio = null;
    }
  }

  function teardownBootHud() {
    clearBootTimers();
    stopBootAudio();
    const ov = document.getElementById('hydro-boot-overlay');
    if (ov) ov.remove();
    const fl = document.getElementById('hydro-flash-curtain');
    if (fl) fl.remove();
  }

  function launchBootHud({ baseUrl, force = false, onFinished }) {
    teardownBootHud();
    if (!force && sessionStorage.getItem('hydroBootShown') === '1') {
      if (onFinished) onFinished(true);
      return;
    }
    sessionStorage.setItem('hydroBootShown', '1');

    const starUrl = `${baseUrl}/assets/images/starfield-boot-bg.jpg`;
    const iconUrl = 'icons/icon128.png';
    const voiceUrl = (n) => `${baseUrl}/assets/voice/tawa_voice${n}.mp3`;

    const flash = document.createElement('div');
    flash.id = 'hydro-flash-curtain';
    document.body.appendChild(flash);

    const ov = document.createElement('section');
    ov.id = 'hydro-boot-overlay';
    ov.innerHTML = `
      <div class="hb-starfield" style="background-image:url('${starUrl}')"></div>
      <div class="hb-vignette"></div>
      <div class="hb-sheen" id="hb-sheen"></div>
      <div class="hb-scanline" id="hb-scanline"></div>
      <header class="hb-header">
        <div class="hb-brand">
          <strong>HYDRO CHROME</strong>
          <span class="sub">SYNTHESIZE BROWSER GLASS</span>
          <div class="hb-rev"><span>DIRECT3D 11 + SKETCH ENGINE</span><span>•</span><span class="blue" id="hb-clock">SESSION 00:00</span></div>
        </div>
        <button class="hb-skip" id="hb-skip" type="button">SKIP ▸</button>
      </header>
      <div class="hb-stage-wrap">
        <div class="hb-stage active" id="hb-stage-0">
          <img class="hb-logo" src="${iconUrl}" alt="Hydro Chrome" />
          <div class="hb-wordmark">HYDRO CHROME</div>
          <div class="hb-caption">LIVE D3D11 + GLASS ENGINE</div>
        </div>
        <div class="hb-stage" id="hb-stage-1">
          <div class="hb-title" data-stagger="24">YÊU CẦU QUYỀN TRUY CẬP</div>
          <div class="hb-sub" data-stagger="12">ACCESS PERMISSION REQUIRED</div>
          <button class="hb-btn" id="hb-btn-grant" type="button"><span>CẤP QUYỀN &nbsp; GRANT ACCESS</span></button>
          <div class="hb-hint">Nhấn Enter / Space hoặc bấm nút để tiếp tục (Esc để bỏ qua)</div>
        </div>
        <div class="hb-stage" id="hb-stage-2">
          <div class="hb-title" data-stagger="24">XÁC MINH DANH TÍNH</div>
          <div class="hb-sub" data-stagger="12">IDENTITY VERIFICATION</div>
          <div class="hb-id-table">
            <div class="hb-id-row"><span>TÊN TRUY CẬP / OPERATOR</span><span>SENSEI</span></div>
            <div class="hb-id-row"><span>CHẾ ĐỘ / KERNEL</span><span>RUST D3D11</span></div>
            <div class="hb-id-row"><span>CẤP QUYỀN / LEVEL</span><span>∞</span></div>
          </div>
          <button class="hb-btn" id="hb-btn-confirm" type="button"><span>XÁC NHẬN &nbsp; CONFIRM IDENTITY</span></button>
          <div class="hb-hint">Nhấn Enter / Space hoặc bấm nút để xác nhận</div>
        </div>
        <div class="hb-stage" id="hb-stage-morph">
          <div class="hb-title" id="hb-morph-title">ĐANG TIẾP NHẬN YÊU CẦU</div>
          <div class="hb-sub" id="hb-morph-sub" style="margin-bottom:12px">ACCESS REQUEST RECEIVED</div>
          <div class="hb-morph-box">
            <svg class="hb-outline-svg" id="hb-outline-svg" viewBox="0 0 256 256">
              <defs>
                <linearGradient id="hbStrokeGrad" x1="10%" y1="90%" x2="88%" y2="12%">
                  <stop offset="0%" stop-color="#38bdf8" />
                  <stop offset="45%" stop-color="#c084fc" />
                  <stop offset="80%" stop-color="#fbbf24" />
                  <stop offset="100%" stop-color="#38bdf8" />
                </linearGradient>
              </defs>
              <path id="hb-outline-path" class="hb-outline-path"
                d="M 116.50,42.00 Q 111.00,44.00 105.00,49.50 Q 99.00,55.00 94.00,64.00 Q 89.00,73.00 74.50,119.50 Q 60.00,166.00 53.50,178.00 Q 47.00,190.00 40.00,198.00 Q 33.00,206.00 32.50,209.00 Q 32.00,212.00 34.00,213.50 Q 36.00,215.00 39.00,215.00 Q 42.00,215.00 49.00,211.00 Q 56.00,207.00 64.50,198.00 Q 73.00,189.00 82.50,173.00 Q 92.00,157.00 98.00,149.50 Q 104.00,142.00 110.00,138.50 Q 116.00,135.00 125.50,134.50 Q 135.00,134.00 141.50,137.00 Q 148.00,140.00 152.50,144.50 Q 157.00,149.00 169.00,168.50 Q 181.00,188.00 187.50,195.50 Q 194.00,203.00 200.50,208.00 Q 207.00,213.00 210.00,214.00 Q 213.00,215.00 216.50,214.50 Q 220.00,214.00 221.00,213.00 Q 222.00,212.00 221.50,208.50 Q 221.00,205.00 212.00,194.00 Q 203.00,183.00 197.00,170.00 Q 191.00,157.00 182.50,127.00 Q 174.00,97.00 166.50,78.50 Q 159.00,60.00 153.50,53.50 Q 148.00,47.00 144.00,44.50 Q 140.00,42.00 131.00,41.00 Q 122.00,40.00 116.50,42.00 Z" />
            </svg>
            <img id="hb-color-fill" class="hb-color-fill" src="${iconUrl}" alt="" />
          </div>
          <div class="hb-dot-grid">H Y D R O · C H R O M E</div>
        </div>
        <div class="hb-stage" id="hb-stage-5">
          <div class="hb-ring-stage">
            <svg class="hb-arc-svg" viewBox="0 0 320 320">
              <circle cx="160" cy="160" r="146" fill="none" stroke="#ffffff" stroke-width="3.2" stroke-dasharray="430 140 160 220" stroke-linecap="round" />
              <circle cx="160" cy="14" r="4.5" fill="#ffffff" />
            </svg>
            <svg class="hb-arc-svg-inner" viewBox="0 0 264 264">
              <circle cx="132" cy="132" r="122" fill="none" stroke="rgba(255,255,255,0.22)" stroke-width="1" stroke-dasharray="6 10" />
            </svg>
            <div>
              <div class="hb-title" style="font-size:17px;letter-spacing:0.1em;margin-bottom:6px">HOÀN TẤT · ĐÃ XÁC THỰC</div>
              <div class="hb-sub" style="margin-bottom:0;font-size:9px;letter-spacing:0.24em">READ COMPLETE · VERIFIED</div>
            </div>
          </div>
        </div>
        <div class="hb-stage" id="hb-stage-6">
          <div class="hb-welcome-eyebrow">WELCOME TO</div>
          <div class="hb-welcome-solid">HYDRO CHROME</div>
          <div class="hb-welcome-icon"><img src="${iconUrl}" alt="" /></div>
          <div class="hb-hint" style="color:#a1a1aa;letter-spacing:0.2em">CHÀO MỪNG SENSEI • BROWSER READY</div>
        </div>
      </div>
      <div class="hb-hex-col" id="hb-hex-col"></div>
      <footer class="hb-footer">
        <div style="display:flex;align-items:center">
          <div class="hb-eq"><span></span><span></span><span></span></div>
          <span id="hb-step-label">[ 01 / 06 ] AUTHORIZATION</span>
        </div>
        <span id="hb-status-bottom">AWAITING OPERATOR CONSENT</span>
        <span>HYDRO ENGINE : ACTIVE</span>
        <div class="hb-prog-track"><div class="hb-prog-bar" id="hb-prog-bar"></div></div>
      </footer>
    `;
    document.body.appendChild(ov);

    const sheen = document.getElementById('hb-sheen');
    const scanline = document.getElementById('hb-scanline');
    const stepLabel = document.getElementById('hb-step-label');
    const statusBottom = document.getElementById('hb-status-bottom');
    const progBar = document.getElementById('hb-prog-bar');
    const hexCol = document.getElementById('hb-hex-col');
    const hudClock = document.getElementById('hb-clock');
    const morphTitle = document.getElementById('hb-morph-title');
    const morphSub = document.getElementById('hb-morph-sub');
    const outlineSvg = document.getElementById('hb-outline-svg');
    const outlinePath = document.getElementById('hb-outline-path');
    const colorFill = document.getElementById('hb-color-fill');
    const totalLen = Math.ceil(outlinePath.getTotalLength() || 673);
    outlinePath.style.strokeDasharray = `${totalLen}`;
    outlinePath.style.strokeDashoffset = `${totalLen}`;

    let curStage = 0;
    let actx = null;
    const startMs = performance.now();

    function sfx(freq = 640, dur = 0.06, vol = 0.04) {
      try {
        actx = actx || new (window.AudioContext || window.webkitAudioContext)();
        if (actx.state === 'suspended') actx.resume();
        const osc = actx.createOscillator(), g = actx.createGain();
        osc.type = 'triangle';
        osc.frequency.setValueAtTime(freq, actx.currentTime);
        osc.frequency.exponentialRampToValueAtTime(freq * 1.45, actx.currentTime + dur);
        g.gain.setValueAtTime(vol, actx.currentTime);
        g.gain.exponentialRampToValueAtTime(0.001, actx.currentTime + dur);
        osc.connect(g); g.connect(actx.destination);
        osc.start(); osc.stop(actx.currentTime + dur);
      } catch {}
    }

    function playVoice(n) {
      stopBootAudio();
      try {
        const a = new Audio(voiceUrl(n));
        a.volume = 0.85;
        bootAudio = a;
        a.play().catch(() => {});
      } catch {}
    }

    function setHex(on) {
      if (bootHexTimer) { clearInterval(bootHexTimer); bootHexTimer = null; }
      hexCol.classList.toggle('visible', on);
      if (!on) return;
      const gen = () => {
        const lines = [];
        for (let i = 0; i < 6; i++) lines.push(`0x${Math.floor(Math.random() * 0xffff).toString(16).toUpperCase().padStart(4, '0')} :: OK`);
        hexCol.innerHTML = lines.join('<br>');
      };
      gen();
      bootHexTimer = setInterval(gen, 110);
    }

    function showStage(idx) {
      curStage = idx;
      const ids = ['hb-stage-0', 'hb-stage-1', 'hb-stage-2', 'hb-stage-morph', 'hb-stage-morph', 'hb-stage-5', 'hb-stage-6'];
      ['hb-stage-0', 'hb-stage-1', 'hb-stage-2', 'hb-stage-morph', 'hb-stage-5', 'hb-stage-6'].forEach((id) => {
        const el = document.getElementById(id);
        if (el) el.classList.toggle('active', id === ids[idx]);
      });
      const meta = [
        ['[ 00 / 06 ] INITIALIZING', 'LOADING D3D11 COMPOSITOR...', 10],
        ['[ 01 / 06 ] AUTHORIZATION', 'AWAITING OPERATOR CONSENT', 24],
        ['[ 02 / 06 ] IDENTITY CHECK', 'RUST KERNEL READY', 42],
        ['[ 03 / 06 ] ACCESS VECTOR', 'SYNCHRONIZING THEME CORE', 58],
        ['[ 04 / 06 ] PERMISSION STREAM', 'STREAMING SHADER KEYS', 74],
        ['[ 05 / 06 ] VERIFY', 'PERMISSION AUTHORIZED', 90],
        ['[ 06 / 06 ] WELCOME', 'SENSEI SESSION ACTIVE', 100]
      ];
      stepLabel.textContent = meta[idx][0];
      statusBottom.textContent = meta[idx][1];
      progBar.style.width = `${meta[idx][2]}%`;
    }

    function finish(instant = false) {
      clearBootTimers();
      setHex(false);
      if (instant) {
        teardownBootHud();
        if (onFinished) onFinished(true);
        return;
      }
      flash.classList.add('burst');
      bootTimers.push(setTimeout(() => {
        ov.classList.add('done');
        if (onFinished) onFinished(false);
        bootTimers.push(setTimeout(() => teardownBootHud(), 680));
      }, 320));
    }

    bootClockTimer = setInterval(() => {
      const sec = Math.floor((performance.now() - startMs) / 1000);
      hudClock.textContent = `SESSION ${String(Math.floor(sec / 60)).padStart(2, '0')}:${String(sec % 60).padStart(2, '0')}`;
    }, 250);

    showStage(0);
    bootTimers.push(setTimeout(() => sheen.classList.add('run'), 750));
    bootTimers.push(setTimeout(() => {
      ov.classList.add('hud-mode');
      showStage(1);
      scanline.classList.add('sweep');
    }, 1700));

    document.getElementById('hb-btn-grant').addEventListener('click', (e) => {
      if (curStage !== 1) return;
      e.currentTarget.classList.add('triggered');
      sfx(680); playVoice(1);
      bootTimers.push(setTimeout(() => showStage(2), 420));
    });

    document.getElementById('hb-btn-confirm').addEventListener('click', (e) => {
      if (curStage !== 2) return;
      e.currentTarget.classList.add('triggered');
      sfx(820); playVoice(2);
      bootTimers.push(setTimeout(() => {
        morphTitle.textContent = 'ĐANG TIẾP NHẬN YÊU CẦU';
        morphSub.textContent = 'ACCESS REQUEST RECEIVED';
        outlinePath.style.strokeDashoffset = `${totalLen}`;
        showStage(3);
        void outlinePath.offsetWidth;
        outlinePath.classList.add('trace');
        bootTimers.push(setTimeout(() => {
          morphTitle.textContent = 'BẮT ĐẦU ĐỌC QUYỀN HẠN';
          morphSub.textContent = 'PERMISSION READ STARTED';
          showStage(4);
          setHex(true);
          colorFill.classList.add('filled');
          bootTimers.push(setTimeout(() => outlineSvg.classList.add('fade-stroke'), 480));
          bootTimers.push(setTimeout(() => {
            setHex(false); showStage(5); playVoice(3);
          }, 1150));
          bootTimers.push(setTimeout(() => {
            showStage(6); playVoice(4);
          }, 2600));
          bootTimers.push(setTimeout(() => finish(false), 4500));
        }, 1050));
      }, 420));
    });

    document.getElementById('hb-skip').addEventListener('click', () => finish(true));
    bootKeyHandler = (e) => {
      if (e.key === 'Escape') { e.preventDefault(); finish(true); }
      else if (e.key === 'Enter' || e.key === ' ') {
        if (curStage === 1) { e.preventDefault(); document.getElementById('hb-btn-grant')?.click(); }
        else if (curStage === 2) { e.preventDefault(); document.getElementById('hb-btn-confirm')?.click(); }
      }
    };
    window.addEventListener('keydown', bootKeyHandler, true);
  }

  window.HYDRO_EFFECTS = {
    triggerSketchReveal,
    clearReveal,
    launchBootHud,
    teardownBootHud
  };
})();
