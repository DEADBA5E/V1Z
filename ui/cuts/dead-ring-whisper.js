// dead-ring-whisper — a whispering gallery: sound grazes round a circular
// wall, and each beat looses one ray more.
//
// A ray launched inside a circle at a grazing angle keeps that angle at every
// bounce — its path is a star polygon that never closes, and its envelope is
// a bright caustic ring inside the rim: the same focusing that carries a
// whisper round a dome. The lows set the grazing angle, so a heavy passage
// pulls the caustic in close; a drop is a clap — ten rays loosed at once and
// the caustic flaring. Only the light of the paths is drawn.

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
  name: "dead-ring-whisper",
  about: "a whispering gallery: each beat looses one more ray round a circular wall, every ray a star polygon whose envelope is a bright caustic ring; a drop is a clap",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * 0.40;
    const beatLen = 60 / r.bpm;
    const barLen = beatLen * (r.beats_per_bar || 4);
    const d = dropInfo(r, t);
    const flare = d ? Math.exp(-Math.max(0, d.age) / (0.8 * barLen)) : 0;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the rim
    ctx.strokeStyle = "rgba(255,252,246,0.12)";
    ctx.lineWidth = 1.1;
    ctx.beginPath();
    ctx.arc(cx, cy, R, 0, TAU);
    ctx.stroke();

    // the rays: one each beat, a star polygon each, dying over eight seconds
    // and the drop's clap: ten at once
    const launches = [];
    for (let b = Math.max(0, c.beat - 17); b <= c.beat; b++) {
      const born = r.beats[b];
      if (born > t) continue;
      const low = c.at(born)(r.energy.low);
      launches.push({ t: born, a: TAU * hash(b * 7 + 3), graze: 0.10 + 0.38 * low, amp: 0.5 + 0.5 * low });
    }
    if (d && d.age < 8) {
      for (let k = 0; k < 10; k++) {
        launches.push({ t: d.t + 0.02 * k, a: (k / 10) * TAU + hash(d.count + k) * 0.3, graze: 0.16 + 0.12 * hash(k * 3 + d.count), amp: 1.2 });
      }
    }

    for (const L of launches) {
      const age = t - L.t;
      if (age < 0) continue;
      const fade = Math.min(1, age / 0.15) * Math.max(0, 1 - age / 8);
      if (fade <= 0.004) continue;
      // the central angle stepped at each bounce: twice the tilt from tangent
      const step = 2 * L.graze;
      // the caustic this ray focuses: the envelope of its chords
      const caustic = R * Math.cos(step / 2);
      const alpha = 0.30 * fade * L.amp;
      ctx.strokeStyle = `rgba(255,253,248,${Math.min(0.75, alpha)})`;
      ctx.lineWidth = 0.9;
      ctx.beginPath();
      const BOUNCES = 44;
      for (let k = 0; k <= BOUNCES; k++) {
        const a = L.a + k * step;
        const x = cx + R * Math.cos(a), y = cy + R * Math.sin(a);
        if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
      }
      ctx.stroke();
      // the caustic ring itself, faint
      ctx.strokeStyle = `rgba(255,255,250,${0.05 * fade * (1 + 2.5 * flare)})`;
      ctx.lineWidth = 1;
      ctx.beginPath();
      ctx.arc(cx, cy, caustic, 0, TAU);
      ctx.stroke();
      // the launch point's glint
      if (age < 0.5) {
        const glint = Math.exp(-age / 0.18);
        ctx.fillStyle = `rgba(255,255,250,${0.6 * glint})`;
        ctx.beginPath();
        ctx.arc(cx + R * Math.cos(L.a), cy + R * Math.sin(L.a), 1.6 + 1.4 * glint, 0, TAU);
        ctx.fill();
      }
    }

    // the highs: a glint on the newest ray's bounces
    if (c.high > 0.35) {
      ctx.fillStyle = `rgba(255,255,250,${0.10 * c.high})`;
      for (const L of launches.slice(-2)) {
        const step = 2 * L.graze;
        for (let k = 1; k <= 44; k += 3) {
          const a = L.a + k * step;
          ctx.beginPath();
          ctx.arc(cx + R * Math.cos(a), cy + R * Math.sin(a), 0.8, 0, TAU);
          ctx.fill();
        }
      }
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
