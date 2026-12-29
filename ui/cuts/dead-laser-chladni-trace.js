// dead-laser-chladni-trace — a laser dot that traces the nodal lines, leaving a fading trail.
//
// Instead of the whole figure being drawn at once, a single beam dwells on
// the plate and walks its nodal lines, and what it has just passed keeps
// glowing for a moment before it fades: the figure is read off the
// persistence of the dot, not painted. The full figure hangs behind it as a
// faint ghost, and the bright wake shows which of its lines the beam is on
// now. The dot follows the zero set of a real square-plate mode pair — the
// (m,n)/(n,m) degenerate standing wave — and the pair morphs slowly through a
// cycle, so the line the dot is tracing is itself turning under it. The bass
// sets the dot's pace, the mids its dwell, and the highs make it stutter and
// slip. The kick re-fires the dot bright; a drop flings it forward a lap. The
// cycle is time's, so it traces in silence. Light on nothing: only the ghost
// figure, the dot and its fading wake are drawn.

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

// March a field over [-1,1]^2 and return zero-crossing segments in those
// coordinates, each a short piece oriented along its cell edge.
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

// Greedy nearest-neighbour: walk the scattered segment midpoints into one
// path, so the dot follows the lines rather than hopping across the frame.
function chain(points) {
  if (points.length === 0) return [];
  const used = new Array(points.length).fill(false);
  const order = [points[0]];
  used[0] = true;
  let cur = points[0];
  for (let k = 1; k < points.length; k++) {
    let best = -1, bd = Infinity;
    for (let i = 0; i < points.length; i++) {
      if (used[i]) continue;
      const dx = points[i][0] - cur[0], dy = points[i][1] - cur[1];
      const dist = dx * dx + dy * dy;
      if (dist < bd) { bd = dist; best = i; }
    }
    if (best < 0) break;
    used[best] = true;
    cur = points[best];
    order.push(cur);
  }
  return order;
}

const SEQ = [[1, 2], [2, 3], [3, 4], [2, 5], [3, 5], [2, 4], [1, 3], [2, 3]];

export default {
  name: "dead-laser-chladni-trace",
  about: "a laser dot tracing the nodal lines with a fading wake: the pair morphs slowly through a cycle, the bass sets the pace, the mids the dwell, the highs make it stutter; the drop flings it a lap",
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

    // the pair morphs slowly through the cycle; time drives it, the bands nudge it
    const span = barLen * 4;
    const ph = (t % span) / span;
    const i0 = Math.floor(t / span) % SEQ.length;
    const i1 = (i0 + 1) % SEQ.length;
    const ease = ph * ph * (3 - 2 * ph);
    const [m0, n0] = SEQ[i0], [m1, n1] = SEQ[i1];
    const shake = 0.35 * Math.sin(t * 1.6) + c.high * 0.3 * Math.sin(t * (3 + 4 * c.high));

    const f = (x, y) => (1 - ease) * field(m0, n0, x, y, shake) + ease * field(m1, n1, x, y, shake);

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.44;
    const N = 68;
    const segs = nodalSegments(f, N);

    // the ghost figure hangs faint behind the dot
    const cell = (S * 2) / N;
    ctx.beginPath();
    for (const [x0, y0, x1, y1] of segs) {
      ctx.moveTo(cx + x0 * S, cy + y0 * S);
      ctx.lineTo(cx + x1 * S, cy + y1 * S);
    }
    ctx.strokeStyle = `rgba(255,240,224,${0.07 + 0.06 * c.full})`;
    ctx.lineWidth = cell * 1.6;
    ctx.lineCap = "round";
    ctx.stroke();
    ctx.lineCap = "butt";

    // build one path through the figure for the dot to follow
    const mid = segs.map(([x0, y0, x1, y1]) => [(x0 + x1) / 2, (y0 + y1) / 2]);
    const P = chain(mid).map(([x, y]) => [cx + x * S, cy + y * S]);
    if (P.length > 1) {
      const cum = new Array(P.length);
      cum[0] = 0;
      for (let i = 1; i < P.length; i++) cum[i] = cum[i - 1] + Math.hypot(P[i][0] - P[i - 1][0], P[i][1] - P[i - 1][1]);
      const total = cum[P.length - 1];
      const at = (arc) => {
        const a = ((arc % total) + total) % total;
        let lo = 0, hi = P.length - 1;
        while (lo < hi) { const midIdx = (lo + hi + 1) >> 1; if (cum[midIdx] <= a) lo = midIdx; else hi = midIdx - 1; }
        if (lo >= P.length - 1) return P[P.length - 1];
        const segLen = cum[lo + 1] - cum[lo];
        const q = segLen > 1e-6 ? (a - cum[lo]) / segLen : 0;
        return [P[lo][0] + (P[lo + 1][0] - P[lo][0]) * q, P[lo][1] + (P[lo + 1][1] - P[lo][1]) * q];
      };

      // the dot's pace: the bass sets it, the drop flings it forward a lap
      const speed = S * (1.1 + 2.4 * c.low);
      let head = t * speed;
      if (d && d.age < beat * 0.6) head += total * Math.pow(1 - d.age / (beat * 0.6), 2) * 0.5;
      const step = speed / 60;
      const TRAIL = 80;
      const dwell = 0.5 + 0.7 * c.mid; // how long the wake hangs
      const slip = 0.5 + 2.5 * c.high;  // the highs make the dot stutter

      // the fading wake, drawn back from the head
      ctx.lineCap = "round";
      for (let k = TRAIL - 1; k >= 1; k--) {
        const p0 = at(head - k * step * slip);
        const p1 = at(head - (k - 1) * step * slip);
        const fade = Math.pow(1 - k / TRAIL, 1.4) * dwell;
        ctx.strokeStyle = `rgba(255,246,232,${Math.min(1, fade * (0.3 + 0.55 * c.full))})`;
        ctx.lineWidth = Math.max(0.5, 1.8 * (1 - k / TRAIL) + 0.3);
        ctx.beginPath(); ctx.moveTo(p0[0], p0[1]); ctx.lineTo(p1[0], p1[1]); ctx.stroke();
      }
      ctx.lineCap = "butt";

      // the bright head
      const hp = at(head);
      const pr = Math.max(2, 3 * (1 + strike));
      const g = ctx.createRadialGradient(hp[0], hp[1], 0, hp[0], hp[1], pr * 7);
      g.addColorStop(0, `rgba(255,253,250,${0.7 + 0.3 * strike})`);
      g.addColorStop(0.3, `rgba(255,249,240,${0.35 + 0.3 * strike})`);
      g.addColorStop(1, "rgba(255,246,232,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(hp[0], hp[1], pr * 7, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
