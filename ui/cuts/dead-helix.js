// dead-helix — the waveform with its imaginary half.
//
// A waveform is the real part of something that turns. Here the track's
// waveform around now is given its other half: each moment is a point at the
// wave's loudness out from the time axis, at an angle that turns once a beat.
// Seen from the side it is the waveform (the real part); seen down the axis
// it is a circle that breathes (the phasor); in between it is a corkscrew of
// light. The eye swings slowly from the one view to the other, so the same
// line is a wave, then a spring, then a wheel. Now is the bright bead in the
// middle; the past trails off one end and what is coming waits at the other.
// A drop throws a ring out from the bead. Light on nothing.

const TAU = Math.PI * 2;
const SPAN = 8;        // beats shown each side of now
const STEPS = 720;     // points along the line

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-helix",
  about: "the waveform with its imaginary half: the track around now as a corkscrew that turns once a beat, swung between the side (a waveform) and the end (a breathing circle)",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const e = r.energy, hz = e.hz, n = e.full.length;
    const beatLen = 60 / r.bpm;
    const at = (a, s) => {
      // a curve through the samples (Catmull-Rom): a coarse reading, a live
      // one say, still draws a round line and not a polygon
      const u = Math.max(0, Math.min(n - 1, s * hz));
      const i = Math.floor(u), f = u - i;
      const p0 = a[Math.max(0, i - 1)], p1 = a[i], p2 = a[Math.min(n - 1, i + 1)], p3 = a[Math.min(n - 1, i + 2)];
      const v = 0.5 * (2 * p1 + (p2 - p0) * f + (2 * p0 - 5 * p1 + 4 * p2 - p3) * f * f + (3 * p1 - p0 - 3 * p2 + p3) * f * f * f);
      return Math.max(0, Math.min(1, v));
    };

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the eye: yaw swings from side-on (0) to nearly end-on over 16 beats,
    // and the whole thing rolls about its axis a little with the bar
    const swing = 0.5 - 0.5 * Math.cos((t / beatLen) * TAU / 16);
    const yaw = (0.06 + 0.42 * swing) * Math.PI;
    const pitch = 0.22 * Math.sin((t / beatLen) * TAU / 24);
    const cy0 = Math.cos(yaw), sy0 = Math.sin(yaw);
    const cp = Math.cos(pitch), sp = Math.sin(pitch);
    const unit = Math.min(w, h);
    const half = unit * 0.95;          // half the axis's length, in pixels
    const R = unit * 0.30;             // the loudest radius
    const eye = unit * 2.2;
    const now = at(e.full, t);

    const project = (x, y, z) => {
      // yaw about the vertical, then pitch about the horizontal
      const x1 = x * cy0 + z * sy0, z1 = -x * sy0 + z * cy0;
      const y1 = y * cp - z1 * sp, z2 = y * sp + z1 * cp;
      const k = eye / (eye + z2);
      return [w / 2 + x1 * k, h / 2 + y1 * k, k];
    };
    const point = (s) => {
      // s in -1..1 along the axis; the wave there, turned once a beat
      const tt = t + s * SPAN * beatLen;
      const amp = tt < 0 ? 0 : 0.12 + 0.88 * at(e.full, tt);
      const th = (tt / beatLen) * TAU;
      const rad = R * amp;
      return project(s * half, -rad * Math.cos(th), rad * Math.sin(th));
    };

    // the axis, faint
    {
      const a = project(-half, 0, 0), b = project(half, 0, 0);
      ctx.strokeStyle = "rgba(255,246,232,0.10)";
      ctx.lineWidth = Math.max(0.8, unit / 900);
      ctx.beginPath(); ctx.moveTo(a[0], a[1]); ctx.lineTo(b[0], b[1]); ctx.stroke();
    }

    // the real part alone, as its shadow on the axis's plane: the plain waveform
    ctx.strokeStyle = "rgba(255,246,232,0.14)";
    ctx.lineWidth = Math.max(0.8, unit / 800);
    ctx.beginPath();
    for (let i = 0; i <= STEPS; i += 2) {
      const s = (i / STEPS) * 2 - 1;
      const tt = t + s * SPAN * beatLen;
      const amp = tt < 0 ? 0 : 0.12 + 0.88 * at(e.full, tt);
      const p = project(s * half, -R * amp * Math.cos((tt / beatLen) * TAU), 0);
      if (i === 0) ctx.moveTo(p[0], p[1]); else ctx.lineTo(p[0], p[1]);
    }
    ctx.stroke();

    // the corkscrew, in short runs so near is bright and thick, far is thin,
    // and it fades toward both ends
    const RUN = 6;
    let prev = point(-1);
    for (let i = RUN; i <= STEPS; i += RUN) {
      const s = (i / STEPS) * 2 - 1;
      ctx.beginPath(); ctx.moveTo(prev[0], prev[1]);
      let p = prev;
      for (let j = i - RUN + 1; j <= i; j++) { p = point((j / STEPS) * 2 - 1); ctx.lineTo(p[0], p[1]); }
      const edge = 1 - Math.pow(Math.abs(s), 3);
      const near = Math.max(0, Math.min(1, (p[2] - 0.8) / 0.5));
      const ahead = s > 0 ? 0.55 : 1;   // what is coming is quieter than what was
      ctx.strokeStyle = `rgba(255,250,240,${(0.20 + 0.65 * near) * edge * ahead})`;
      ctx.lineWidth = Math.max(1, (0.9 + 2.4 * near) * (unit / 540));
      ctx.stroke();
      prev = p;
    }

    // spokes at each beat: the radius from the axis, so the turning is read
    const first = Math.ceil(t / beatLen - SPAN), last = Math.floor(t / beatLen + SPAN);
    for (let b = first; b <= last; b++) {
      if (b < 0) continue;
      const s = (b * beatLen - t) / (SPAN * beatLen);
      const a = project(s * half, 0, 0), p = point(s);
      const edge = 1 - Math.pow(Math.abs(s), 3);
      ctx.strokeStyle = `rgba(255,246,232,${0.22 * edge})`;
      ctx.lineWidth = Math.max(0.8, unit / 700);
      ctx.beginPath(); ctx.moveTo(a[0], a[1]); ctx.lineTo(p[0], p[1]); ctx.stroke();
    }

    // now: the phasor's circle at this loudness, its arm, and the bead
    {
      const rad = R * (0.12 + 0.88 * now);
      ctx.strokeStyle = `rgba(255,250,240,${0.22 + 0.3 * now})`;
      ctx.lineWidth = Math.max(1, unit / 600);
      ctx.beginPath();
      for (let i = 0; i <= 64; i++) {
        const a = (i / 64) * TAU, p = project(0, -rad * Math.cos(a), rad * Math.sin(a));
        if (i === 0) ctx.moveTo(p[0], p[1]); else ctx.lineTo(p[0], p[1]);
      }
      ctx.stroke();
      const c = project(0, 0, 0), p = point(0);
      ctx.strokeStyle = "rgba(255,252,246,0.7)";
      ctx.lineWidth = Math.max(1.2, unit / 420);
      ctx.beginPath(); ctx.moveTo(c[0], c[1]); ctx.lineTo(p[0], p[1]); ctx.stroke();
      const size = unit * (0.012 + 0.02 * now);
      const g = ctx.createRadialGradient(p[0], p[1], 0, p[0], p[1], size * 3);
      g.addColorStop(0, "rgba(255,255,252,0.95)");
      g.addColorStop(1, "rgba(255,250,240,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(p[0], p[1], size * 3, 0, TAU); ctx.fill();
    }

    // a drop: a ring thrown out from the axis at now
    const d = lastDrop(r, t);
    if (d && d.age < beatLen * 2) {
      const k = d.age / (beatLen * 2), rad = R * (1 + 1.4 * k);
      ctx.strokeStyle = `rgba(255,255,250,${0.7 * (1 - k)})`;
      ctx.lineWidth = Math.max(1, (1 - k) * 3 * (unit / 540));
      ctx.beginPath();
      for (let i = 0; i <= 64; i++) {
        const a = (i / 64) * TAU, p = project(0, -rad * Math.cos(a), rad * Math.sin(a));
        if (i === 0) ctx.moveTo(p[0], p[1]); else ctx.lineTo(p[0], p[1]);
      }
      ctx.stroke();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
