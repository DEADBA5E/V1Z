// dead-laser-fan — a projector's fan of beams, spread by the kick.
//
// One head throws a fan of thin beams that sweep and spread. The fan lives at
// the back of the room and opens with the music: the full band sets how wide
// the beams splay, the kick snaps them open a touch, and the mids walk the
// fan's aim across the frame. The highs thin the beams to needles. On a drop
// the fan claps shut and reopens in a burst, the beams at their brightest.
// Light on nothing: only the beams and the haze they hang in are drawn.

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
  name: "dead-laser-fan",
  about: "a projector fan of thin beams: the full band splays them, the kick snaps them open, the mids walk the aim, the highs needle them; the drop claps it shut and reopens",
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

    // the head sits low and walks with the mids
    const ox = w * (0.5 + 0.16 * Math.sin(t * 0.11 + c.mid * 3));
    const oy = h * 0.76;

    // how wide the fan opens: the full band, plus a snap on the kick
    let open = 0.3 + 0.55 * c.full + 0.2 * strike;
    // the drop claps the fan shut, then it reopens over two bars
    if (d && d.age < 2 * beat) open *= 0.15 + 0.85 * Math.pow(d.age / (2 * beat), 1.5);
    open = Math.max(0.05, Math.min(1.4, open));

    const N = 13;
    const reach = Math.hypot(w, h) * 1.05;
    // the fan's base angle tilts slowly with the mids
    const base = -Math.PI / 2 + 0.4 * Math.sin(t * 0.09 + c.mid * 2);
    const needle = Math.max(0.6, 1.8 - 1.4 * c.high);

    for (let k = 0; k < N; k++) {
      const f = (k / (N - 1)) * 2 - 1;      // -1 .. 1 across the fan
      const ang = base + f * open;
      // each beam trembles a touch on its own clock, more with the highs
      const tremble = 0.02 * c.high * Math.sin(t * (3 + k * 0.7) + k * 9);
      const a2 = ang + tremble;
      const d2x = Math.cos(a2), d2y = Math.sin(a2);
      const xe = ox + d2x * reach, ye = oy + d2y * reach;
      const bright = (0.5 + 0.5 * Math.sin(k * 2.3 + t)) * (0.5 + 0.5 * strike);
      const core = Math.min(1, (0.4 + 0.6 * c.full) * (0.55 + 0.45 * bright) + 0.12 * strike);
      // the haze edge, then the bright core
      ctx.strokeStyle = `rgba(255,240,224,${core * 0.16})`;
      ctx.lineWidth = needle * 7;
      ctx.beginPath(); ctx.moveTo(ox, oy); ctx.lineTo(xe, ye); ctx.stroke();
      ctx.strokeStyle = `rgba(255,249,240,${core * 0.45})`;
      ctx.lineWidth = needle * 2.6;
      ctx.beginPath(); ctx.moveTo(ox, oy); ctx.lineTo(xe, ye); ctx.stroke();
      ctx.strokeStyle = `rgba(255,252,248,${core})`;
      ctx.lineWidth = needle;
      ctx.beginPath(); ctx.moveTo(ox, oy); ctx.lineTo(xe, ye); ctx.stroke();
    }

    // the aperture: a bright seed at the head, ringing on the kick
    const pr = Math.max(2, 3 * (1 + 1.4 * strike));
    const g = ctx.createRadialGradient(ox, oy, 0, ox, oy, pr * 9);
    g.addColorStop(0, `rgba(255,253,250,${0.65 + 0.35 * strike})`);
    g.addColorStop(0.3, `rgba(255,249,240,${0.3 + 0.3 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(ox, oy, pr * 9, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
