// dead-spiro-harmonograph — the rotary harmonograph plate, two pendulums
// swinging a pen while the paper turns beneath it.
//
// A rotary harmonograph (the Victorian instrument the plates were engraved
// with) lets two damped pendulums drive the pen's distance from the hub while
// the paper turns at a steady rate:
//     ρ(τ) = A·e^(−λ·τ) · ( sin(f₁·τ + p₁) + a·sin(f₂·τ + p₂) )
//     θ(τ) = ω·τ + b·e^(−λ·τ)·sin(f₃·τ + p₃)
// With f₁ and f₂ a small whole-number ratio of the turn the pen writes a
// rosette that never quite closes — the detune makes each sweep fall a little
// inside the last, so the plate tightens in on itself as the pendulums die.
// Each drop re-strikes the pendulums with a fresh voicing and the plate is
// drawn again; the lows swing it wide, the mids set how long it rings. Light
// on nothing: one hairline, the pen bright at its tip, the scene through the
// open plate.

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

function lastOf(r, t, kind) {
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (!kind || m.kind === kind) { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

const VOICE = [4, 6, 5, 7, 8, 3]; // f₁ in whole turns: the rosette's lobe count

export default {
  name: "dead-spiro-harmonograph",
  about: "a rotary harmonograph plate: two damped pendulums drive the pen while the paper turns, the rosette tightening in on itself; each drop re-strikes the pendulums with a fresh voicing",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const drop = lastOf(r, t, "drop");
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) / 2;
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    const idx = drop ? drop.n : 0;
    const struck = drop ? drop.t : 0;
    const age = Math.max(0, t - struck);

    const k1 = VOICE[idx % VOICE.length];
    const k2 = k1 + 2;                              // the detune that drifts the petals
    const om = TAU / (2.0 * beat);                  // one turn of the paper every 2 beats
    const amp = S * (0.72 + 0.22 * c.low);          // the lows swing it wide
    const lam = 0.14 + 0.18 * c.mid;                // the mids set how long it rings
    const p1 = hash(idx * 3 + 1) * TAU;
    const p2 = hash(idx * 3 + 2) * TAU;
    const p3 = hash(idx * 3 + 3) * TAU;

    // ring out until the swing is spent (e^-4), leaving the hub open
    const T = Math.min(age, 4 / lam);
    const n = Math.max(120, Math.min(2600, Math.floor(T * 210)));

    ctx.lineCap = "round";
    ctx.lineJoin = "round";
    ctx.strokeStyle = "rgba(255,253,248,0.62)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    let px = 0, py = 0;
    for (let i = 0; i <= n; i++) {
      const tau = (i / n) * T;
      const decay = Math.exp(-lam * tau);
      const rho = amp * decay * (Math.sin(k1 * om * tau + p1) + 0.55 * Math.sin(k2 * om * tau + p2));
      const th = om * tau + 0.30 * decay * Math.sin(k2 * 1.5 * om * tau + p3);
      px = cx + rho * Math.cos(th);
      py = cy + rho * Math.sin(th);
      if (i === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py);
    }
    ctx.stroke();

    // the bright pen at the tip, flaring on the beat
    const flare = 1 + 1.4 * Math.pow(1 - c.phase, 2);
    ctx.globalCompositeOperation = "lighter";
    ctx.fillStyle = "rgba(255,255,250,0.92)";
    ctx.beginPath();
    ctx.arc(px, py, 2.0 * flare, 0, TAU);
    ctx.fill();

    // a drop re-strikes: a bright ring of ink runs out from the hub
    if (drop && drop.age < 1.3 * beat) {
      const p = drop.age / (1.3 * beat);
      ctx.strokeStyle = `rgba(255,255,252,${0.6 * Math.pow(1 - p, 2)})`;
      ctx.lineWidth = 1.4;
      ctx.beginPath();
      ctx.arc(cx, cy, S * 0.5 * Math.pow(p, 0.5), 0, TAU);
      ctx.stroke();
    }
    ctx.globalCompositeOperation = "source-over";
  },
};
