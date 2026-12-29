// dead-bio-phyllotaxis — the seeds of a sunflower head, laid down by the
// golden angle. Each seed sits at r = √n and θ = n·φ, where φ is the golden
// angle (2π/φ² ≈ 137.5°): that one irrational turn puts every seed at the
// angle that best avoids its neighbours, and out of it fall the two families
// of interlocking spirals whose counts are consecutive Fibonacci numbers. The
// head turns slowly; the mids set how fast, the bass how large. On a drop a
// bright ring of bloom sweeps from the centre to the rim, the way a real head
// opens. Light on nothing: only the seeds and the sweep sit over MilkDrop.

const TAU = Math.PI * 2;
const GA = Math.PI * (3 - Math.sqrt(5));   // the golden angle
const N = 620;

// the seed lattice, computed once
const SX = new Float32Array(N + 1), SY = new Float32Array(N + 1);
const TX = new Float32Array(N + 1), TY = new Float32Array(N + 1);
const RN = new Float32Array(N + 1);
for (let k = 1; k <= N; k++) {
  const rad = Math.sqrt(k / N);
  const th = k * GA;
  SX[k] = Math.cos(th) * rad; SY[k] = Math.sin(th) * rad;
  RN[k] = rad;
}
for (let k = 2; k < N; k++) {
  let dx = SX[k + 1] - SX[k - 1], dy = SY[k + 1] - SY[k - 1];
  const l = Math.hypot(dx, dy) || 1;
  TX[k] = dx / l; TY[k] = dy / l;
}
TX[1] = TX[2]; TY[1] = TY[2]; TX[N] = TX[N - 1]; TY[N] = TY[N - 1];

function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, u = Math.max(0, Math.min(e.full.length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-bio-phyllotaxis",
  about: "a sunflower head laid down by the golden angle: r=√n, θ=n·φ, whose interlocking spirals count the Fibonacci numbers; a drop sweeps a bloom from centre to rim",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const R = Math.min(w, h) * (0.40 + 0.06 * c.low);
    const beatLen = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);
    const d = lastDrop(r, t);
    const rot = t * (0.10 + 0.22 * c.mid);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(rot);
    ctx.scale(R, R);

    // the seeds: short strokes along the spiral, all in one path
    ctx.strokeStyle = `rgba(255,255,252,${0.6 + 0.3 * strike})`;
    ctx.lineWidth = 0.02;
    const seg = 0.052;
    ctx.beginPath();
    for (let k = 1; k <= N; k++) {
      ctx.moveTo(SX[k], SY[k]);
      ctx.lineTo(SX[k] + TX[k] * seg, SY[k] + TY[k] * seg);
    }
    ctx.stroke();

    // a drop: a ring of bloom sweeping from the centre to the rim
    if (d && d.age < beatLen * 2) {
      const k = d.age / (beatLen * 2);
      const rw = Math.pow(k, 0.8);
      ctx.strokeStyle = `rgba(255,255,255,${0.7 * (1 - k)})`;
      ctx.lineWidth = 0.05 * (1 - k) + 0.006;
      ctx.beginPath();
      ctx.arc(0, 0, rw, 0, TAU);
      ctx.stroke();
      // a second, brighter ring just behind the front
      if (k > 0.1) {
        ctx.strokeStyle = `rgba(255,255,250,${0.45 * (1 - k)})`;
        ctx.lineWidth = 0.02;
        ctx.beginPath();
        ctx.arc(0, 0, rw - 0.07, 0, TAU);
        ctx.stroke();
      }
    }

    ctx.restore();
    ctx.globalCompositeOperation = "source-over";
  },
};
