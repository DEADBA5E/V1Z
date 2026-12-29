// dead-orbit-resonance — Pluto and Neptune's 3:2 resonance, in Neptune's frame.
//
// Pluto orbits the Sun twice for Neptune's three, and the two are locked: the
// resonant angle 3λ_Pluto − 2λ_Neptune − ϖ_Pluto does not circulate but
// librates, swinging back and forth about 180°, so conjunction always happens
// when Pluto is far from Neptune and the two never collide. Ride the frame that
// turns with Neptune and the planet sits still, the Sun circles it, and Pluto
// traces a two-lobed loop that never closes on itself, its librating swing the
// proof of the lock. Drawn true to the ratio. The lows deepen the libration,
// the highs sharpen Pluto's loop, the beat marks each libration's turning, a
// drop swings the libration wide. Light on nothing.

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

function lastDrop(r, t) {
  let out = null, n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

export default {
  name: "dead-orbit-resonance",
  about: "Pluto and Neptune's 3:2 resonance in Neptune's rotating frame: Neptune still, the Sun circling, Pluto tracing a two-lobed loop whose librating swing is the lock; the lows deepen it, a drop swings it wide",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const cx = w / 2, cy = h / 2;
    const beat = Math.pow(1 - c.phase, 2);

    // the frame turns with Neptune; Neptune is fixed to the right of the Sun.
    // Pluto librates about the anti-Neptune line, so its loop hangs to the left
    // of the Sun; the whole system is shifted right to centre that loop.
    const shift = Math.min(w, h) * 0.20;
    const RS = Math.min(w, h) * 0.13;                 // the Sun's little circle about the barycentre
    const RN = Math.min(w, h) * 0.20;                 // Neptune's distance, fixed right
    const RP = Math.min(w, h) * 0.40 * (0.94 + 0.1 * c.low); // Pluto's longer reach

    // mean motions: Neptune 1, Pluto 3/2 (the resonance). In Neptune's frame
    // Pluto's angle advances at nP−nN = 1/2 and librates about the anti-Neptune line.
    const nN = 1, nP = 1.5;
    const frame = -nN * t * 0.4;                       // the frame's own slow turn, for the eye
    // libration: the resonant swing, ±80°, deepened by the lows and by a drop
    let libAmp = (50 + 40 * c.low) * Math.PI / 180;
    if (d && d.age < 3 * (60 / r.bpm)) libAmp += (60 * Math.PI / 180) * (1 - d.age / (3 * (60 / r.bpm)));
    const libFreq = 0.5;
    const lib = libAmp * Math.sin(TAU * libFreq * t);
    // Pluto's angle in the rotating frame: it librates about π (opposite Neptune)
    const plutoTheta = Math.PI + lib + 0.5 * 0;        // locked about the anti-Neptune point
    const plutoR = RP * (1 + 0.12 * Math.sin(TAU * (nP / nN) * t * 0.4 + 1)); // a touch of eccentricity

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineJoin = ctx.lineCap = "round";

    // the barycentre and the Sun circling it
    const sunAng = frame + Math.PI;                    // the Sun opposite, circling
    const sunX = cx + shift + RS * Math.cos(sunAng), sunY = cy + RS * Math.sin(sunAng);
    const sg = ctx.createRadialGradient(sunX, sunY, 0, sunX, sunY, 8 + 7 * beat);
    sg.addColorStop(0, `rgba(255,255,248,${0.55 + 0.45 * beat})`);
    sg.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = sg;
    ctx.beginPath(); ctx.arc(sunX, sunY, 8 + 7 * beat, 0, TAU); ctx.fill();

    // Neptune, fixed to the right in this frame, glowing to balance Pluto's loop
    const nepX = cx + shift + RN, nepY = cy;
    const ng = ctx.createRadialGradient(nepX, nepY, 0, nepX, nepY, 10 + 6 * beat);
    ng.addColorStop(0, `rgba(255,252,248,${0.4 + 0.3 * beat})`);
    ng.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = ng;
    ctx.beginPath(); ctx.arc(nepX, nepY, 10 + 6 * beat, 0, TAU); ctx.fill();
    ctx.fillStyle = `rgba(255,250,244,${0.5 + 0.3 * c.high})`;
    ctx.beginPath(); ctx.arc(nepX, nepY, 3.5 + 1.5 * c.high, 0, TAU); ctx.fill();

    // Pluto's orbit circle, faint, centred on the Sun
    ctx.strokeStyle = `rgba(255,246,232,${0.10 + 0.08 * c.mid})`;
    ctx.lineWidth = 0.9;
    ctx.beginPath(); ctx.arc(sunX, sunY, RP, 0, TAU); ctx.stroke();

    // Pluto's two-lobed libration loop, traced over the resonant cycle
    ctx.beginPath();
    const STEPS = 220;
    for (let k = 0; k <= STEPS; k++) {
      const tk = t - (STEPS - k) * 0.05;                 // the recent past
      const lk = libAmp * Math.sin(TAU * libFreq * tk);
      const th = Math.PI + lk;
      const rk = RP * (1 + 0.12 * Math.sin(TAU * (nP / nN) * tk * 0.4 + 1));
      const px = sunX + rk * Math.cos(th), py = sunY + rk * Math.sin(th);
      k === 0 ? ctx.moveTo(px, py) : ctx.lineTo(px, py);
    }
    ctx.strokeStyle = `rgba(255,250,242,${0.3 + 0.28 * c.high})`;
    ctx.lineWidth = 1.3 + 1.4 * c.high;
    ctx.stroke();

    // the anti-Neptune line (the libration's centre), faint
    ctx.strokeStyle = `rgba(255,246,232,${0.08})`;
    ctx.lineWidth = 0.7;
    ctx.beginPath();
    ctx.moveTo(sunX + (RP * 1.1) * Math.cos(Math.PI), sunY + (RP * 1.1) * Math.sin(Math.PI));
    ctx.lineTo(sunX + (RP * 0.7) * Math.cos(Math.PI), sunY + (RP * 0.7) * Math.sin(Math.PI));
    ctx.stroke();

    // Pluto, bright, librating at the loop's head
    const px = sunX + plutoR * Math.cos(plutoTheta), py = sunY + plutoR * Math.sin(plutoTheta);
    const pr = 3 + 2.4 * c.full + 2.6 * beat;
    const g = ctx.createRadialGradient(px, py, 0, px, py, pr * 3);
    g.addColorStop(0, `rgba(255,255,250,${0.6 + 0.4 * beat})`);
    g.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(px, py, pr * 3, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
