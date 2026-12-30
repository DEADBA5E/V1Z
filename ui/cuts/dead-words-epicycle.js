// dead-words-epicycle — the word drawn by rotating circles: a Fourier series.
//
// Each letter's outline is a closed curve, decomposed into a Fourier series;
// a chain of rotating circles per letter, each turning at a whole number of
// the shared rate, sums to a pen that traces that letter, over and over.
// The word itself is the reconstruction, drawn steady, so it reads clear
// while every letter's pen races its outline and the circles turn. The mids
// set the rate, the lows how many circles show, a drop races them all. Light
// on nothing: the outlines, the circles, the pens, nothing else.

const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();
const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// The word's outline as ordered loops in screen pixels.
function contours(text, dw, dh, ox, oy) {
  const ref = 200;
  const cv = document.createElement("canvas");
  const c = cv.getContext("2d");
  c.font = `${ref}px ${FACE}`;
  const tw = Math.ceil(c.measureText(text).width) || 1;
  const th = Math.ceil(ref * 1.3);
  cv.width = tw; cv.height = th;
  c.font = `${ref}px ${FACE}`;
  c.textBaseline = "alphabetic"; c.textAlign = "left";
  c.fillStyle = "#fff";
  c.fillText(text, 0, ref * 0.85);
  const d = c.getImageData(0, 0, tw, th).data;
  const W = tw, H = th;
  const filled = (x, y) => x >= 0 && x < W && y >= 0 && y < H && d[(y * W + x) * 4 + 3] > 128;
  const key = (x, y) => `${x.toFixed(1)},${y.toFixed(1)}`;
  const segs = [];
  for (let y = 0; y < H - 1; y++) for (let x = 0; x < W - 1; x++) {
    const c00 = filled(x, y), c10 = filled(x + 1, y), c01 = filled(x, y + 1), c11 = filled(x + 1, y + 1);
    const crossTop = c00 !== c10, crossBottom = c01 !== c11, crossLeft = c00 !== c01, crossRight = c10 !== c11;
    const top = [x + 0.5, y], bottom = [x + 0.5, y + 1], left = [x, y + 0.5], right = [x + 1, y + 0.5];
    const order = [];
    if (crossTop) order.push(top);
    if (crossRight) order.push(right);
    if (crossBottom) order.push(bottom);
    if (crossLeft) order.push(left);
    if (order.length === 2) segs.push([order[0], order[1]]);
    else if (order.length === 4) { segs.push([order[0], order[1]]); segs.push([order[2], order[3]]); }
  }
  const adj = new Map();
  for (let i = 0; i < segs.length; i++) for (const p of segs[i]) {
    const k = key(p[0], p[1]);
    if (!adj.has(k)) adj.set(k, []);
    adj.get(k).push(i);
  }
  const used = new Array(segs.length).fill(false);
  const loops = [];
  for (let i = 0; i < segs.length; i++) {
    if (used[i]) continue;
    const loop = [];
    let cur = i, prevPt = segs[i][1];
    while (!used[cur]) {
      used[cur] = true;
      loop.push(prevPt);
      const cands = adj.get(key(prevPt[0], prevPt[1])) || [];
      let nxt = -1;
      for (const s of cands) if (!used[s]) { nxt = s; break; }
      if (nxt < 0) break;
      const s = segs[nxt];
      const nextPt = (key(s[0][0], s[0][1]) === key(prevPt[0], prevPt[1])) ? s[1] : s[0];
      prevPt = nextPt; cur = nxt;
    }
    if (loop.length > 3) loops.push(loop);
  }
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const l of loops) for (const [x, y] of l) { if (x < minX) minX = x; if (x > maxX) maxX = x; if (y < minY) minY = y; if (y > maxY) maxY = y; }
  const bw = Math.max(1, maxX - minX), bh = Math.max(1, maxY - minY);
  return loops.map((l) => l.map(([x, y]) => [ox + ((x - minX) / bw) * dw, oy + ((y - minY) / bh) * dh]));
}

// Resample a loop to a closed uniform polyline of n points.
function resample(loop, n) {
  const cum = [0];
  for (let i = 1; i < loop.length; i++) cum.push(cum[i - 1] + Math.hypot(loop[i][0] - loop[i - 1][0], loop[i][1] - loop[i - 1][1]));
  const total = cum[cum.length - 1];
  const out = [];
  let segI = 0;
  for (let k = 0; k < n; k++) {
    const target = (k / n) * total;
    while (segI < cum.length - 2 && cum[segI + 1] < target) segI++;
    const a = loop[segI], b = loop[segI + 1];
    const segLen = cum[segI + 1] - cum[segI] || 1;
    const t = (target - cum[segI]) / segLen;
    out.push([a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]);
  }
  return out;
}

