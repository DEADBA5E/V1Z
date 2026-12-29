// dead-scope-spiral — a spiral scan: the beam writes one turn a beat, its
// radius the waveform, the groove unwinding as the oldest turns slide inward.
//
// The signal's harmonics ripple the radius as the spiral turns — the bass a
// single bulge each turn, the mids two, the highs four — so the groove's edge
// is the spectrum unrolled. The newest turn at the outside edge burns bright
// and the older turns dim as they recede; a drop throws the whole spiral out
// wider.

const TAU = Math.PI * 2;

function band(r, t, key) {
  const e = r.energy;
  const u = Math.max(0, Math.min(e[key].length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e[key].length - 1, i + 1), f = u - i;
  return e[key][i] + (e[key][j] - e[key][i]) * f;
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-scope-spiral",
  about: "a spiral scan: the beam writes one turn a beat with the waveform as its radius, the spectrum unrolled along the groove",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const len = 60 / r.bpm;

    const low = band(r, t, "low"), mid = band(r, t, "mid"), high = band(r, t, "high");
    const full = (low + mid + high) / 3;
    const drop = lastDrop(r, t);
    const surge = drop ? Math.max(0, 1 - drop.age / len) : 0;

    const S = Math.min(w, h) * 0.055;
    const R0 = Math.min(w, h) * 0.05;
    const TURNS = 5;
    const depth = S * 0.9 * (1 + 0.4 * surge);
    const theta = TAU * (t / len);        // the beam's absolute angle

    // the radius wiggles with the spectrum as the spiral turns
    const ripple = (th) => low * Math.sin(th) + 0.6 * mid * Math.sin(2 * th + 0.5) + 0.5 * high * Math.sin(4 * th + 1);

    // turnsBack 0 at the outer, newest edge; TURNS at the inner, oldest
    const pt = (tb) => {
      const ph = theta - tb * TAU;
      const rad = R0 + S * (TURNS - tb) + depth * ripple(ph);
      return [cx + rad * Math.cos(ph), cy + rad * Math.sin(ph)];
    };

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the older turns, dim, sliding inward
    const N = 90;
    ctx.beginPath();
    for (let i = 0; i <= TURNS * N; i++) {
      const tb = TURNS - i / N;
      const [x, y] = pt(tb);
      i ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
    }
    ctx.strokeStyle = `rgba(255,250,240,${0.18 + 0.14 * full})`;
    ctx.lineWidth = Math.max(0.7, 1 + 1.1 * high);
    ctx.stroke();

    // the newest turn burns bright
    ctx.beginPath();
    for (let i = 0; i <= N; i++) {
      const tb = 1 - i / N;
      const [x, y] = pt(tb);
      i ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
    }
    ctx.strokeStyle = `rgba(255,253,248,${0.44 + 0.36 * full + 0.25 * surge})`;
    ctx.lineWidth = Math.max(0.9, 1.3 + 1.8 * high);
    ctx.stroke();

    // the writing beam at the outer edge
    const [bx, by] = pt(0);
    ctx.fillStyle = `rgba(255,255,254,${0.6 + 0.4 * full})`;
    ctx.beginPath();
    ctx.arc(bx, by, Math.max(1.4, 2 + 3 * high), 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
