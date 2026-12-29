// dead-lsys-cracks — a drying mud flat, cracking into plates.
//
// A wet mud flat dries from the top: it shrinks, and the shrinkage builds
// tensile stress in the sheet. When the stress at a flaw passes the mud's
// strength, a crack nucleates and runs, and because a fresh crack has
// relieved the stress across it, every later crack that meets it stops dead
// — which is why a mud flat breaks into a network of polygonal plates that
// meet in T-junctions, and why the pattern is a record of the drying front
// that swept it. The drying is the track: the bass pulls the front across the
// flat and lights the crack tips that are working now, the highs sparkle
// along the fresh edges, and a drop is the rain — the flat floods, flashes,
// and dries into a new pattern. Light on nothing: only the cracks are drawn.

const SEEDS = 32;         // flaws the cracks nucleate from
const DRY = 13;           // seconds from wet to fully cracked
const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

// the last drop at or before t; the track's start is the first wetting
function lastDrop(r, t) {
  let out = { t: 0, n: 0 };
  let n = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = { t: m.t, n }; } }
  return { ...out, age: t - out.t };
}

function prng(seed) {
  let s = (seed >>> 0) || 1;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

// --- the crack network, simulated once per wetting and cached ---
// The flat is a unit height by A wide (the frame's aspect); u in [0,A], v in [0,1].

let sim = { drop: -1, A: -1, cracks: null };

function grow(drop, A) {
  if (sim.drop === drop.n && sim.A === A) return sim;
  const rnd = prng((0xc7a << 13) ^ (drop.n * 40503 + 0x51f));

  // flaws, spread without crowding: a rejection sample with a minimum spacing
  const seeds = [];
  let guard = 0;
  while (seeds.length < SEEDS && guard++ < 4000) {
    const p = [0.05 + rnd() * (A - 0.1), 0.06 + rnd() * 0.88];
    let ok = true;
    for (const s of seeds) { const d = Math.hypot(s[0] - p[0], s[1] - p[1]); if (d < 0.13) { ok = false; break; } }
    if (ok) seeds.push(p);
  }
  // nucleation order is the drying order: shuffle
  for (let i = seeds.length - 1; i > 0; i--) { const j = (rnd() * (i + 1)) | 0; [seeds[i], seeds[j]] = [seeds[j], seeds[i]]; }

  const CELL = 0.03;
  const hash = new Map();
  const key = (u, v) => Math.floor(u / CELL) * 4096 + Math.floor(v / CELL);
  const lay = (u, v) => { const k = key(u, v); let a = hash.get(k); if (!a) hash.set(k, a = []); a.push(u, v); };
  const near = (u, v, r) => {
    const c = Math.ceil(r / CELL);
    const gu = Math.floor(u / CELL), gv = Math.floor(v / CELL);
    for (let dv = -c; dv <= c; dv++) for (let du = -c; du <= c; du++) {
      const a = hash.get((gu + du) * 4096 + (gv + dv));
      if (!a) continue;
      for (let i = 0; i < a.length; i += 2) {
        if (Math.hypot(a[i] - u, a[i + 1] - v) < r) return true;
      }
    }
    return false;
  };

  const cracks = [];
  const step = 0.015, stopR = 0.02, noise = 0.085;
  for (let i = 0; i < seeds.length; i++) {
    const [su, sv] = seeds[i];
    const theta = rnd() * Math.PI;
    const birth = (i / seeds.length) * 0.55;             // when this flaw lets go
    const span = 0.16 + rnd() * 0.14;                    // how much drying it takes to run out
    const sides = [];
    for (const dir of [theta, theta + Math.PI]) {
      let u = su, v = sv, d = dir;
      const pts = [];
      for (let k = 0; k < 120; k++) {
        const nu = u + Math.cos(d) * step, nv = v + Math.sin(d) * step;
        if (nu < 0.02 || nu > A - 0.02 || nv < 0.02 || nv > 0.98) break;
        if (near(nu, nv, stopR)) break;                  // it meets an older crack
        u = nu; v = nv;
        d += (rnd() - 0.5) * noise;
        pts.push(u, v);
      }
      sides.push(pts);
    }
    // lay this crack's points for the next cracks to stop against
    for (let s = 0; s < sides.length; s++) for (let k = 0; k < sides[s].length; k += 2) lay(sides[s][k], sides[s][k + 1]);
    cracks.push({ su, sv, birth, span, sides });
  }

  sim = { drop: drop.n, A, cracks };
  return sim;
}

export default {
  name: "dead-lsys-cracks",
  about: "a drying mud flat cracking into polygonal plates (cracks nucleate on flaws and stop when they meet an older crack, so the plates meet in T-junctions); the bass pulls the drying front, a drop is the rain that floods it and dries a new pattern",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const A = w / h;
    const s = grow(d, A);

    ctx.clearRect(0, 0, w, h);

    // the drying front, pulled a little faster by the bass
    const dry = Math.min(1, d.age / DRY) * (0.82 + 0.24 * c.low);
    const ink = 0.5 + 0.5 * c.full;

    const X = (u) => u * h, Y = (v) => v * h;

    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // two batched passes: a dim halo, then the bright crack itself
    const tips = [];
    for (const pass of [[2.6, 0.10], [1.0, 0.5]]) {
      const [wide, alpha] = pass;
      ctx.lineWidth = Math.max(0.6, wide * h * 0.004);
      ctx.strokeStyle = `rgba(255,251,244,${alpha * ink})`;
      ctx.beginPath();
      let any = false;
      for (const ck of s.cracks) {
        const local = Math.min(1, Math.max(0, (dry - ck.birth) / ck.span));
        if (local <= 0) continue;
        for (const pts of ck.sides) {
          const n = Math.floor(pts.length / 2 * local);
          if (n < 2) continue;
          ctx.moveTo(X(ck.su), Y(ck.sv));
          ctx.lineTo(X(pts[0]), Y(pts[1]));
          for (let k = 2; k < n * 2; k += 2) ctx.lineTo(X(pts[k]), Y(pts[k + 1]));
          any = true;
          if (pass[1] === 0.5 && local < 1) tips.push(pts[n * 2 - 2], pts[n * 2 - 1]);   // the working tip
        }
      }
      if (any) ctx.stroke();
    }

    // the working tips: the cracks that are still running, lit by the bass
    if (tips.length) {
      ctx.fillStyle = `rgba(255,255,250,${(0.3 + 0.6 * c.low) * ink})`;
      ctx.beginPath();
      const rr = Math.max(0.8, h * 0.006 * (0.6 + 0.8 * c.low));
      for (let i = 0; i < tips.length; i += 2) {
        ctx.moveTo(X(tips[i]) + rr, Y(tips[i + 1]));
        ctx.arc(X(tips[i]), Y(tips[i + 1]), rr, 0, TAU);
      }
      ctx.fill();
    }

    // the highs sparkle along the newest edges
    if (c.high > 0.2) {
      ctx.fillStyle = `rgba(255,255,252,${0.45 * c.high * ink})`;
      ctx.beginPath();
      const rr = Math.max(0.6, h * 0.003);
      for (const ck of s.cracks) {
        const local = Math.min(1, Math.max(0, (dry - ck.birth) / ck.span));
        if (local <= 0) continue;
        for (const pts of ck.sides) {
          const n = Math.floor(pts.length / 2 * local);
          for (let k = 0; k < n * 2; k += 2) {
            if (((k * 2654435761 + ck.birth * 7919) & 7) !== 0) continue;   // a sparse scatter
            ctx.moveTo(X(pts[k]) + rr, Y(pts[k + 1]));
            ctx.arc(X(pts[k]), Y(pts[k + 1]), rr, 0, TAU);
          }
        }
      }
      ctx.fill();
    }

    // the rain: a bright sheet that flashes and drains in the drop's first beat
    if (d.n > 0 && d.age < 0.9) {
      const k = Math.max(0, 1 - d.age / 0.9);
      ctx.fillStyle = `rgba(255,253,248,${0.22 * k})`;
      ctx.fillRect(0, 0, w, h * (0.1 + 0.5 * k));
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
