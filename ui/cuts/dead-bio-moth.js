// dead-bio-moth — a moth round a lamp. A moth keeps a fixed angle to the
// light it navigates by (it steers so the moon holds still in its eye), and
// round a near light that fixed angle draws an equiangular spiral — the
// logarithmic spiral whose tangent meets every radius at the same angle — so
// the moth spirals in, then darts away and comes again. The lamp is a bare
// bulb with a filament; the moth leaves a fading trail of its spiral path, and
// whirls faster as it nears the light, as angular momentum would have it. The
// mids set how wide it circles; on a drop the bulb flares and the spiral
// tightens into a bright whirl.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, u = Math.max(0, Math.min(e.full.length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// the moth's position at time τ: an equiangular spiral in, a dart back out
function flight(t, beatLen, lx, ly, Rmax, tight, drift) {
  const Tc = 6 * beatLen;                    // one approach + dart
  const u = ((t % Tc) + Tc) % Tc / Tc;
  const Rmin = Rmax * 0.09;
  const inFrac = 0.78, dartFrac = 0.22;
  let rad, th;
  if (u < inFrac) {
    const v = u / inFrac;
    rad = Rmax * Math.exp(-Math.log(Rmax / Rmin) * Math.pow(v, 0.9));
    th = TAU * 2.2 * v * tight;
  } else {
    const v = (u - inFrac) / dartFrac;
    rad = Rmin + (Rmax - Rmin) * Math.pow(v, 1.6);
    th = TAU * 2.2 * tight + (v - 0.5) * 0.5;
  }
  th += drift;
  return [lx + rad * Math.cos(th), ly + rad * Math.sin(th), rad];
}

export default {
  name: "dead-bio-moth",
  about: "a moth spiralling into a lamp on an equiangular spiral, darting away and returning; it whirls faster as it nears the light, and a drop makes the bulb flare",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const lx = w * 0.5, ly = h * 0.5;
    const Rmax = Math.min(w, h) * 0.42;
    const beatLen = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);
    const d = lastDrop(r, t);
    const flare = d && d.age < beatLen ? 1 - d.age / beatLen : 0;
    const tight = 1 + 1.6 * flare + 0.4 * c.mid;
    const drift = Math.sin(t * 0.11) * 0.7;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    // the lamp: a soft glow, a bulb, a filament
    const glowR = Rmax * (0.2 + 0.12 * strike + 0.5 * flare);
    const g = ctx.createRadialGradient(lx, ly, 0, lx, ly, glowR);
    g.addColorStop(0, "rgba(255,255,250,0.5)");
    g.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(lx, ly, glowR, 0, TAU); ctx.fill();
    ctx.strokeStyle = "rgba(255,255,252,0.8)";
    ctx.lineWidth = 1;
    ctx.beginPath(); ctx.arc(lx, ly, Rmax * 0.05, 0, TAU); ctx.stroke();
    ctx.strokeStyle = "rgba(255,255,250,0.85)";
    ctx.beginPath();
    for (let k = 0; k < 3; k++) {
      const y = ly + (k - 1) * Rmax * 0.02;
      ctx.moveTo(lx - Rmax * 0.028, y); ctx.lineTo(lx + Rmax * 0.028, y);
      ctx.lineTo(lx - Rmax * 0.028, y + Rmax * 0.011);
    }
    ctx.stroke();

    // the fading trail of the spiral path
    const TRAIL = 52;
    const window = 1.3;
    ctx.strokeStyle = `rgba(255,255,250,${0.65 + 0.3 * flare})`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let k = 0; k < TRAIL; k++) {
      const tau = t - window + (k / (TRAIL - 1)) * window;
      const [x, y] = flight(tau, beatLen, lx, ly, Rmax, tight, drift);
      if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.stroke();

    // the moth: a body, two fluttering wings, a little halo
    const [mx, my] = flight(t, beatLen, lx, ly, Rmax, tight, drift);
    const th = Math.atan2(my - ly, mx - lx);
    const flap = Math.sin(t * 34) * 0.5 + Math.sin(t * 13 + 1.7) * 0.3;
    ctx.fillStyle = "rgba(255,255,255,0.2)";
    ctx.beginPath(); ctx.arc(mx, my, 5.5, 0, TAU); ctx.fill();
    ctx.strokeStyle = "rgba(255,255,255,0.9)";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    ctx.moveTo(mx, my);
    ctx.lineTo(mx - Math.cos(th) * 4, my - Math.sin(th) * 4);
    const wing = 6.5 + flap * 3;
    ctx.moveTo(mx, my);
    ctx.lineTo(mx + Math.cos(th + 2.2 + flap * 0.4) * wing, my + Math.sin(th + 2.2 + flap * 0.4) * wing);
    ctx.moveTo(mx, my);
    ctx.lineTo(mx + Math.cos(th - 2.2 - flap * 0.4) * wing, my + Math.sin(th - 2.2 - flap * 0.4) * wing);
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
