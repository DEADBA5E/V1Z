// dead-orbit-lissajous-orbit — an oscilloscope orbit, a Lissajous figure in phosphor.
//
// Two pure tones, one on the X plates, one on the Y, in a small whole-number
// ratio: the cathode ray draws a Lissajous figure, the orbit of a point whose
// two coordinates oscillate independently — the simplest orbit that is not a
// circle, and the curves an orbital path projects to. Here it is a real
// oscilloscope: the electron beam sweeps the figure over and over, the phosphor
// glowing where the beam has lately been and fading behind it, so the curve is
// a ribbon of decaying light with the bright beam at its head. The ratio is the
// music's: 3:2, the perfect fifth, but the low band detunes it a hair so the
// figure slowly precesses; the highs brighten the beam, the beat fires a burst
// of brightness, a drop slips the phase a quarter-turn and the figure turns
// inside out. Light on nothing: the unlit phosphor is transparent.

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
  name: "dead-orbit-lissajous-orbit",
  about: "an oscilloscope orbit: a 3:2 Lissajous in decaying phosphor, the electron beam sweeping it with a bright head; the lows detune it into a slow precession, a drop slips the phase a quarter-turn",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const cx = w / 2, cy = h / 2;
    const beat = Math.pow(1 - c.phase, 2);

    // the ratio 3:2 (the perfect fifth); the lows detune it a hair so the
    // figure slowly precesses, and a drop slips the phase by a quarter-turn
    const detune = 0.06 * (c.low - 0.5);
    const AX = 3, AY = 2;
    let phase = Math.PI / 2 * 0.0;
    if (d) phase += d.n * (TAU / 4) + (d.age < 0.8 ? (TAU / 4) * Math.min(1, d.age / 0.8) : 0);

    const ax = w * 0.36 * (0.9 + 0.2 * c.low);
    const ay = h * 0.38 * (0.9 + 0.2 * c.mid);

    // the sweep: the beam runs the figure many times a second
    const sweep = t * (1.1 + 0.9 * c.full);
    const head = (sweep % 1) * TAU;       // where the beam is, in parameter
    // one full figure is parameter 0..2π (since 3 and 2 share no factor)
    const FIG = TAU;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineJoin = ctx.lineCap = "round";

    const P = (th) => {
      const x = cx + ax * Math.sin(AX * th * (1 + detune) + phase);
      const y = cy + ay * Math.sin(AY * th);
      return [x, y];
    };

    // the phosphor ribbon: the figure drawn behind the beam, fading with age.
    // A few sweeps' worth of trail, the newest brightest.
    const SWEEPS = 1.6;                    // sweeps held in the phosphor
    const SEG = 300;
    // the tail: dim
    ctx.beginPath();
    for (let k = 0; k <= SEG; k++) {
      const th = head - SWEEPS * FIG + (k / SEG) * (SWEEPS * FIG);
      const p = P(th);
      k === 0 ? ctx.moveTo(p[0], p[1]) : ctx.lineTo(p[0], p[1]);
    }
    ctx.strokeStyle = `rgba(255,246,236,${0.10 + 0.09 * c.mid})`;
    ctx.lineWidth = 0.9 + 0.8 * c.high;
    ctx.stroke();
    // the head: the most recent third of a sweep, bright
    ctx.beginPath();
    const HSEG = 130;
    for (let k = 0; k <= HSEG; k++) {
      const th = head - FIG * 0.33 + (k / HSEG) * (FIG * 0.33);
      const p = P(th);
      k === 0 ? ctx.moveTo(p[0], p[1]) : ctx.lineTo(p[0], p[1]);
    }
    ctx.strokeStyle = `rgba(255,251,244,${0.36 + 0.34 * c.high + 0.2 * beat})`;
    ctx.lineWidth = 1.6 + 1.6 * c.high;
    ctx.stroke();

    // the electron beam's bright point at the head
    const hp = P(head);
    const br = 3 + 2.4 * c.full + 3 * beat;
    const g = ctx.createRadialGradient(hp[0], hp[1], 0, hp[0], hp[1], br * 3.4);
    g.addColorStop(0, `rgba(255,255,252,${0.65 + 0.35 * beat})`);
    g.addColorStop(0.4, `rgba(255,250,240,${0.28 + 0.2 * c.high})`);
    g.addColorStop(1, "rgba(255,240,220,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(hp[0], hp[1], br * 3.4, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
