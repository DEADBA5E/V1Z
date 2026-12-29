// dead-flash-machcone — the Mach cone a body throws when it outruns its own
// sound: two oblique shocks from its nose, their half-angle the arcsine of
// one over the Mach number. Here a jet crosses the frame and its cone flashes
// on every beat; the fuller the track, the faster the jet and the narrower the
// cone, and a drop slams it wide to near the sonic limit. Light on nothing, so
// only the V of the cone sits over MilkDrop.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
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
  name: "dead-flash-machcone",
  about: "the Mach cone of a body outrunning its sound: the full track sets the Mach number and the cone's half-angle, each beat flashes it, a drop slams it wide",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;

    // one crossing every four beats; the cone is always a little lit
    const T = 4 * beatLen;
    const u = (t / T) % 1;
    const env = 0.35 + 0.65 * Math.sin(Math.PI * u);
    const xa = w * (0.08 + 0.84 * u);
    const ya = h * 0.5;

    // Mach number from the full band; a drop throws it toward the sonic limit
    let M = 1.18 + 2.5 * c.full;
    if (d && d.age < beatLen) M = Math.min(4, M + (1 - d.age / beatLen) * 1.6);
    const s = 1 / M;                       // sin(mu)
    const cm = Math.sqrt(1 - s * s);       // cos(mu)

    const hit = 0.14 + 0.86 * Math.exp(-c.phase * 1.7);
    const L = Math.min(w, h) * 0.62 * env * (0.6 + 0.4 * c.full);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    // the two oblique shocks, strongest at the nose and falling away behind
    for (const sy of [-1, 1]) {
      const ex = xa - L * cm, ey = ya - L * s * sy;
      ctx.strokeStyle = `rgba(255,250,240,${0.25 * hit * env})`;
      ctx.lineWidth = 5;
      ctx.beginPath(); ctx.moveTo(xa, ya); ctx.lineTo(ex, ey); ctx.stroke();
      ctx.strokeStyle = `rgba(255,253,246,${0.7 * hit * env})`;
      ctx.lineWidth = 1.8;
      ctx.beginPath(); ctx.moveTo(xa, ya); ctx.lineTo(ex, ey); ctx.stroke();
      ctx.strokeStyle = `rgba(255,255,250,${0.95 * hit * env})`;
      ctx.lineWidth = 1.1;
      ctx.beginPath(); ctx.moveTo(xa, ya); ctx.lineTo(xa - L * cm * 0.6, ya - L * s * sy * 0.6); ctx.stroke();
    }

    // the nose's flash on the beat
    const nr = Math.min(w, h) * 0.06 * (1 + 0.5 * hit);
    const g = ctx.createRadialGradient(xa, ya, 0, xa, ya, nr);
    g.addColorStop(0, `rgba(255,255,250,${0.95 * hit * env})`);
    g.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g;
    ctx.beginPath();
    ctx.arc(xa, ya, nr, 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
