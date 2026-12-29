// dead-glyph-yantra — the Sri Yantra: nine interlocking triangles around the bindu.
//
// Five triangles point down (shakti), four up (shiva); their forty-three small
// triangles are the cosmos. Around them the two lotus rings of eight and
// sixteen petals and the square earth-city with its four gates. The figure
// holds its breath with the lows; on the beat the bindu strikes like a bell
// and the triangle edges ring; a drop is darshan — the gates of the
// earth-city open in a flare and the whole mandala steps closer. Light on
// nothing: the scene shows through the mandala's body.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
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

// The nine triangles of the Sri Yantra, as (apex direction, base half-width,
// apex height, base height) in units of the outer ring's radius. The classical
// figure is drawn by rule from these; the proportions here are the standard
// construction's, condensed.
//   down-pointing (apex at -1): bases sit above the centre
//   up-pointing (apex at +1): bases sit below
const TRIS = [
  // [dir, halfBase, apexY, baseY]
  [-1, 0.94, -0.94, 0.34],   // the largest down triangle
  [-1, 0.78, -0.78, 0.50],
  [-1, 0.60, -0.60, 0.62],
  [-1, 0.40, -0.40, 0.72],
  [-1, 0.22, -0.22, 0.80],
  [1, 0.86, 0.86, -0.44],    // the largest up triangle
  [1, 0.68, 0.68, -0.58],
  [1, 0.48, 0.48, -0.68],
  [1, 0.30, 0.30, -0.76],
];

function lotus(ctx, cx, cy, r, petals, depth, a0) {
  // a ring of petals standing on the circle of radius r, each an almond whose
  // base is a chord of the circle and whose tip is depth*r outward
  for (let k = 0; k < petals; k++) {
    const a = a0 + k * TAU / petals;
    const da = (TAU / petals) * 0.42;        // half the petal's span on the ring
    const b0x = cx + Math.cos(a - da) * r, b0y = cy + Math.sin(a - da) * r;
    const b1x = cx + Math.cos(a + da) * r, b1y = cy + Math.sin(a + da) * r;
    const tx = cx + Math.cos(a) * (r + depth * r), ty = cy + Math.sin(a) * (r + depth * r);
    // two arcs: base-to-tip, each bulging out so the petal is a lens
    ctx.moveTo(b0x, b0y);
    ctx.quadraticCurveTo(cx + Math.cos(a - da * 0.4) * (r + depth * r * 1.15), cy + Math.sin(a - da * 0.4) * (r + depth * r * 1.15), tx, ty);
    ctx.quadraticCurveTo(cx + Math.cos(a + da * 0.4) * (r + depth * r * 1.15), cy + Math.sin(a + da * 0.4) * (r + depth * r * 1.15), b1x, b1y);
  }
}

export default {
  name: "dead-glyph-yantra",
  about: "the Sri Yantra: nine interlocking triangles round the bindu, in lotus rings and the gated square; the bindu strikes on the beat, a drop opens the gates",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // darshan: a drop steps the mandala closer for two beats, then it settles
    let step = 0;
    if (d && d.age < 2 * beat) step = Math.pow(1 - d.age / (2 * beat), 2);
    const R = Math.min(w, h) * (0.40 + 0.06 * step);
    const breathe = 1 + 0.03 * Math.sin(t * 0.7) * (0.4 + 0.6 * c.low);
    const ink = Math.min(1, 0.42 + 0.5 * c.full);
    const strike = Math.pow(1 - c.phase, 3);

    ctx.save();
    ctx.translate(cx, cy);
    ctx.scale(breathe, breathe);
    ctx.translate(-cx, -cy);

    // the earth-city (bhupura): a square with a T-shaped gate on each side
    const g = 0.06 * step + 0.015 * strike;      // how far each gate parts
    const S = R * 1.16;                          // half side of the square
    const gw = S * 0.22;                         // gate half width
    const gd = S * (0.10 + g);                   // gate depth, opens on the drop
    ctx.beginPath();
    // each side: corner - gate jamb - gate - jamb - corner
    const sides = [
      [[-S, -S], [S, -S]], [[S, -S], [S, S]], [[S, S], [-S, S]], [[-S, S], [-S, -S]],
    ];
    for (const [[x0, y0], [x1, y1]] of sides) {
      const dx = (x1 - x0) / (2 * S), dy = (y1 - y0) / (2 * S);   // unit along side
      const nx = -dy, ny = dx;                                     // outward normal
      const at = (u) => [cx + x0 + dx * (u + S), cy + y0 + dy * (u + S)];
      const [ax, ay] = at(-gw), [bx, by] = at(gw);
      ctx.moveTo(cx + x0, cy + y0);
      ctx.lineTo(ax, ay);
      // the gate: out, across, back
      ctx.lineTo(ax + nx * gd, ay + ny * gd);
      ctx.moveTo(bx + nx * gd, by + ny * gd);
      ctx.lineTo(bx, by);
      ctx.lineTo(cx + x1, cy + y1);
    }
    ctx.strokeStyle = `rgba(255,248,238,${0.30 * ink})`;
    ctx.lineWidth = Math.max(0.8, R * 0.012);
    ctx.stroke();

    // the lotus rings: sixteen petals on the outer ring, eight within
    ctx.beginPath();
    lotus(ctx, cx, cy, R * 1.00, 16, 0.13, 0);
    ctx.strokeStyle = `rgba(255,246,236,${0.26 * ink})`;
    ctx.lineWidth = Math.max(0.6, R * 0.008);
    ctx.stroke();
    ctx.beginPath();
    lotus(ctx, cx, cy, R * 0.86, 8, 0.16, TAU / 16);
    ctx.strokeStyle = `rgba(255,247,238,${0.30 * ink})`;
    ctx.lineWidth = Math.max(0.7, R * 0.009);
    ctx.stroke();

    // the ring of three circles
    for (let k = 0; k < 3; k++) {
      ctx.beginPath();
      ctx.arc(cx, cy, R * (0.80 - k * 0.035), 0, TAU);
      ctx.strokeStyle = `rgba(255,248,240,${(0.30 - k * 0.07) * ink})`;
      ctx.lineWidth = Math.max(0.6, R * 0.007);
      ctx.stroke();
    }

    // the nine triangles, in one path, ringing on the beat
    ctx.beginPath();
    for (const [dir, hb, ay, by] of TRIS) {
      ctx.moveTo(cx - hb * R, cy + by * R);
      ctx.lineTo(cx + hb * R, cy + by * R);
      ctx.lineTo(cx, cy + ay * R);
      ctx.closePath();
    }
    ctx.strokeStyle = `rgba(255,250,242,${Math.min(1, (0.52 + 0.34 * strike) * ink)})`;
    ctx.lineWidth = Math.max(0.9, R * 0.011 * (1 + 0.5 * strike));
    ctx.stroke();

    // the bindu: a hard bright seed at the heart, ringing on the beat
    const br = R * (0.014 + 0.008 * strike + 0.004 * c.low);
    ctx.fillStyle = `rgba(255,252,246,${0.85})`;
    ctx.beginPath(); ctx.arc(cx, cy, br, 0, TAU); ctx.fill();
    const g2 = ctx.createRadialGradient(cx, cy, br, cx, cy, br * 7);
    g2.addColorStop(0, `rgba(255,250,242,${0.5 + 0.4 * strike})`);
    g2.addColorStop(1, "rgba(255,244,228,0)");
    ctx.fillStyle = g2;
    ctx.beginPath(); ctx.arc(cx, cy, br * 7, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
