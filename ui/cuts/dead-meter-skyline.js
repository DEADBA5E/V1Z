// dead-meter-skyline — a mirrored spectrum with honest decay and held peaks.
//
// The meter bridge's spectrum, drawn as light over the scene: a line across
// the lower frame, and from it 48 slivers rise and fall — the three bands
// spread across them, low at the left, high at the right — mirrored below.
// Each sliver follows its level with a fast attack and an honest exponential
// decay; a brighter cap holds each sliver's peak and falls slower. The beat
// flashes the caps; a drop sends a white wave across the whole skyline from
// the left. Above and below the bars the scene shows through: light on
// nothing.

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
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

const N = 48;
const level = new Float32Array(N);   // each sliver's drawn height
const peak = new Float32Array(N);    // its held peak
let last = -1;

export default {
  name: "dead-meter-skyline",
  about: "a mirrored spectrum skyline: 48 slivers of the three bands with a fast attack and an honest exponential decay, held peaks falling slower, a drop a white wave across it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const dt = last < 0 || t < last ? 1 / 60 : Math.min(0.25, t - last);
    last = t;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the spectrum: the three bands spread across the slivers, each sliver a
    // gaussian mix of the bands, low at the left
    const want = new Array(N);
    for (let k = 0; k < N; k++) {
      const u = k / (N - 1);
      const g = (c0, s, v) => v * Math.exp(-Math.pow((u - c0) / s, 2));
      want[k] = Math.min(1, g(0.12, 0.24, c.low) + g(0.5, 0.18, c.mid) + g(0.88, 0.14, c.high));
    }
    // ballistics: fast attack, honest exponential decay; the peak falls slower
    for (let k = 0; k < N; k++) {
      level[k] = want[k] > level[k] ? level[k] + (want[k] - level[k]) * Math.min(1, 16 * dt)
                                    : level[k] + (want[k] - level[k]) * Math.min(1, 3.0 * dt);
      peak[k] = Math.max(want[k], peak[k] * Math.exp(-dt / 2.2));
    }

    const mid = h * 0.60;             // the skyline's axis
    const scale = h * 0.44;           // a full sliver's rise
    const bw = w / N;
    const beatLen = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);
    // a drop: a wave travels the skyline from the left over a beat
    const waveAt = d && d.age < beatLen * 1.2 ? (d.age / (beatLen * 1.2)) : -1;

    // the slivers, mirrored
    ctx.fillStyle = `rgba(255,248,236,${0.5 + 0.28 * c.full})`;
    ctx.beginPath();
    for (let k = 0; k < N; k++) {
      const x0 = k * bw + bw * 0.18, ww = bw * 0.64;
      const rise = Math.max(0.5, level[k] * scale);
      ctx.rect(x0, mid - rise, ww, rise);
      ctx.rect(x0, mid + 1, ww, rise * 0.62);
    }
    ctx.fill();

    // the held peaks: bright caps above the slivers, falling slowly
    for (let k = 0; k < N; k++) {
      const x0 = k * bw + bw * 0.18, ww = bw * 0.64;
      const y = mid - peak[k] * scale;
      let a = 0.5 + 0.4 * strike;
      // the drop's wave whitens the caps as it passes
      if (waveAt >= 0) {
        const u = k / (N - 1);
        a += 1.1 * Math.exp(-Math.pow((u - waveAt) / 0.06, 2));
      }
      ctx.fillStyle = `rgba(255,255,250,${Math.min(1, a)})`;
      ctx.fillRect(x0, y - Math.max(1.2, h / 300), ww, Math.max(1.2, h / 300));
    }

    // the axis line
    ctx.fillStyle = `rgba(255,252,244,${0.18 + 0.18 * c.full})`;
    ctx.fillRect(0, mid - 0.5, w, 1);

    ctx.globalCompositeOperation = "source-over";
  },
};