// One Fourier machine per letter.
let epiFor = null, epi = null;
function machine(text, w, h) {
  const key = `${text}|${w}|${h}`;
  if (epiFor === key && epi) return epi;
  const targetW = w * 0.84, targetH = h * 0.44;
  const loops = contours(text, targetW, targetH, w / 2 - targetW / 2, h / 2 - targetH / 2);
  const K = Math.max(28, Math.min(72, Math.round(640 / loops.length)));
  const Hh = 20;
  const machines = loops.map((loop) => {
    const pts = resample(loop, K);
    const M = K;
    const cre = new Float64Array(2 * Hh + 1), cim = new Float64Array(2 * Hh + 1);
    for (let n = -Hh; n <= Hh; n++) {
      let re = 0, im = 0;
      for (let k = 0; k < M; k++) {
        const a = (TAU * n * k) / M;
        const ca = Math.cos(a), sa = Math.sin(a);
        re += pts[k][0] * ca + pts[k][1] * sa;
        im += pts[k][1] * ca - pts[k][0] * sa;
      }
      cre[n + Hh] = re / M; cim[n + Hh] = im / M;
    }
    const rx = new Float64Array(M), ry = new Float64Array(M);
    for (let k = 0; k < M; k++) {
      let re = 0, im = 0;
      for (let n = -Hh; n <= Hh; n++) {
        const a = (TAU * n * k) / M;
        const ca = Math.cos(a), sa = Math.sin(a);
        const cr = cre[n + Hh], ci = cim[n + Hh];
        re += cr * ca - ci * sa;
        im += cr * sa + ci * ca;
      }
      rx[k] = re; ry[k] = im;
    }
    return { rx, ry, cre, cim, M, Hh };
  });
  epiFor = key;
  epi = machines;
  return machines;
}

export default {
  name: "dead-words-epicycle",
  about: "the word drawn letter by letter from rotating circles: a Fourier series per letter, the mids set the rate, the lows the circles shown, a drop races them",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();
    ctx.clearRect(0, 0, w, h);

    const machines = machine(text, w, h);
    let speed = 0.13 + 0.13 * c.mid;
    if (d && d.age < 2 * beat) speed *= 1 + 2.2 * Math.pow(1 - d.age / (2 * beat), 2);
    const p = (t * speed) % 1;

    ctx.lineJoin = "round";
    ctx.lineCap = "round";

    const showN = Math.max(3, Math.min(8, Math.round(3 + c.low * 5)));

    // one batched pass for the machines' circles and arms, then the word
    ctx.beginPath();
    const pens = [];
    for (const m of machines) {
      const { cre, cim, Hh } = m;
      let px = cre[Hh], py = cim[Hh];
      for (let n = 1; n <= Hh; n++) {
        const a = TAU * n * p;
        const ca = Math.cos(a), sa = Math.sin(a);
        const crep = cre[n + Hh], cimp = cim[n + Hh];
        const vre = crep * ca - cimp * sa, vim = crep * sa + cimp * ca;
        const rad = Math.hypot(crep, cimp);
        if (n <= showN && rad > 1.2) { ctx.moveTo(px + rad, py); ctx.arc(px, py, rad, 0, TAU); ctx.moveTo(px, py); ctx.lineTo(px + vre, py + vim); }
        px += vre; py += vim;
        const cren = cre[-n + Hh], cimn = cim[-n + Hh];
        const wre = cren * ca - cimn * sa, wim = cren * sa + cimn * ca;
        const rad2 = Math.hypot(cren, cimn);
        if (n <= showN && rad2 > 1.2) { ctx.moveTo(px + rad2, py); ctx.arc(px, py, rad2, 0, TAU); ctx.moveTo(px, py); ctx.lineTo(px + wre, py + wim); }
        px += wre; py += wim;
      }
      pens.push([px, py]);
    }
    ctx.strokeStyle = "rgba(255,250,244,0.10)";
    ctx.lineWidth = 0.7;
    ctx.stroke();

    // the word itself: each letter's reconstruction, steady and clear
    ctx.beginPath();
    for (const m of machines) {
      ctx.moveTo(m.rx[0], m.ry[0]);
      for (let k = 1; k < m.M; k++) ctx.lineTo(m.rx[k], m.ry[k]);
      ctx.lineTo(m.rx[0], m.ry[0]);
    }
    ctx.strokeStyle = `rgba(255,253,248,${0.82 + 0.16 * c.full})`;
    ctx.lineWidth = 2.0;
    ctx.stroke();

    // each letter's pen, where its chain points now
    for (const [px, py] of pens) {
      ctx.fillStyle = "rgba(255,254,250,0.9)";
      ctx.fillRect(px - 1.4, py - 1.4, 2.8, 2.8);
    }
  },
};
