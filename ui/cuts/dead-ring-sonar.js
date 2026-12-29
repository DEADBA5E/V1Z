// dead-ring-sonar — a pulse-echo scope: range rings, a sweeping arm, and the
// beat's pings coming back as contacts.
//
// Every beat the set transmits: a thin ring runs out to the edge, and where
// the sea answered it a contact lights — the pulse reaching it flashes it,
// the sweeping arm re-lights it each pass, and between passes it dies away
// like phosphor. The lows drive the ping's power, the highs the arm's
// brightness. A drop is a contact storm: the arm spins forward and a dozen
// contacts answer at once. Light on nothing: only the scope's lines sit over
// the scene.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats);
  const e = r.energy, hz = e.hz;
  const at = (tt) => {
    const u = Math.max(0, Math.min(e.full.length - 1, tt * hz));
    const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
    return (arr) => arr[i] + (arr[j] - arr[i]) * f;
  };
  const nxt = b + 1 < beats.length ? beats[b + 1] : beats[b] + len;
  return { beat: b, phase: b < 0 ? 0 : Math.min(1, (t - beats[b]) / (nxt - beats[b])), bar: find(bars), low: at(t)(e.low), mid: at(t)(e.mid), high: at(t)(e.high), full: at(t)(e.full), at };
}

function dropInfo(r, t) {
  let last = null, count = 0;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { last = m; count++; } }
  return last && { t: last.t, age: t - last.t, count };
}

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

export default {
  name: "dead-ring-sonar",
  about: "a pulse-echo scope: the beat transmits, the sea answers in contacts the sweeping arm re-lights each pass; a drop is a contact storm",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.42;
    const beatLen = 60 / r.bpm;
    const barLen = beatLen * (r.beats_per_bar || 4);
    const d = dropInfo(r, t);
    const storm = d ? Math.exp(-Math.max(0, d.age) / barLen) : 0;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    // the arm: one turn in two bars, stepping smoothly forward at a drop
    const sweepT = 2 * barLen;
    const omega = TAU / sweepT;
    const phi = omega * t + (d ? 0.9 * (1 - Math.exp(-Math.max(0, d.age) / barLen)) : 0);

    // the instrument: range rings and bearing ticks
    ctx.strokeStyle = "rgba(255,252,246,0.10)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    for (let k = 1; k <= 4; k++) { ctx.moveTo(cx + R * k / 4, cy); ctx.arc(cx, cy, R * k / 4, 0, TAU); }
    ctx.stroke();
    ctx.beginPath();
    for (let k = 0; k < 12; k++) {
      const a = k * TAU / 12;
      ctx.moveTo(cx + (R - 7) * Math.cos(a), cy + (R - 7) * Math.sin(a));
      ctx.lineTo(cx + R * Math.cos(a), cy + R * Math.sin(a));
    }
    ctx.stroke();

    // the arm's phosphor trail
    const TRAIL = 26;
    for (let j = TRAIL; j >= 1; j--) {
      const a1 = phi - (j - 1) * 0.035, a0 = phi - j * 0.035;
      const fade = Math.pow(1 - j / (TRAIL + 1), 2);
      ctx.fillStyle = `rgba(255,253,248,${0.055 * fade * (0.6 + 0.4 * c.high)})`;
      ctx.beginPath();
      ctx.moveTo(cx, cy);
      ctx.arc(cx, cy, R, a0, a1);
      ctx.closePath();
      ctx.fill();
    }
    ctx.strokeStyle = "rgba(255,255,252,0.55)";
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(cx, cy);
    ctx.lineTo(cx + R * Math.cos(phi), cy + R * Math.sin(phi));
    ctx.stroke();

    // the pings: a thin ring runs out on every beat, gone in a second
    const v = R / 1.05;
    for (let b = Math.max(0, c.beat - 2); b <= c.beat; b++) {
      const age = t - r.beats[b];
      if (age < 0 || age > 1.05) continue;
      const k = age / 1.05;
      const low = c.at(r.beats[b])(r.energy.low);
      ctx.strokeStyle = `rgba(255,252,246,${0.34 * (1 - k) * (0.35 + 0.65 * low)})`;
      ctx.lineWidth = Math.max(0.7, 2.2 * (1 - k));
      ctx.beginPath();
      ctx.arc(cx, cy, Math.max(0.5, v * age), 0, TAU);
      ctx.stroke();
    }

    // the contacts: one each beat, flashed by the ping, re-lit by the arm
    const contacts = 20 + Math.round(14 * storm);
    for (let k = 0; k < contacts; k++) {
      const b = c.beat - k;
      if (b < 0) break;
      const born = r.beats[b];
      const age = t - born;
      if (age < 0) continue;
      const a = TAU * hash(b * 3 + 11);
      const rr = (0.16 + 0.78 * hash(b * 7 + 5)) * R;
      const low = c.at(born)(r.energy.low);
      // the flash as the outgoing pulse reaches it
      const flash = Math.exp(-Math.pow((age - rr / v) * 7, 2)) * (0.4 + 0.6 * low);
      // the phosphor: lit as the arm passes, decaying till the next pass
      const dp = ((phi - a) % TAU + TAU) % TAU;
      const sincePass = dp / omega;
      const glow = age > rr / v ? Math.exp(-sincePass / (0.42 * sweepT)) : 0;
      const alpha = Math.min(0.85, flash + 0.42 * glow * (0.35 + 0.65 * low));
      if (alpha < 0.02) continue;
      const x = cx + rr * Math.cos(a), y = cy + rr * Math.sin(a);
      ctx.fillStyle = `rgba(255,253,248,${alpha})`;
      ctx.beginPath();
      ctx.arc(x, y, 1.6 + 1.6 * low, 0, TAU);
      ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
