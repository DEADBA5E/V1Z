// dead-words-trace — a laser writes the word: one bright head, a phosphor trail.
//
// A bright head travels the word's outline letter by letter, tracing each in
// turn and lifting between them, leaving a trail that glows bright at the
// head and fades as the phosphor decays. The mids set how fast the head
// travels, the lows the trail's length (how much of the word still glows),
// and a drop flashes the whole word and races the head round it. Light on
// nothing: the trail and the head, nothing else.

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

// The word's outline as ordered loops in screen pixels, then each loop
// resampled to a uniform, closed point list.
let trFor = null, tr = null;
function path(text, w, h) {
  const key = `${text}|${w}|${h}`;
  if (trFor === key && tr) return tr;
  const targetW = w * 0.84, targetH = h * 0.44;
  const ox = w / 2 - targetW / 2, oy = h / 2 - targetH / 2;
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
  const key2 = (x, y) => `${x.toFixed(1)},${y.toFixed(1)}`;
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
    const k = key2(p[0], p[1]);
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
      const cands = adj.get(key2(prevPt[0], prevPt[1])) || [];
      let nxt = -1;
      for (const s of cands) if (!used[s]) { nxt = s; break; }
      if (nxt < 0) break;
      const s = segs[nxt];
      const nextPt = (key2(s[0][0], s[0][1]) === key2(prevPt[0], prevPt[1])) ? s[1] : s[0];
      prevPt = nextPt; cur = nxt;
    }
    if (loop.length > 3) loops.push(loop);
  }
  let minX = Infinity, minY = Infinity, maxX = -Infinity, maxY = -Infinity;
  for (const l of loops) for (const [x, y] of l) { if (x < minX) minX = x; if (x > maxX) maxX = x; if (y < minY) minY = y; if (y > maxY) maxY = y; }
  const bw = Math.max(1, maxX - minX), bh = Math.max(1, maxY - minY);
  const scale = Math.min(targetW / bw, targetH / bh);
  const dw = bw * scale, dh = bh * scale;
  const sx = w / 2 - dw / 2, sy = h / 2 - dh / 2;
  const screen = loops.map((l) => l.map(([x, y]) => [sx + ((x - minX) / bw) * dw, sy + ((y - minY) / bh) * dh]));

  // resample each loop to ~2.2 px spacing, closed
  const paths = screen.map((loop) => {
    const cum = [0];
    for (let i = 1; i < loop.length; i++) cum.push(cum[i - 1] + Math.hypot(loop[i][0] - loop[i - 1][0], loop[i][1] - loop[i - 1][1]));
    const total = cum[cum.length - 1];
    const n = Math.max(8, Math.round(total / 2.2));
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
    out.push(out[0]);
    return { pts: out, n: out.length };
  });
  trFor = key;
  tr = { paths };
  return tr;
}

export default {
  name: "dead-words-trace",
  about: "a laser writes the word: a bright head traces the outline letter by letter, leaving a phosphor trail the bass stretches and a drop flashes",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const text = word();
    ctx.clearRect(0, 0, w, h);

    const { paths } = path(text, w, h);
    const L = paths.length;

    // which loop the head is on, and where within it
    const speed = 0.09 + 0.15 * c.mid;
    const boost = d && d.age < 2 * beat ? 2.5 * Math.pow(1 - d.age / (2 * beat), 2) : 0;
    const cycle = (t * (speed * (1 + boost))) % L;
    const li = Math.floor(cycle);
    const frac = cycle - li;
    const loop = paths[li];
    const headPos = frac * loop.n;
    const head = Math.floor(headPos);

    ctx.lineJoin = "round";
    ctx.lineCap = "round";

    // the letters already written this pass, glowing as their phosphor decays
    for (let j = 0; j < L; j++) {
      if (j === li) continue;
      const age = (li - j + L) % L;
      const alpha = 0.62 * (1 - 0.7 * (age / L));
      const lp = paths[j];
      ctx.beginPath();
      ctx.moveTo(lp.pts[0][0], lp.pts[0][1]);
      for (let k = 1; k < lp.pts.length; k++) ctx.lineTo(lp.pts[k][0], lp.pts[k][1]);
      ctx.strokeStyle = `rgba(255,252,246,${alpha.toFixed(3)})`;
      ctx.lineWidth = 1.5;
      ctx.stroke();
    }

    // the phosphor trail on the letter being written, fading in chunks
    const trailFrac = 0.55 + 0.35 * c.low;
    const trailN = Math.max(6, Math.floor(loop.n * trailFrac));
    const CH = 8;
    for (let c0 = 0; c0 < CH; c0++) {
      const from = head - Math.floor((trailN / CH) * (c0 + 1));
      const to = head - Math.floor((trailN / CH) * c0);
      const alpha = 0.88 * (1 - 0.72 * (c0 / CH));
      ctx.beginPath();
      let started = false;
      for (let k = from; k <= to; k++) {
        const idx = ((k % loop.n) + loop.n) % loop.n;
        if (!started) { ctx.moveTo(loop.pts[idx][0], loop.pts[idx][1]); started = true; } else ctx.lineTo(loop.pts[idx][0], loop.pts[idx][1]);
      }
      ctx.strokeStyle = `rgba(255,252,246,${alpha.toFixed(3)})`;
      ctx.lineWidth = 1.7;
      ctx.stroke();
    }

    // a drop flashes the whole word
    if (d && d.age < beat * 0.6) {
      const flash = Math.pow(1 - d.age / (beat * 0.6), 2);
      for (const lp of paths) {
        ctx.beginPath();
        ctx.moveTo(lp.pts[0][0], lp.pts[0][1]);
        for (let k = 1; k < lp.pts.length; k++) ctx.lineTo(lp.pts[k][0], lp.pts[k][1]);
        ctx.strokeStyle = `rgba(255,252,248,${0.5 * flash})`;
        ctx.lineWidth = 1.4;
        ctx.stroke();
      }
    }

    // the head
    const hx = loop.pts[head][0], hy = loop.pts[head][1];
    const g = ctx.createRadialGradient(hx, hy, 0, hx, hy, 9);
    g.addColorStop(0, "rgba(255,255,252,0.95)");
    g.addColorStop(1, "rgba(255,250,244,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(hx, hy, 9, 0, TAU); ctx.fill();
  },
};
