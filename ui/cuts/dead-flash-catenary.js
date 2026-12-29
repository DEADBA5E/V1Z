// dead-flash-catenary — the catenary, the curve a chain hangs in when only its
// own weight pulls it: the one curve that balances every link's pull. Here a
// chain hangs across the frame, and every beat plucks it, a pulse of the pluck
// running down the chain and back, bouncing off its ends; the lows pluck it
// hard, a drop strikes it like a hammer. Light on nothing, so only the chain
// and its running wave sit over MilkDrop.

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
  name: "dead-flash-catenary",
  about: "a hanging chain (the catenary) plucked on every beat: a pulse runs down it and bounces off the ends; the lows pluck hard, a drop strikes it like a hammer",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;

    const x0 = w * 0.08, x1 = w * 0.92, xm = w * 0.5;
    const acat = w * 0.42;
    const y0 = h * 0.20;
    const cat = (x) => y0 + acat * (Math.cosh((x0 - xm) / acat) - Math.cosh((x - xm) / acat));

    const speed = w * 0.45;
    const sig = w * 0.05;
    const pluckX = w * 0.30;
    const reflect = (x) => { while (x > x1) x = 2 * x1 - x; while (x < x0) x = 2 * x0 - x; return x; };

    // gather the travelling pulses: one each way from every recent pluck
    const pulses = [];
    const addPulse = (t0, amp, from) => {
      const age = t - t0;
      if (age < 0 || age > 2.2) return;
      const a2 = amp * Math.exp(-age * 1.6);
      if (a2 < 0.004) return;
      pulses.push({ x: reflect(from + speed * age), a: a2 });
      pulses.push({ x: reflect(from - speed * age), a: a2 });
    };
    const pluckAmp = h * 0.10 * (0.6 + 0.8 * c.low);
    for (let b = Math.max(0, c.beat - 4); b <= c.beat; b++) addPulse(r.beats[b], pluckAmp, pluckX);
    if (d && d.age < beatLen) addPulse(d.t, h * 0.12, w * 0.5);

    const hit = 0.14 + 0.86 * Math.exp(-c.phase * 1.7);
    const disp = (x) => {
      let v = 0;
      for (const p of pulses) v += p.a * Math.exp(-((x - p.x) ** 2) / (2 * sig * sig));
      return v;
    };

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    // the chain, its plucked pulses running along it
    const steps = 96;
    ctx.beginPath();
    for (let q = 0; q <= steps; q++) {
      const x = x0 + ((x1 - x0) * q) / steps;
      const y = cat(x) + disp(x);
      if (q === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = `rgba(255,250,240,${0.10 + 0.12 * hit})`;
    ctx.lineWidth = 4.5;
    ctx.stroke();
    ctx.strokeStyle = `rgba(255,255,250,${0.28 + 0.62 * hit})`;
    ctx.lineWidth = 1.4;
    ctx.stroke();

    // the two supports
    ctx.fillStyle = `rgba(255,255,250,${0.5 + 0.4 * hit})`;
    ctx.beginPath(); ctx.arc(x0, cat(x0), 2.2, 0, Math.PI * 2); ctx.fill();
    ctx.beginPath(); ctx.arc(x1, cat(x1), 2.2, 0, Math.PI * 2); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
