// dead-frame-shutter — a focal-plane shutter, fired by the drop.
//
// A focal-plane shutter is two curtains: the first opens the frame, the
// second follows it across, and the exposure is the slit between them. The
// curtains run at constant velocity; the slit width is the shutter speed.
// Here the drop fires the frame: the slit — a band of light — crosses the
// picture in exactly one beat (a 1/(tempo) shutter), its direction winding
// 90° each drop. Before the exposure the mirror slaps up: the furniture
// shudders for a fraction of a second, as a reflex body does.
//
// Between drops the body is quiet but alive: the wind-on lever sweeps and
// returns each beat, the frame-counter dial clicks one notch a beat, and the
// shutter-speed dial steps its marker every phrase.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, bar: find(bars), low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastOf(r, t, kind) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (!kind || m.kind === kind) { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

// a mechanical click: fast in, spring settle
const click = (p) => {
  if (p >= 1) return 1;
  const s = Math.min(1, p * 3.2);
  const e = 1 - Math.pow(1 - s, 3);
  return e + (p < 1 ? 0.14 * Math.sin(p * 9) * (1 - p) : 0);
};

export default {
  name: "dead-frame-shutter",
  about: "a focal-plane shutter fired by the drop: the slit of light crosses in one beat, winding 90° each time; the wind-on lever and frame counter tick the beats between",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastOf(r, t, "drop");
    const phrase = lastOf(r, t, "phrase");
    const mn = Math.min(w, h);
    const beatLen = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const strike = Math.pow(1 - c.phase, 2);
    const quiet = 0.34 + 0.30 * strike + 0.14 * c.full;

    // --- the film gate: the aperture the shutter exposes, always drawn ---
    // Its edge breathes on the beat; the corner registration marks and the
    // centre crosshair are the ground glass's own furniture.
    const gateIn = mn * 0.045;
    const gx = gateIn, gy = gateIn, gw = w - 2 * gateIn, gh = h - 2 * gateIn;
    ctx.strokeStyle = `rgba(255,250,242,${0.30 + 0.26 * strike + 0.14 * c.full})`;
    ctx.lineWidth = 1.3;
    ctx.strokeRect(gx, gy, gw, gh);
    ctx.strokeStyle = `rgba(255,255,250,${0.34 + 0.42 * strike})`;
    ctx.lineWidth = 1.2;
    ctx.lineCap = "round";
    ctx.beginPath();
    const tick = mn * 0.020;
    for (const sx of [1, -1]) for (const sy of [1, -1]) {
      const X = sx > 0 ? gx : gx + gw, Y = sy > 0 ? gy : gy + gh;
      ctx.moveTo(X + sx * tick, Y); ctx.lineTo(X, Y); ctx.lineTo(X, Y + sy * tick);
    }
    const clen = mn * 0.018;
    ctx.moveTo(w / 2 - clen, h / 2); ctx.lineTo(w / 2 + clen, h / 2);
    ctx.moveTo(w / 2, h / 2 - clen); ctx.lineTo(w / 2, h / 2 + clen);
    ctx.stroke();

    // the two curtains at rest: a horizontal-travel shutter's edges, metering
    // the light — the slit between them hunts with the low band, so the
    // camera's exposure keeps adjusting while it waits for the drop
    const met = mn * 0.16 * (0.25 + 0.75 * c.low);
    const lx = gx + met, rx = gx + gw - met;
    ctx.strokeStyle = `rgba(255,248,240,${0.34 + 0.20 * strike + 0.14 * c.low})`;
    ctx.lineWidth = 1.6;
    ctx.beginPath();
    ctx.moveTo(lx, gy); ctx.lineTo(lx, gy + gh);
    ctx.moveTo(rx, gy); ctx.lineTo(rx, gy + gh);
    ctx.stroke();

    // the mirror slap: the furniture shudders just after the drop fires
    let shakeX = 0, shakeY = 0;
    if (d && d.age < 0.35) {
      const a = d.age;
      shakeX = 1.6 * Math.exp(-14 * a) * Math.sin(TAU * 21 * a);
      shakeY = 1.2 * Math.exp(-14 * a) * Math.cos(TAU * 17 * a);
    }

    ctx.save();
    ctx.translate(shakeX, shakeY);

    // --- the wind-on lever, top right: a sweep and a spring return each beat
    {
      const px = w - mn * 0.075, py = mn * 0.075, rl = mn * 0.070;
      const sweep = c.phase < 0.30 ? click(c.phase / 0.30) : Math.max(0, 1 - (c.phase - 0.30) / 0.55);
      const ang = -0.5 + 0.85 * sweep;   // radians off the top edge
      // the lever's sweep path, a faint arc, so its travel reads even when
      // the lever itself is at one end
      ctx.strokeStyle = `rgba(255,250,242,${quiet * 0.5})`;
      ctx.lineWidth = 1;
      ctx.beginPath(); ctx.arc(px, py, rl, -0.5, -0.5 + 0.85); ctx.stroke();
      ctx.strokeStyle = `rgba(255,250,242,${quiet})`;
      ctx.lineWidth = 2.4;
      ctx.lineCap = "round";
      ctx.beginPath();
      ctx.moveTo(px, py);
      ctx.lineTo(px + rl * Math.cos(ang), py + rl * Math.sin(ang));
      ctx.stroke();
      ctx.fillStyle = `rgba(255,255,250,${quiet + 0.2})`;
      ctx.beginPath(); ctx.arc(px + rl * Math.cos(ang), py + rl * Math.sin(ang), 2.6, 0, TAU); ctx.fill();
      ctx.beginPath(); ctx.arc(px, py, 2, 0, TAU); ctx.fill();
    }

    // --- the frame counter, bottom right: a notched dial, one click a beat
    {
      const px = w - mn * 0.075, py = h - mn * 0.075, rr = mn * 0.036;
      const steps = 8;
      const rot = ((c.beat % steps) + click(Math.min(1, c.phase * 2.4))) * (TAU / steps);
      ctx.strokeStyle = `rgba(255,250,242,${quiet})`;
      ctx.lineWidth = 1.2;
      ctx.beginPath(); ctx.arc(px, py, rr, 0, TAU); ctx.stroke();
      ctx.beginPath();
      for (let k = 0; k < steps; k++) {
        const a = rot + k * (TAU / steps);
        const l = k === 0 ? 1.9 : 1;
        ctx.moveTo(px + rr * 0.62 * Math.cos(a), py + rr * 0.62 * Math.sin(a));
        ctx.lineTo(px + (rr * 0.62 + 3.2 * l) * Math.cos(a), py + (rr * 0.62 + 3.2 * l) * Math.sin(a));
      }
      ctx.stroke();
      // the counter window mark
      ctx.strokeStyle = `rgba(255,255,250,${quiet + 0.25})`;
      ctx.beginPath();
      ctx.moveTo(px - 4, py - rr - 3.5); ctx.lineTo(px + 4, py - rr - 3.5);
      ctx.stroke();
    }

    // --- the shutter-speed dial, top left: its marker steps each phrase
    {
      const px = mn * 0.075, py = mn * 0.075, rr = mn * 0.036;
      const speeds = 6;
      const on = (phrase ? phrase.n : 0) % speeds;
      ctx.strokeStyle = `rgba(255,250,242,${quiet * 0.9})`;
      ctx.lineWidth = 1.2;
      ctx.beginPath(); ctx.arc(px, py, rr, 0, TAU); ctx.stroke();
      for (let k = 0; k < speeds; k++) {
        const a = -TAU / 4 + k * (TAU / speeds);
        const lit = k === on;
        ctx.strokeStyle = lit ? `rgba(255,255,252,${0.55 + 0.35 * strike})` : `rgba(255,248,240,${quiet * 0.6})`;
        ctx.lineWidth = lit ? 1.8 : 1;
        ctx.beginPath();
        ctx.moveTo(px + rr * 0.66 * Math.cos(a), py + rr * 0.66 * Math.sin(a));
        ctx.lineTo(px + rr * Math.cos(a), py + rr * Math.sin(a));
        ctx.stroke();
      }
    }

    ctx.restore();

    // --- the exposure: the slit crossing, one beat long, constant velocity
    if (d && d.age < beatLen * 1.05) {
      const dir = d.n % 4;   // 0: left to right, 1: top to bottom, 2: right to left, 3: bottom to top
      const travel = dir % 2 === 0 ? w : h;
      const slit = travel * 0.09;
      const u = Math.min(1, d.age / beatLen);   // constant velocity, as curtains are
      const pos = -slit + u * (travel + 2 * slit);
      const ang = [0, Math.PI / 2, Math.PI, -Math.PI / 2][dir];
      ctx.save();
      ctx.translate(w / 2, h / 2);
      ctx.rotate(ang);
      const L = dir % 2 === 0 ? h : w;   // the slit's length across the frame
      const x0 = -travel / 2 + pos;
      // the soft band between the curtains
      const g = ctx.createLinearGradient(x0 - slit, 0, x0 + slit, 0);
      const peak = 0.34 + 0.2 * c.full;
      g.addColorStop(0, "rgba(255,251,244,0)");
      g.addColorStop(0.5, `rgba(255,251,244,${peak})`);
      g.addColorStop(1, "rgba(255,251,244,0)");
      ctx.fillStyle = g;
      ctx.fillRect(x0 - slit, -L / 2, slit * 2, L);
      // the two curtain edges: the first curtain's edge ahead, the second behind
      ctx.strokeStyle = `rgba(255,255,252,${0.55 + 0.3 * strike})`;
      ctx.lineWidth = 1.4;
      ctx.beginPath();
      ctx.moveTo(x0 - slit, -L / 2); ctx.lineTo(x0 - slit, L / 2);
      ctx.moveTo(x0 + slit, -L / 2); ctx.lineTo(x0 + slit, L / 2);
      ctx.stroke();
      ctx.restore();
    }

    // the curtains' rest line lingers after the exposure
    if (d && d.age >= beatLen * 0.9 && d.age < beatLen * 5) {
      const fade = 1 - (d.age - beatLen * 0.9) / (beatLen * 4.1);
      const dir = d.n % 4;
      ctx.strokeStyle = `rgba(255,250,242,${0.20 * fade})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      if (dir === 0) { ctx.moveTo(w - 1, 0); ctx.lineTo(w - 1, h); }
      else if (dir === 1) { ctx.moveTo(0, h - 1); ctx.lineTo(w, h - 1); }
      else if (dir === 2) { ctx.moveTo(1, 0); ctx.lineTo(1, h); }
      else { ctx.moveTo(0, 1); ctx.lineTo(w, 1); }
      ctx.stroke();
    }
  },
};
