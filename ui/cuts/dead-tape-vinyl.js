// dead-tape-vinyl — a record turning, its groove one Archimedean spiral, a
// stylus riding it.
//
// The groove is a single spiral: r(θ) = r₀ - k·θ, one thread from the lead-in
// to the label, which is exactly how a disc cutter lays the groove down. The
// bass is cut into the groove as a standing lateral wave, so the thread
// breathes with the low end. The platter turns at 33⅓ with the music's own
// flutter, the stylus tracks the groove and shakes with what it reads, and a
// drop scratches: the platter spins back hard for a beat, then catches. Light
// on nothing: only the grooves, the label, the arm and the stylus are drawn.

const TAU = Math.PI * 2;
const RPM = 100 / 3; // 33⅓
const W0 = (RPM / 60) * TAU; // the platter's angular velocity

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  let lo = 0, hi = beats.length;
  while (lo < hi) { const m = (lo + hi) >> 1; if (beats[m] <= t) lo = m + 1; else hi = m; }
  const b = lo - 1;
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

let last = -1, th = 0;

export default {
  name: "dead-tape-vinyl",
  about: "a record at 33⅓, its groove one Archimedean spiral cut with a standing bass wave, a stylus shaking on it; a drop scratches the platter back and catches",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const cx = w * 0.44, cy = h * 0.52;
    const R = Math.min(w, h) * 0.44;
    const rIn = R * 0.16, rOut = R * 0.985;
    const TURNS = 30;

    // the platter's angle: 33⅓, with a drop's scratch reversing it
    let wNow = W0;
    if (d && d.age < 0.4) wNow = W0 * (1 - 5 * (1 - d.age / 0.4));
    if (last < 0 || t < last || t - last > 1) last = t; else { th += wNow * (t - last); last = t; }

    // the record: a faint disc, then the spiral groove in the rotating frame
    ctx.beginPath(); ctx.arc(cx, cy, rOut, 0, TAU);
    ctx.fillStyle = "rgba(255,250,240,0.10)";
    ctx.fill();

    ctx.save();
    ctx.translate(cx, cy);
    ctx.rotate(th);
    const bass = 0.2 + 0.8 * c.low;
    // the groove: one spiral, cut with a standing lateral wave of the bass
    ctx.beginPath();
    const N = TURNS * 30;
    for (let k = 0; k <= N; k++) {
      const u = k / N;              // 0 at lead-in, 1 at the label
      const a = u * TURNS * TAU;    // the groove's own angle
      const rad = rOut - (rOut - rIn) * u;
      // a standing lateral wave in the groove, its amplitude the bass
      const wob = 0.02 * R * bass * Math.sin(9 * a + Math.PI / 5);
      const rr = rad + wob;
      const x = rr * Math.cos(a), y = rr * Math.sin(a);
      if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = "rgba(255,251,244,0.6)";
    ctx.lineWidth = 1.1;
    ctx.stroke();

    // the label and spindle
    ctx.beginPath(); ctx.arc(0, 0, rIn * 0.82, 0, TAU);
    ctx.strokeStyle = "rgba(255,252,246,0.5)";
    ctx.lineWidth = 1.2;
    ctx.stroke();
    ctx.beginPath(); ctx.arc(0, 0, rIn * 0.18, 0, TAU);
    ctx.fillStyle = "rgba(255,253,248,0.9)";
    ctx.fill();
    ctx.restore();

    // the tonearm: pivot up-right, cartridge down on the groove
    const rSty = R * 0.62;
    const sa = -1.15; // where the stylus rests, in the disc's own frame
    const sx = cx + rSty * Math.cos(sa), sy = cy + rSty * Math.sin(sa);
    // the stylus shakes along the groove's tangent with what it reads
    const shake = 0.018 * R * c.full * Math.sin(t * 40) * (0.4 + 0.6 * c.low);
    const tx = -Math.sin(sa), ty = Math.cos(sa);
    const ax = sx + tx * shake, ay = sy + ty * shake;
    const px = w * 0.84, py = h * 0.12;

    ctx.beginPath();
    ctx.moveTo(px, py);
    ctx.lineTo(ax, ay);
    ctx.strokeStyle = "rgba(255,252,246,0.85)";
    ctx.lineWidth = 3;
    ctx.stroke();
    // the counterweight at the pivot and the cartridge at the stylus
    ctx.beginPath(); ctx.arc(px - (px - ax) * 0.14, py + (ay - py) * 0.14, R * 0.05, 0, TAU);
    ctx.strokeStyle = "rgba(255,252,246,0.8)";
    ctx.lineWidth = 1.6;
    ctx.stroke();
    ctx.beginPath();
    ctx.moveTo(ax, ay);
    ctx.lineTo(ax + tx * R * 0.07, ay + ty * R * 0.07);
    ctx.strokeStyle = "rgba(255,253,248,0.9)";
    ctx.lineWidth = 4;
    ctx.stroke();

    // the stylus tip glows with the bass and flashes on the beat
    const g = ctx.createRadialGradient(ax, ay, 0, ax, ay, R * 0.16 * (1 + strike));
    g.addColorStop(0, `rgba(255,254,250,${0.55 + 0.45 * c.low + 0.4 * strike})`);
    g.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(ax, ay, R * 0.16 * (1 + strike), 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
