// dead-laser-tunnel — the scan tunnel: rings of light rushing at the eye.
//
// A beam scanned in a circle and shot down a hazy room reads as a ring; do it
// again a little wider each pass and the rings string out into a tunnel. Here
// the tunnel breathes with the music: the full band pushes the rings at the
// eye, the kick fires a fresh bright ring from the vanishing point, and the
// mids and highs slowly twist and wobble the tunnel's bore. A drop slams the
// whole tunnel in at once. Light on nothing: only the rings are drawn.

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

export default {
  name: "dead-laser-tunnel",
  about: "a scan tunnel of rings rushing at the eye: the full band pushes them, the kick fires a fresh bright ring, the mids and highs twist the bore; the drop slams the tunnel in",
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
    const R = Math.min(w, h) * 0.62;
    const twist = t * (0.1 + 0.3 * c.mid) + c.mid;
    const wob = c.high;

    // the drop slams the tunnel in: every ring lurches toward the eye at once
    let slam = 0;
    if (d && d.age < beat) slam = Math.pow(1 - d.age / beat, 2);

    // the rings: a string of them marching from the vanishing point outward.
    // depth z in (0,1]; a ring's screen radius is R/z, so small z is far.
    const N = 22;
    const push = t * (0.25 + 0.5 * c.full) + slam * 1.5;
    for (let k = 0; k < N; k++) {
      // rings are born at the far end and rush out; the newest rings (fired on
      // the kick) are the brightest
      let z = ((k / N + push) % 1);
      if (z <= 0.002) continue;
      const rad = R / (0.12 + z * 1.2);
      if (rad > Math.hypot(w, h)) continue;
      const fade = Math.min(1, z * 2.6) * Math.pow(1 - z * 0.35, 1.4);
      const alpha = Math.min(1, (0.22 + 0.7 * c.full) * fade + 0.06 * strike);
      // each ring wobbles off-circular with the highs, and twists with the mids
      ctx.beginPath();
      const M = 72;
      for (let j = 0; j <= M; j++) {
        const a = (j / M) * TAU + twist * (1 - z);
        const rr = rad * (1 + wob * 0.06 * Math.sin(6 * a + t * 3 + k));
        const x = cx + Math.cos(a) * rr, y = cy + Math.sin(a) * rr;
        if (j === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      const lw = Math.max(0.6, (1 - z * 0.55) * (2 + 3.5 * strike) + z * 3.5);
      // a soft haze ring under the bright core ring
      ctx.strokeStyle = `rgba(255,240,224,${alpha * 0.35})`;
      ctx.lineWidth = lw * 3;
      ctx.stroke();
      ctx.strokeStyle = `rgba(255,251,244,${alpha})`;
      ctx.lineWidth = lw;
      ctx.stroke();
    }

    // the vanishing point: a bright throat that flares on the kick
    const pr = Math.max(1.5, 3 + 7 * strike + 10 * slam);
    const g = ctx.createRadialGradient(cx, cy, 0, cx, cy, pr * 5);
    g.addColorStop(0, `rgba(255,253,250,${0.55 + 0.45 * strike + 0.3 * slam})`);
    g.addColorStop(0.3, `rgba(255,249,240,${0.3 + 0.3 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(cx, cy, pr * 5, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
