// dead-tape-crt — a CRT monitor whose raster is the track: the audio signal
// sweeps a filled trace that scrolls under a screen of scanlines, and a drop
// loses the vertical hold so the picture rolls and snaps back.
//
// A cathode-ray tube draws with one electron beam, left to right, top to
// bottom, and the phosphor it excites glows then decays — that is exactly the
// picture here. The trace is the track's waveform, rebuilt from its three
// bands as the three sines a deck would put on the wire, filled under its zero
// line with the freshest part bright and the tail left to fade. The faint
// horizontal lines are the raster itself. On a drop the vertical oscillator
// slips: the picture rolls, wraps, and catches. Light on nothing: the bezel,
// the scanlines, the trace; the scene shows through everything else.

const TAU = Math.PI * 2;
const N = 200; // the trace history, in samples
const DT = 1 / 60;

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

// the track's waveform, rebuilt from its three bands: three sines at the
// bands' centres, each carried by its own envelope
function waveAt(t, c) {
  const v = c.low * Math.sin(TAU * 52 * t)
          + c.mid * Math.sin(TAU * 117 * t + 0.8)
          + c.high * Math.sin(TAU * 313 * t + 1.7);
  return v / (c.low + c.mid + c.high + 0.18);
}

let last = -1, hist = new Float32Array(N), head = 0, roll = 0;

export default {
  name: "dead-tape-crt",
  about: "a CRT monitor: the track's waveform sweeps a filled trace that scrolls under scanlines with a fading phosphor tail; a drop loses the vertical hold and the picture rolls and snaps back",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const bx = w * 0.08, by = h * 0.09, bw = w * 0.84, bh = h * 0.8;
    const cy = by + bh / 2, amp = bh * 0.42;
    const dt0 = last < 0 || t < last || t - last > 1 ? 0 : t - last;

    if (dt0 === 0) {
      for (let k = 0; k < N; k++) {
        const tt = t - (N - 1 - k) * DT;
        hist[k] = waveAt(tt, clock(r, tt));
      }
      head = 0;
      roll = 0;
    } else {
      let dt = dt0;
      let steps = Math.max(1, Math.min(4, Math.round(dt * 60)));
      dt /= steps;
      for (let s = 0; s < steps; s++) {
        hist[head] = waveAt(t - (steps - 1 - s) * dt, c);
        head = (head + 1) % N;
      }
    }
    last = t;

    // the drop: the vertical oscillator slips, the picture rolls and catches
    if (d && d.age < 0.7) roll = (roll + 2200 * dt0) % bh;
    else roll *= 0.86;
    if (roll < 0.5) roll = 0;

    const drawPic = (oy) => {
      ctx.save();
      ctx.translate(0, oy);
      ctx.beginPath();
      ctx.moveTo(bx, cy);
      for (let k = 0; k < N; k++) {
        const i = (head + k) % N;
        const x = bx + (k / (N - 1)) * bw;
        const v = Math.max(-1, Math.min(1, hist[i]));
        ctx.lineTo(x, cy + v * amp);
      }
      ctx.lineTo(bx + bw, cy);
      ctx.closePath();
      ctx.fillStyle = "rgba(255,250,240,0.16)";
      ctx.fill();
      ctx.beginPath();
      for (let k = Math.floor(N * 0.55); k < N; k++) {
        const i = (head + k) % N;
        const x = bx + (k / (N - 1)) * bw;
        const v = Math.max(-1, Math.min(1, hist[i]));
        if (k === Math.floor(N * 0.55)) ctx.moveTo(x, cy + v * amp);
        else ctx.lineTo(x, cy + v * amp);
      }
      ctx.strokeStyle = "rgba(255,252,246,0.85)";
      ctx.lineWidth = 2.5;
      ctx.stroke();
      ctx.restore();
    };
    drawPic(roll);
    if (roll > 0) drawPic(roll - bh);

    // the raster scanlines
    ctx.beginPath();
    for (let y = by; y <= by + bh; y += 4) { ctx.moveTo(bx, y); ctx.lineTo(bx + bw, y); }
    ctx.strokeStyle = "rgba(255,251,244,0.08)";
    ctx.lineWidth = 1;
    ctx.stroke();

    // the bezel, its rounded corners and a faint glow at its lip
    ctx.beginPath();
    ctx.moveTo(bx + 14, by); ctx.lineTo(bx + bw - 14, by);
    ctx.quadraticCurveTo(bx + bw, by, bx + bw, by + 14);
    ctx.lineTo(bx + bw, by + bh - 14); ctx.quadraticCurveTo(bx + bw, by + bh, bx + bw - 14, by + bh);
    ctx.lineTo(bx + 14, by + bh); ctx.quadraticCurveTo(bx, by + bh, bx, by + bh - 14);
    ctx.lineTo(bx, by + 14); ctx.quadraticCurveTo(bx, by, bx + 14, by);
    ctx.strokeStyle = "rgba(255,252,246,0.7)";
    ctx.lineWidth = 3;
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
