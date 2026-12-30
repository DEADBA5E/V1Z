// dead-tape-hiss — the tape's own noise: Barkhausen avalanches of the
// magnetic grains, lit as they jump.
//
// Tape hiss is not one sound but a crackle of many: as the tape's magnetic
// grains reverse, domain walls unpin and jump in avalanches whose sizes follow
// a power law — the Barkhausen effect, modelled here by the random-field Ising
// model. Each grain holds a spin and a random pinning field; the music's level
// sweeps the magnetising field up and down through the coercive point, and the
// highs are the hiss that seeds thermal flips all the time, so the field is
// always crackling and, now and then, one flip unpins a cascade that sweeps a
// whole region. The grains that have just jumped are bright and fade as the
// next jump takes their place. A drop slams the field and lights a full
// avalanche. Light on nothing: only the jumping grains.

const TAU = Math.PI * 2;
const GX = 96, GY = 54, N = GX * GY;
const J = 0.8; // the coupling between neighbouring grains

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

let s = null, h0 = null, spark = null, H = -4, dir = 1, last = -1, work = null, seed = 0x9e3779b9;

function rnd() {
  seed ^= seed << 13; seed >>>= 0; seed ^= seed >>> 17; seed ^= seed << 5; seed >>>= 0;
  return seed / 4294967296;
}

function init() {
  s = new Int8Array(N);
  h0 = new Float32Array(N);
  spark = new Float32Array(N);
  work = new Int32Array(N * 6);
  for (let i = 0; i < N; i++) { s[i] = -1; h0[i] = rnd() * 2 - 1; }
  H = -4; dir = 1; // a freshly erased tape, magnetised one way
}

function field(i) {
  const x = i % GX, y = (i / GX) | 0;
  const L = x === 0 ? i + GX - 1 : i - 1;
  const R = x === GX - 1 ? i - GX + 1 : i + 1;
  const U = y === 0 ? i + N - GX : i - GX;
  const D = y === GY - 1 ? i - N + GX : i + GX;
  return H + h0[i] + J * (s[L] + s[R] + s[U] + s[D]);
}

export default {
  name: "dead-tape-hiss",
  about: "the tape's own noise: Barkhausen avalanches of the magnetic grains (the random-field Ising model), the level sweeping the field, the highs seeding the hiss; a drop slams a full cascade",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    if (!s) init();
    const dt0 = last < 0 || t < last || t - last > 1 ? 0 : t - last;
    last = t;

    // a fresh start warms the field up so the first frame is already crackling
    const warm = dt0 === 0 ? 160 : 1;
    for (let st = 0; st < warm; st++) {
      const sdt = dt0 === 0 ? 1 / 60 : dt0;
      // the magnetising field sweeps through the coercive point with the level
      H += (1.2 + 1.6 * c.full) * dir * sdt;
      if (H > 4) { H = 4; dir = -1; }
      if (H < -4) { H = -4; dir = 1; }
      if (d && d.age < 0.12 && dt0 !== 0) H += 2.2 * dir;

      // the hiss: thermal flips, always, seeded more by the highs
      const hiss = Math.floor(N * 0.006 * (0.4 + c.high));
      for (let k = 0; k < hiss; k++) {
        const i = (rnd() * N) | 0;
        s[i] = -s[i];
        spark[i] = 1;
      }

      // the avalanche: every grain whose field now opposes its spin flips and
      // pushes its neighbours, so one flip can unpin a cascade
      let top = 0;
      for (let i = 0; i < N; i++) if (s[i] * field(i) < 0) work[top++] = i;
      let flips = 0;
      while (top > 0 && flips < N * 2) {
        const i = work[--top];
        if (!(s[i] * field(i) < 0)) continue;
        s[i] = -s[i];
        spark[i] = 1;
        flips++;
        const x = i % GX, y = (i / GX) | 0;
        if (x > 0) work[top++] = i - 1;
        if (x < GX - 1) work[top++] = i + 1;
        if (y > 0) work[top++] = i - GX;
        if (y < GY - 1) work[top++] = i + GX;
      }

      // the jumps fade as the next one takes their place
      const decay = Math.exp(-sdt * 7);
      for (let i = 0; i < N; i++) spark[i] *= decay;
    }

    // the jumping grains: bright just after a jump, dim as they fade
    const cellW = w * 0.96 / GX, cellH = h * 0.96 / GY;
    const ox = w * 0.02, oy = h * 0.02;
    const dot = Math.max(2.5, Math.min(cellW, cellH) * 0.6);
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      if (spark[i] <= 0.35) continue;
      const x = ox + (i % GX) * cellW, y = oy + ((i / GX) | 0) * cellH;
      ctx.rect(x, y, dot, dot);
    }
    ctx.fillStyle = "rgba(255,253,248,0.85)";
    ctx.fill();

    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      if (spark[i] <= 0.06 || spark[i] > 0.35) continue;
      const x = ox + (i % GX) * cellW, y = oy + ((i / GX) | 0) * cellH;
      ctx.rect(x, y, dot, dot);
    }
    ctx.fillStyle = "rgba(255,253,248,0.5)";
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
