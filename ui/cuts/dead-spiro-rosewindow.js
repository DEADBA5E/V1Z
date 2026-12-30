// dead-spiro-rosewindow — the tracery of a gothic rose window.
//
// A rose window is one compass construction: a central oculus, and round it n
// petal circles all tangent to the oculus and to each other, held in an outer
// ring. If the oculus has radius a, each petal's radius is fixed by the
// tangency — the n petal centres sit on a circle of radius a + r and touch
// their neighbours, so 2(a + r)·sin(π/n) = 2r, which gives
//     r = a·sin(π/n) / (1 − sin(π/n))
// and the ring that encloses them is a + 2r. Here the lights set the number
// of petals, the window turns through the mids, the bass opens the oculus,
// the beat rings the petals, and a drop swings the whole window nearer before
// it settles. Light on nothing: the circles and their tracery, the scene
// through the open glass.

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastOf(r, t, kind) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (!kind || m.kind === kind) { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

const PETALS = [8, 12, 10, 16, 6, 14];

export default {
  name: "dead-spiro-rosewindow",
  about: "the tracery of a gothic rose window: n petals tangent to the oculus and each other, their radius fixed by the compass; the lights set the petals, the mids turn the window, a drop swings it near",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const drop = lastOf(r, t, "drop");
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) / 2;
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const n = PETALS[(drop ? drop.n + 1 : 0) % PETALS.length];
    const a = 0.5 + 0.5 * c.low;                 // the oculus opens with the bass
    const sn = Math.sin(TAU / (2 * n));          // sin(π/n)
    const rp = (a * sn) / (1 - sn);              // the petal radius, by tangency
    const ring = a + 2 * rp;                     // the enclosing ring
    const scale = (S * 0.9) / ring;
    const turn = t * (0.08 + 0.25 * c.mid);      // the window turns
    const settle = drop ? Math.min(1, drop.age / (1.2 * beat)) : 1;
    const near = 1 + 0.30 * Math.pow(1 - settle, 2) * (drop ? 1 : 0); // a drop swings it nearer

    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // the outer ring and the oculus
    ctx.strokeStyle = "rgba(255,253,248,0.5)";
    ctx.lineWidth = 1.1;
    ctx.beginPath();
    ctx.arc(cx, cy, ring * scale * near, 0, TAU);
    ctx.stroke();
    ctx.strokeStyle = "rgba(255,253,248,0.6)";
    ctx.beginPath();
    ctx.arc(cx, cy, a * scale * near, 0, TAU);
    ctx.stroke();

    // the petal circles and the spokes to their centres
    const pcx = new Float32Array(n), pcy = new Float32Array(n);
    for (let i = 0; i < n; i++) {
      const ang = turn + (i / n) * TAU;
      pcx[i] = cx + (a + rp) * Math.cos(ang) * scale * near;
      pcy[i] = cy + (a + rp) * Math.sin(ang) * scale * near;
    }
    ctx.strokeStyle = "rgba(255,253,248,0.42)";
    ctx.lineWidth = 0.9;
    ctx.beginPath();
    for (let i = 0; i < n; i++) {
      ctx.arc(pcx[i], pcy[i], rp * scale * near, 0, TAU);
    }
    ctx.stroke();
    ctx.strokeStyle = "rgba(255,253,248,0.22)";
    ctx.lineWidth = 0.7;
    ctx.beginPath();
    for (let i = 0; i < n; i++) {
      ctx.moveTo(cx, cy);
      ctx.lineTo(pcx[i], pcy[i]);
    }
    ctx.stroke();

    // the beat rings the petals: their arcs brighten at the beat
    const pulse = Math.pow(1 - c.phase, 2);
    ctx.globalCompositeOperation = "lighter";
    ctx.strokeStyle = `rgba(255,255,250,${0.5 * pulse})`;
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    for (let i = 0; i < n; i++) {
      ctx.arc(pcx[i], pcy[i], rp * scale * near, 0, TAU);
    }
    ctx.stroke();
    ctx.strokeStyle = `rgba(255,255,250,${0.4 * pulse})`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.arc(cx, cy, ring * scale * near, 0, TAU);
    ctx.stroke();
    ctx.globalCompositeOperation = "source-over";
  },
};
