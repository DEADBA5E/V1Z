// dead-scope-harmonograph — a damped harmonograph: two pendulums, one driving
// x and one y, each the sum of two decaying oscillations, their ink the curve
// they draw.
//
// The frequencies are the beat's harmonics, lightly detuned each beat so a
// figure never quite closes, and the decay lets each drawing tighten in on
// itself — the bass a slow, wide swing, the treble a quick, fine one. Every
// beat the pen drops again with new phases, and the last few drawings hang in
// the air as they fade, so the scope always holds a fresh harmonograph.

const TAU = Math.PI * 2;

function band(r, t, key) {
  const e = r.energy;
  const u = Math.max(0, Math.min(e[key].length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e[key].length - 1, i + 1), f = u - i;
  return e[key][i] + (e[key][j] - e[key][i]) * f;
}

function beatIndex(r, t) {
  let lo = 0, hi = r.beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (r.beats[m] <= t) lo = m + 1; else hi = m; }
  return lo - 1;
}

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

export default {
  name: "dead-scope-harmonograph",
  about: "a damped harmonograph: two pendulums at the beat's harmonics, lightly detuned, drawing a fresh decaying figure each beat while the last few fade",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const len = 60 / r.bpm;
    const w0 = TAU / len;

    const b = beatIndex(r, t);
    const low = band(r, t, "low"), mid = band(r, t, "mid"), high = band(r, t, "high");

    // the four oscillators: two pendulums, two terms each
    const m = [1, 2, 3, 4];
    const A = [0.4 + 0.6 * low, 0.2 + 0.8 * high, 0.4 + 0.6 * mid, 0.2 + 0.8 * high];
    const d = [0.45 / len, 0.9 / len, 0.55 / len, 1.1 / len];

    const S = Math.min(w, h) * 0.26;
    const N = 150;
    const K = 4;                       // the current drawing and three echoes

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    for (let j = 0; j < K; j++) {
      const seed = Math.max(0, b - j);
      const beatT = b - j >= 0 ? r.beats[b - j] : 0;
      const since = t - beatT;
      const U = Math.min(since, len);  // this drawing, grown up to one beat

      const detune = m.map((_, k) => 1 + 0.035 * (hash(seed * 4 + k) - 0.5));
      const ph = m.map((_, k) => TAU * hash(seed * 4 + k + 9));
      const xAt = (u) => A[0] * Math.sin(w0 * m[0] * detune[0] * u + ph[0]) * Math.exp(-d[0] * u)
                        + A[1] * Math.sin(w0 * m[1] * detune[1] * u + ph[1]) * Math.exp(-d[1] * u);
      const yAt = (u) => A[2] * Math.sin(w0 * m[2] * detune[2] * u + ph[2]) * Math.exp(-d[2] * u)
                        + A[3] * Math.sin(w0 * m[3] * detune[3] * u + ph[3]) * Math.exp(-d[3] * u);

      const fade = Math.pow(0.55, j);
      const alpha = (0.42 + 0.4 * mid) * fade;

      ctx.beginPath();
      for (let i = 0; i <= N; i++) {
        const u = (U * i) / N;
        const x = cx + xAt(u) * S;
        const y = cy + yAt(u) * S;
        i ? ctx.lineTo(x, y) : ctx.moveTo(x, y);
      }
      ctx.strokeStyle = `rgba(255,252,246,${alpha.toFixed(3)})`;
      ctx.lineWidth = Math.max(0.7, 1.1 + 1.4 * high * (j === 0 ? 1 : 0.6));
      ctx.stroke();
    }

    // the pen, at the tip of the current line
    const seed = Math.max(0, b);
    const detune = m.map((_, k) => 1 + 0.035 * (hash(seed * 4 + k) - 0.5));
    const ph = m.map((_, k) => TAU * hash(seed * 4 + k + 9));
    const since = b < 0 ? 0 : t - r.beats[b];
    const xAt = (u) => A[0] * Math.sin(w0 * m[0] * detune[0] * u + ph[0]) * Math.exp(-d[0] * u)
                      + A[1] * Math.sin(w0 * m[1] * detune[1] * u + ph[1]) * Math.exp(-d[1] * u);
    const yAt = (u) => A[2] * Math.sin(w0 * m[2] * detune[2] * u + ph[2]) * Math.exp(-d[2] * u)
                      + A[3] * Math.sin(w0 * m[3] * detune[3] * u + ph[3]) * Math.exp(-d[3] * u);
    const px = cx + xAt(since) * S;
    const py = cy + yAt(since) * S;
    ctx.fillStyle = `rgba(255,255,254,${0.6 + 0.4 * low})`;
    ctx.beginPath();
    ctx.arc(px, py, Math.max(1.3, 1.8 + 2.5 * low), 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
