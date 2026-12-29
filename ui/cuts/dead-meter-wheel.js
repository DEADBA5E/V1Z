// dead-meter-wheel — the beat and the bar as geometry.
//
// A counter drawn as light: a ring the size of the bar, divided into one
// notch a beat. Each beat a bright tooth is cut at the next notch and the
// ring is carried one notch on, so the beat that is now is always at the
// top. The tooth burns and fades through its beat. Round the ring, one
// small stone is laid a bar and stays, so the track's length is read off as
// a growing arc of stones; every eighth bar the stone is a long one. A drop
// crowns the ring for a beat — a flare at every notch at once. The bands
// breathe the ring's size. Light on nothing.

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
  const barPhase = bar < 0 ? 0 : Math.min(1, (t - bars[bar]) / ((bar + 1 < bars.length ? bars[bar + 1] : bars[bar] + len * (r.beats_per_bar || 4)) - bars[bar]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, phase, barPhase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-meter-wheel",
  about: "the beat and the bar as geometry: a ring cut with one tooth a beat, carried round so now is at the top, a stone laid a bar building an arc of the track's length, a drop crowns it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beatLen = 60 / r.bpm;
    const bpb = r.beats_per_bar || 4;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w / 2, cy = h / 2;
    // the ring breathes with the bands
    const R = Math.min(w, h) * (0.30 + 0.05 * c.low);
    // carried so the current beat's notch is at the top and creeps through it;
    // the notch for beat b sits one notch per beat back from the top
    const notch = TAU / bpb;
    const atTop = (bnum) => -Math.PI / 2 - (bnum - (c.beat + c.phase)) * notch;
    const strike = Math.pow(1 - c.phase, 2);
    const crown = d && d.age < beatLen ? Math.pow(1 - d.age / beatLen, 2) : 0;

    // the ring itself
    ctx.strokeStyle = `rgba(255,246,232,${0.16 + 0.12 * c.full + 0.25 * crown})`;
    ctx.lineWidth = Math.max(0.9, R / 160);
    ctx.beginPath(); ctx.arc(cx, cy, R, 0, TAU); ctx.stroke();

    // the notches: the last bar's beats round the ring; the current one burns
    for (let i = 0; i < bpb; i++) {
      const bnum = c.beat - i;                 // 0 = this beat, 1 = the one before
      if (bnum < 0) continue;
      const a = atTop(bnum);
      const age = t - r.beats[bnum];
      const glow = Math.max(0, 1 - age / beatLen);
      const long = bnum % bpb === 0;           // the downbeat's notch is a long one
      const r0 = R * 0.90, r1 = R * (long ? 1.20 : 1.10);
      ctx.strokeStyle = `rgba(255,252,246,${0.28 + 0.7 * Math.pow(glow, 2) + 0.4 * crown})`;
      ctx.lineWidth = Math.max(1.2, (1.4 + 2.6 * Math.pow(glow, 2)) * (R / 160));
      ctx.beginPath();
      ctx.moveTo(cx + r0 * Math.cos(a), cy + r0 * Math.sin(a));
      ctx.lineTo(cx + r1 * Math.cos(a), cy + r1 * Math.sin(a));
      ctx.stroke();
    }

    // the current beat's tooth: a bright cutting spark at the top
    {
      const a = atTop(c.beat);
      const g = ctx.createRadialGradient(cx + R * Math.cos(a), cy + R * Math.sin(a), 0, cx + R * Math.cos(a), cy + R * Math.sin(a), R * 0.12);
      g.addColorStop(0, `rgba(255,255,252,${0.5 + 0.5 * strike})`);
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(cx + R * Math.cos(a), cy + R * Math.sin(a), R * 0.12, 0, TAU); ctx.fill();
    }

    // the bar stones: one a bar laid outside the ring, building the track's arc
    const bars = Math.max(0, Math.min(64, c.bar + 1));
    for (let b = 0; b < bars; b++) {
      const a = -Math.PI / 2 - b * (TAU / 32);   // 32 bars round the ring
      const long = b % 8 === 0;
      const age = t - (r.bars[b] || 0);
      const young = Math.max(0, 1 - age / beatLen);
      const rad = R * 1.24;
      const px = cx + rad * Math.cos(a), py = cy + rad * Math.sin(a);
      const size = (long ? 2.6 : 1.4) * (R / 160) * (1 + 1.5 * young);
      ctx.fillStyle = `rgba(255,250,240,${Math.min(1, 0.28 + 0.5 * young + 0.3 * crown)})`;
      ctx.beginPath(); ctx.arc(px, py, size, 0, TAU); ctx.fill();
    }

    // a drop's crown: a flare ring thrown outward
    if (d && d.age < beatLen * 1.5) {
      const k = d.age / (beatLen * 1.5);
      ctx.strokeStyle = `rgba(255,255,250,${0.6 * (1 - k)})`;
      ctx.lineWidth = Math.max(1, (1 - k) * 3 * (R / 160));
      ctx.beginPath(); ctx.arc(cx, cy, R * (1.06 + 0.3 * k), 0, TAU); ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
