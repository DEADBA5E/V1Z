// dead-laser-chladni-shatter — a drop shatters the figure, which settles into the next mode.
//
// The plate's nodal figure is drawn as usual, but on a drop it does not
// simply jump: the lines shatter into shards that are thrown outward and
// tumbled, then fall back together over the next bar and a half into a new
// mode. Each shard keeps its place in the figure by a deterministic index, so
// the scatter reads as the figure breaking apart and re-seating itself, not
// as noise. The mode advances on the drop and also steps on the bar, so in
// silence the plate still walks its modes (shatter-free). The bass feeds the
// shards' throw, the highs make them tumble, and the kick re-fires the beam's
// head. Light on nothing: only the figure, its shards and the dwelling head
// are drawn.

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

function field(m, n, x, y, shake) {
  return Math.sin(m * Math.PI * x + shake) * Math.sin(n * Math.PI * y) -
         Math.sin(n * Math.PI * x) * Math.sin(m * Math.PI * y + shake);
}

function nodalSegments(f, N) {
  const grid = new Float32Array((N + 1) * (N + 1));
  for (let iy = 0; iy <= N; iy++) {
    const y = (iy / N) * 2 - 1;
    for (let ix = 0; ix <= N; ix++) grid[iy * (N + 1) + ix] = f((ix / N) * 2 - 1, y);
  }
  const segs = [];
  const cell = 2 / N;
  for (let iy = 0; iy <= N; iy++) {
    const y = (iy / N) * 2 - 1;
    for (let ix = 1; ix <= N; ix++) {
      const pv = grid[iy * (N + 1) + ix - 1], v = grid[iy * (N + 1) + ix];
      if ((pv < 0) !== (v < 0)) {
        const x0 = ((ix - 1) / N) * 2 - 1, x1 = (ix / N) * 2 - 1;
        const x = x0 + (x1 - x0) * (Math.abs(pv) / (Math.abs(pv) + Math.abs(v)));
        segs.push([x - cell * 0.5, y, x + cell * 0.5, y]);
      }
    }
  }
  for (let ix = 0; ix <= N; ix++) {
    const x = (ix / N) * 2 - 1;
    for (let iy = 1; iy <= N; iy++) {
      const pv = grid[(iy - 1) * (N + 1) + ix], v = grid[iy * (N + 1) + ix];
      if ((pv < 0) !== (v < 0)) {
        const y0 = ((iy - 1) / N) * 2 - 1, y1 = (iy / N) * 2 - 1;
        const y = y0 + (y1 - y0) * (Math.abs(pv) / (Math.abs(pv) + Math.abs(v)));
        segs.push([x, y - cell * 0.5, x, y + cell * 0.5]);
      }
    }
  }
  return segs;
}

const SEQ = [[1, 2], [2, 3], [3, 4], [4, 5], [3, 5], [2, 5], [1, 3], [2, 4]];

// A deterministic scatter direction for each shard, so the break reads as the
// same shards flying and returning, not as noise.
function scatter(k) {
  const a = k * 2.399963;
  const r = 0.5 + 0.5 * Math.sin(k * 12.9898);
  return [Math.cos(a) * r, Math.sin(a) * r];
}

export default {
  name: "dead-laser-chladni-shatter",
  about: "a drop shatters the nodal figure into shards that settle into the next mode; the mode also steps on the bar, the bass feeds the throw, the highs tumble the shards",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const barLen = beat * 4;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the mode advances on each drop and also steps on the bar (time)
    let drops = 0;
    for (const m of r.moments) { if (m.t <= t && m.kind === "drop") drops++; }
    const bar = Math.floor(t / barLen);
    const [m, n] = SEQ[(bar + drops) % SEQ.length];
    const shake = 0.3 * Math.sin(t * 1.1 + c.high * 2) + c.high * 0.2 * Math.sin(t * 3);
    const f = (x, y) => field(m, n, x, y, shake);

    // the shatter: full throw at the drop, decaying to rest over a bar and a half
    const settle = barLen * 1.5;
    let shatter = 0;
    if (d && d.age < settle) shatter = Math.pow(1 - d.age / settle, 1.6);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.44;
    const N = 88;
    const raw = nodalSegments(f, N);
    const amp = shatter * (0.3 + 0.35 * c.low);
    const tumble = c.high * shatter * 0.6;
    const segs = raw.map(([x0, y0, x1, y1], i) => {
      const [dx, dy] = scatter(i);
      const rot = Math.sin(i * 3.7) * tumble;
      const ca = Math.cos(rot), sa = Math.sin(rot);
      let ax = x0 + dx * amp, ay = y0 + dy * amp;
      let bx = x1 + dx * amp, by = y1 + dy * amp;
      const rx = (ax - x0) * ca - (ay - y0) * sa + x0, ry = (ax - x0) * sa + (ay - y0) * ca + y0;
      const rxx = (bx - x1) * ca - (by - y1) * sa + x1, ryy = (bx - x1) * sa + (by - y1) * ca + y1;
      return [cx + rx * S, cy + ry * S, cx + rxx * S, cy + ryy * S];
    });
    const cell = (S * 2) / N;

    const ink = Math.min(1, 0.4 + 0.6 * c.full);
    const alpha = Math.min(1, (0.5 + 0.5 * c.full) * (0.6 + 0.4 * strike) * (1 + 0.6 * shatter));
    for (const [lw, a, col] of [[cell * 2.6, alpha * 0.18, "255,240,224"], [cell * 1.1, alpha * 0.85, "255,251,244"]]) {
      ctx.beginPath();
      for (const [x0, y0, x1, y1] of segs) { ctx.moveTo(x0, y0); ctx.lineTo(x1, y1); }
      ctx.strokeStyle = `rgba(${col},${a})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.stroke();
    }
    ctx.lineCap = "butt";

    // the drop's burst: a bright flash round the plate
    if (d && d.age < beat * 0.6) {
      const flash = Math.pow(1 - d.age / (beat * 0.6), 2);
      ctx.strokeStyle = `rgba(255,252,248,${0.5 * flash})`;
      ctx.lineWidth = 2 + 2 * flash;
      ctx.strokeRect(cx - S, cy - S, S * 2, S * 2);
    }

    // the beam's bright head
    const u = (t * (0.5 + c.full)) % 1;
    const ha = u * TAU;
    const hx = cx + S * Math.sin(m * ha + shake) * Math.cos(n * ha * 0.5);
    const hy = cy + S * Math.sin(n * ha) * Math.cos(m * ha * 0.5);
    const pr = Math.max(2, 3 * (1 + strike));
    const g = ctx.createRadialGradient(hx, hy, 0, hx, hy, pr * 6);
    g.addColorStop(0, `rgba(255,253,250,${0.6 + 0.35 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(hx, hy, pr * 6, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
