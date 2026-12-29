// dead-laser-cone — a rotating cone of light through the haze.
//
// A beam fanned through a ring lens sweeps a cone of light; through haze the
// cone reads as a soft glowing trumpet bell, wide at its mouth and narrowing
// to the head. Here the cone turns slowly and the music plays its mouth: the
// bass opens the cone's half-angle, the mids precess its axis round the room,
// and the highs shimmer the bell. The kick tightens the cone to a pencil and
// lets it bloom back, and a drop spins the cone up and throws it wide. Light
// on nothing: only the cone's bell and its bright rim are drawn.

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
  name: "dead-laser-cone",
  about: "a rotating cone of light through haze: the bass opens its half-angle, the mids precess its axis, the highs shimmer the bell; the kick tightens it to a pencil, the drop throws it wide",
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

    // the head sits centre-frame; the cone's axis precesses with the mids
    const ox = w / 2, oy = h / 2;
    const precess = t * (0.12 + 0.35 * c.mid);
    const tilt = 0.4 * Math.sin(t * 0.09 + c.mid * 2);

    // the half-angle: the bass opens it; the kick tightens it to a pencil then
    // it blooms back; the drop throws it wide and spins it up
    let half = 0.18 + 0.5 * c.low;
    if (c.phase < 0.3) half *= 0.3 + 0.7 * (c.phase / 0.3);
    if (d && d.age < 2 * beat) half += 0.4 * Math.sin(Math.PI * Math.min(1, d.age / (2 * beat)));
    half = Math.max(0.05, Math.min(1.2, half));

    // the cone: drawn as a family of generator lines from the head, splayed at
    // the half-angle around the axis, so the bell reads as their envelope
    const reach = Math.hypot(w, h) * 0.9;
    const NG = 40;
    const ink = Math.min(1, 0.28 + 0.6 * c.full);
    const axis = precess + tilt;
    for (let k = 0; k < NG; k++) {
      const a = (k / NG) * TAU + precess;
      // a generator line on the cone: the axis direction plus the half-angle
      // out around it. project the cone direction onto the frame.
      const ca = Math.cos(half), sa = Math.sin(half);
      // the axis as a unit vector in the frame plane, precessing
      const ax = Math.cos(axis), ay = Math.sin(axis);
      // the generator direction: rotate the axis out by `half` around azimuth a
      // (orthographic: the out-of-plane part shortens the line)
      const dx = ax * ca - Math.sin(axis) * sa * Math.cos(a);
      const dy = ay * ca + Math.cos(axis) * sa * Math.cos(a);
      const len = reach * (0.6 + 0.4 * ca);
      // the bell shimmers with the highs
      const shimmer = 0.85 + 0.3 * c.high * Math.sin(a * 3 + t * (3 + 5 * c.high));
      const alpha = Math.min(1, (0.1 + 0.45 * c.low) * ink * shimmer + 0.03 * strike);
      ctx.strokeStyle = `rgba(255,248,238,${alpha})`;
      ctx.lineWidth = Math.max(0.6, 1.2 + 1.5 * strike);
      ctx.beginPath();
      ctx.moveTo(ox, oy);
      ctx.lineTo(ox + dx * len, oy + dy * len);
      ctx.stroke();
    }

    // the rim of the bell: an ellipse where the cone meets the haze at reach
    const rimR = reach * Math.sin(half) * 0.9;
    const rimSquash = Math.abs(Math.cos(tilt)) * 0.8 + 0.2;
    ctx.beginPath();
    for (let k = 0; k <= 64; k++) {
      const a = (k / 64) * TAU;
      const x = ox + Math.cos(axis) * reach * 0.6 * 0 + Math.cos(a) * rimR;
      const y = oy + Math.sin(a) * rimR * rimSquash;
      if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = `rgba(255,251,244,${Math.min(1, (0.35 + 0.55 * c.low) * (0.6 + 0.4 * strike))})`;
    ctx.lineWidth = Math.max(0.9, 1.6 + 2.4 * strike);
    ctx.stroke();

    // the head: a bright seed, flaring on the kick
    const pr = Math.max(2, 3 * (1 + 1.5 * strike));
    const g = ctx.createRadialGradient(ox, oy, 0, ox, oy, pr * 8);
    g.addColorStop(0, `rgba(255,253,250,${0.6 + 0.4 * strike})`);
    g.addColorStop(0.3, `rgba(255,249,240,${0.3 + 0.3 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(ox, oy, pr * 8, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
