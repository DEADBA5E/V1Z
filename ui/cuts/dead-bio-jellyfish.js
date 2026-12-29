// dead-bio-jellyfish — a jellyfish swimming: the bell pulses on the beat and
// the pulse runs down each tentacle as a travelling wave, the way a real
// medusa squeezes its bell to throw a vortex ring of water behind it.
//
// The bell is a half-ellipse that narrows and flattens on the beat (a real
// jetting medusa shortens and spreads as it contracts); every contraction
// sends a flick down the tentacles, arriving later the farther out they are,
// which is the flexible filament carrying a tension wave. The lows set the
// tentacle length, the highs set how much they ripple. A drop is a hard
// squeeze: the bell closes and a bright vortex ring is thrown downwards,
// fading as it travels. Line art over nothing: only the bell, the arms and
// the ring sit over MilkDrop.

const TAU = Math.PI * 2;
const hash = (n) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, u = Math.max(0, Math.min(e.full.length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-bio-jellyfish",
  about: "a jellyfish swimming: the bell pulses on the beat and the pulse travels down each tentacle; the lows stretch them, the highs ripple them, a drop throws a vortex ring",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, rimY = h * 0.46;
    const R = Math.min(w, h) * 0.2;
    const beatLen = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);
    const d = lastDrop(r, t);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // the squeeze: on the beat the bell narrows and flattens; a drop squeezes harder
    const dropKick = d && d.age < beatLen ? 0.5 * (1 - d.age / beatLen) : 0;
    const contract = Math.min(1, 0.3 * strike + dropKick);
    const halfW = R * (1 - 0.24 * contract);
    const domeH = R * (1.15 + 0.25 * c.low) * (1 - 0.35 * contract);

    // the bell: the upper half of an ellipse, from rim to rim over the dome
    ctx.strokeStyle = "rgba(255,255,252,0.85)";
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.ellipse(cx, rimY, halfW, domeH, 0, Math.PI, TAU);
    ctx.stroke();
    // the subumbrella muscle ring, faint, just inside
    ctx.strokeStyle = "rgba(255,250,240,0.32)";
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.ellipse(cx, rimY, halfW * 0.72, domeH * 0.68, 0, Math.PI, TAU);
    ctx.stroke();

    // the tentacles: one path, one stroke, fading with a vertical gradient
    const N = 9, M = 12;
    const L = R * (1.6 + 0.9 * c.low) * (1 + 0.15 * strike);
    const age = t - r.beats[Math.max(0, c.beat)];
    const grad = ctx.createLinearGradient(0, rimY, 0, rimY + L);
    grad.addColorStop(0, "rgba(255,252,246,0.9)");
    grad.addColorStop(1, "rgba(255,252,246,0)");
    ctx.strokeStyle = grad;
    ctx.lineWidth = 0.8;
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      const u = N === 1 ? 0.5 : i / (N - 1);
      const ax = cx - halfW + u * 2 * halfW;
      const phi = hash(i * 7.3 + 1) * TAU;
      for (let s = 0; s <= M; s++) {
        const ss = s / M;
        const wave = Math.sin(t * 0.6 + phi + ss * 2.1) * 0.5 + Math.sin(t * 0.23 + phi * 1.3 + ss * 0.9) * 0.3;
        const flick = age > ss * 0.14 ? Math.exp(-(age - ss * 0.14) / (beatLen * 0.55)) : 0;
        const sway = (wave * (0.12 + 0.22 * c.high) + flick * 0.55) * halfW * Math.pow(ss, 1.15);
        const x = ax + sway;
        const y = rimY + ss * L;
        if (s === 0) ctx.moveTo(ax, rimY); else ctx.lineTo(x, y);
      }
    }
    ctx.stroke();

    // the oral arms, four short frilled lines hanging from the centre
    const OA = 4;
    ctx.strokeStyle = "rgba(255,250,242,0.5)";
    ctx.lineWidth = 0.9;
    ctx.beginPath();
    for (let i = 0; i < OA; i++) {
      const phi = hash(i * 3.1 + 50) * TAU;
      const ax = cx + (i - (OA - 1) / 2) * halfW * 0.22;
      for (let s = 0; s <= 10; s++) {
        const ss = s / 10;
        const x = ax + Math.sin(t * 0.5 + phi + ss * 3) * halfW * 0.13 * ss;
        const y = rimY + ss * L * 0.62;
        if (s === 0) ctx.moveTo(ax, rimY); else ctx.lineTo(x, y);
      }
    }
    ctx.stroke();

    // the drop: a vortex ring thrown down, expanding and fading as it sinks
    if (d && d.age < beatLen * 2) {
      const k = d.age / (beatLen * 2);
      const ry = rimY + k * R * 2.0;
      const rx = halfW * (0.45 + 1.1 * k);
      ctx.strokeStyle = `rgba(255,255,250,${0.7 * (1 - k)})`;
      ctx.lineWidth = 0.4 + 1.6 * (1 - k);
      ctx.beginPath();
      ctx.ellipse(cx, ry, rx, rx * 0.28, 0, 0, TAU);
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
