// dead-nodal-ring — a ring ringing in a bending mode, drawn as its rosette.
//
// A thin ring vibrating in its n-th bending mode moves radially by u_r(θ) =
// A·cos(nθ)·cos(ω_n t) and tangentially by −(A/n)·sin(nθ)·cos(ω_n t) to keep
// its length; the n points where the ring never moves are its nodes. Drawn
// here as the ring itself: one closed glowing curve that breathes into an
// n-lobed rosette about those pinned nodes. The bass picks n (the number of
// lobes), the mids how hard it rings, and the ring swings at a single watchable
// beat so no mode strobes (its true natural frequencies scale as
// n(n²−1)/√(n²+1)). A drop strikes a high mode. Light on nothing.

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

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-nodal-ring",
  about: "a ring ringing in a bending mode: one closed curve breathing into an n-lobed rosette about its pinned nodes; the bass picks n, a drop strikes a high mode",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.40;

    // the mode: n lobes from the bass; a drop strikes a high one
    let n = Math.max(2, Math.min(7, 2 + Math.round(c.low * 5)));
    let flash = 0;
    if (d && d.age < beat * 2) {
      n = 6;
      flash = Math.pow(1 - d.age / (beat * 2), 2);
    }

    // a single watchable swing, tied to the beat so no mode strobes
    const omega = TAU * (r.bpm / 60) * 0.75;
    const osc = Math.cos(omega * t);
    const A = R * (0.15 + 0.13 * c.mid) * (1 + 2.2 * flash);
    const env = Math.min(1, 0.45 + 0.55 * c.full + 0.4 * flash);

    // the ring as a closed curve with radial + tangential displacement, at a
    // given swing; its extremes are drawn faint so the rosette always reads
    const S = 240;
    const ringCurve = (o) => {
      const pts = new Array(S);
      for (let i = 0; i < S; i++) {
        const th = (i / S) * TAU;
        const cs = Math.cos(n * th), sn = Math.sin(n * th);
        const rr = R + A * cs * o;
        const tt = th - (A / (R * n)) * sn * o;
        pts[i] = [cx + rr * Math.cos(tt), cy + rr * Math.sin(tt)];
      }
      return pts;
    };
    const draw = (pts, lw, a) => {
      ctx.beginPath();
      ctx.moveTo(pts[0][0], pts[0][1]);
      for (let i = 1; i < S; i++) ctx.lineTo(pts[i][0], pts[i][1]);
      ctx.closePath();
      ctx.strokeStyle = `rgba(255,250,242,${a})`;
      ctx.lineWidth = lw;
      ctx.lineJoin = "round";
      ctx.stroke();
    };
    draw(ringCurve(1), 2.0, 0.10 * env);
    draw(ringCurve(-1), 2.0, 0.10 * env);
    draw(ringCurve(osc), 4.6, 0.14 * env);
    draw(ringCurve(osc), 1.6, 0.8 * env);

    // the rest circle, faint, so the breathing reads against a still circle
    ctx.strokeStyle = `rgba(255,246,232,${0.10 + 0.08 * c.full})`;
    ctx.lineWidth = 1.0;
    ctx.beginPath(); ctx.arc(cx, cy, R, 0, TAU); ctx.stroke();

    // the pinned nodes: the n points the ring never leaves
    ctx.fillStyle = `rgba(255,255,250,${0.5 + 0.4 * strike})`;
    ctx.beginPath();
    for (let k = 0; k < n; k++) {
      const th = (Math.PI / n) * (k + 0.5);
      const x = cx + R * Math.cos(th), y = cy + R * Math.sin(th);
      ctx.moveTo(x + 2.0, y); ctx.arc(x, y, 2.0, 0, TAU);
    }
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
