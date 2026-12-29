// dead-frame-chladni — a Chladni plate whose rim is the frame.
//
// Chladni's figures: a plate driven at a resonance piles its sand on the
// nodal lines, where the mode is zero. A real plate near resonance rings in
// two near-degenerate modes at once, so the figure here is the nodal set of
// u = cosθ·sin(m₁πx)sin(n₁πy) + sinθ·sin(m₂πx)sin(n₂πy), with θ sloshing
// slowly between the pair — the lace reorganises itself without ever
// settling. The full figure is drawn faint (the plate's quiet centre, the
// scene showing through) and its rim bright, so it reads as a vibrating
// border of sand over the picture.
//
// On the music: the phrase steps the plate to its next near-degenerate pair
// (the plate's own modes, detuned under 7%), the beat is the bow (the lines
// brighten as it strikes), and a drop is a knock on the plate — θ gets a
// fast damped jiggle and the sand dances to the new figure.

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats);
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar: find(bars), low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastOf(r, t, kind) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (!kind || m.kind === kind) { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

// the plate's own near-degenerate mode pairs, for its aspect: the modes it
// can actually be bowed into sharing
function modePairs(w, h) {
  const modes = [];
  for (let m = 1; m <= 9; m++) for (let n = 1; n <= 6; n++) {
    if (m + n < 3) continue;
    modes.push({ m, n, f: (m / w) * (m / w) + (n / h) * (n / h) });
  }
  modes.sort((a, b) => a.f - b.f);
  const out = [];
  for (let i = 0; i < modes.length && out.length < 14; i++) {
    for (let j = i + 1; j < modes.length && out.length < 14; j++) {
      const a = modes[i], b = modes[j];
      if (a.m === b.m || a.n === b.n) continue;   // a shared index shares a node line: a duller figure
      if (Math.abs(a.f - b.f) / a.f < 0.07) out.push([a, b]);
    }
  }
  return out;
}

let cached = null;   // { w, h, pairs, grid, sx, sy }

export default {
  name: "dead-frame-chladni",
  about: "a Chladni plate as the frame: the nodal lace of two near-degenerate modes sloshing into each other — faint across the plate, bright at the rim — re-figured each phrase, knocked by the drop",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beatLen = 60 / r.bpm;
    const phrase = lastOf(r, t, "phrase");
    const drop = lastOf(r, t, "drop");

    // the plate, inset a touch from the frame's edge; the band is its rim
    const mrg = Math.min(w, h) * 0.035;
    const pw = w - 2 * mrg, ph = h - 2 * mrg;
    const band = Math.min(w, h) * 0.16;

    if (!cached || cached.w !== pw || cached.h !== ph) {
      const pairs = modePairs(pw, ph);
      const S = 7;
      const nx = Math.floor(pw / S), ny = Math.floor(ph / S);
      const wd = nx + 1;
      const mask = new Uint8Array(nx * ny);
      for (let j = 0; j < ny; j++) {
        const y0 = j * S;
        for (let i = 0; i < nx; i++) {
          const x0 = i * S;
          mask[j * nx + i] = Math.min(x0 + S / 2, pw - (x0 + S / 2), y0 + S / 2, ph - (y0 + S / 2)) <= band ? 1 : 0;
        }
      }
      cached = { w: pw, h: ph, pairs, S, nx, ny, wd, mask };
    }
    const { pairs, S, nx, ny, wd, mask } = cached;
    if (!pairs.length) { ctx.clearRect(0, 0, w, h); return; }

    const pair = pairs[((phrase ? phrase.n : 0) % pairs.length + pairs.length) % pairs.length];
    const [A, B] = pair;

    // θ sloshes between the two modes over two bars, never resting on either
    // one alone (so the lace is always a weave, never a bare grid); the drop
    // knocks it
    let th = (Math.PI / 2) * (0.5 + 0.34 * Math.cos(Math.PI * t / (2 * beatLen)));
    if (drop && drop.age < 2.5) th += 0.55 * Math.exp(-2.2 * drop.age) * Math.sin(2 * Math.PI * 5 * drop.age);
    const ca = Math.cos(th), sa = Math.sin(th);

    // sin tables along each axis for the two modes
    const t1x = new Float32Array(nx + 1), t2x = new Float32Array(nx + 1);
    const t1y = new Float32Array(ny + 1), t2y = new Float32Array(ny + 1);
    for (let i = 0; i <= nx; i++) {
      const x = (i * S) / pw;
      t1x[i] = Math.sin(A.m * Math.PI * x);
      t2x[i] = Math.sin(B.m * Math.PI * x);
    }
    for (let j = 0; j <= ny; j++) {
      const y = (j * S) / ph;
      t1y[j] = Math.sin(A.n * Math.PI * y);
      t2y[j] = Math.sin(B.n * Math.PI * y);
    }

    // the mode sum on the grid, filled once — the marching squares then just
    // reads it back, with no per-cell function calls
    const field = new Float32Array(wd * (ny + 1));
    for (let j = 0; j <= ny; j++) {
      const ay = ca * t1y[j], by = sa * t2y[j];
      const o = j * wd;
      for (let i = 0; i <= nx; i++) field[o + i] = ay * t1x[i] + by * t2x[i];
    }

    // marching squares: the zero crossings of the mode sum, traced over the
    // whole plate faint (the figure's quiet centre) and over the rim band
    // bright (the frame the plate makes)
    const strike = Math.pow(1 - Math.min(1, (t - (r.beats[c.beat] || 0)) / beatLen), 2);
    ctx.clearRect(0, 0, w, h);

    // the plate's edge
    ctx.strokeStyle = `rgba(255,250,240,${0.16 + 0.18 * strike})`;
    ctx.lineWidth = 1;
    ctx.strokeRect(mrg, mrg, pw, ph);

    ctx.lineCap = "round";
    const trace = (useMask) => {
      for (let j = 0; j < ny; j++) {
        const o = j * wd, om = j * nx;
        const y0 = j * S, y1 = y0 + S;
        for (let i = 0; i < nx; i++) {
          if (useMask && !mask[om + i]) continue;
          const f00 = field[o + i], f10 = field[o + i + 1], f11 = field[o + i + 1 + wd], f01 = field[o + i + wd];
          const idx = (f00 > 0 ? 8 : 0) | (f10 > 0 ? 4 : 0) | (f11 > 0 ? 2 : 0) | (f01 > 0 ? 1 : 0);
          if (idx === 0 || idx === 15) continue;
          const x0 = i * S, x1 = x0 + S;
          // crossing points on the four edges (t: top, r: right, b: bottom, l: left)
          const xt = x0 + S * (f00 / (f00 - f10));
          const xb = x0 + S * (f01 / (f01 - f11));
          const yr = y0 + S * (f10 / (f10 - f11));
          const yl = y0 + S * (f00 / (f00 - f01));
          const mv = (x, y) => ctx.moveTo(mrg + x, mrg + y), ln = (x, y) => ctx.lineTo(mrg + x, mrg + y);
          switch (idx) {
            case 1: case 14: mv(x0, yl); ln(xb, y1); break;
            case 2: case 13: mv(xb, y1); ln(x1, yr); break;
            case 3: case 12: mv(x0, yl); ln(x1, yr); break;
            case 4: case 11: mv(xt, y0); ln(x1, yr); break;
            case 6: case 9: mv(xt, y0); ln(xb, y1); break;
            case 7: case 8: mv(x0, yl); ln(xt, y0); break;
            case 5: mv(x0, yl); ln(xt, y0); mv(xb, y1); ln(x1, yr); break;
            case 10: mv(x0, yl); ln(xb, y1); mv(xt, y0); ln(x1, yr); break;
          }
        }
      }
    };
    // the whole plate, faint — the figure's quiet centre
    ctx.strokeStyle = `rgba(255,250,242,${0.17 + 0.10 * strike})`;
    ctx.lineWidth = 0.8;
    ctx.beginPath();
    trace(false);
    ctx.stroke();
    // the rim band, bright — the frame the plate makes
    ctx.strokeStyle = `rgba(255,252,246,${0.46 + 0.40 * strike})`;
    ctx.lineWidth = 1.3;
    ctx.beginPath();
    trace(true);
    ctx.stroke();
  },
};
