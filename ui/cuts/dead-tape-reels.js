// dead-tape-reels — two reels of a reel-to-reel, turned by the tape's own
// physics.
//
// A reel turns at ω = v/r: the takeup spindle's speed is the tape's linear
// speed over its pack's radius. As tape leaves the supply and winds on the
// takeup, the two radii trade, and the two reels trade speed with them — the
// emptying one spins up, the filling one slows, with the tape length between
// them conserved (r_s² + r_t² is constant). The tape between the reels sags
// under a head block. The music is the transport: the full band sets the tape
// speed, a drop is a fast rewind, and the deck auto-reverses when a reel runs
// out. Light on nothing: rims, hubs, the tape ribbon and the head, the scene
// showing through everything else.

const TAU = Math.PI * 2;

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

// transport state: fraction of tape on the takeup, its direction, and the
// reels' angles. r_s² + r_t² = R² + r_h² holds for every p.
let last = -1, p = 0.35, dir = 1, thS = 0, thT = 0;
const P = 22; // seconds for a full reel to wind at normal speed

export default {
  name: "dead-tape-reels",
  about: "two reels turning by the tape's physics (ω = v/r, r_s²+r_t² conserved): the full band sets the speed, a drop rewinds, the deck auto-reverses at the ends",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const R = Math.min(w, h) * 0.27;
    const xS = w * 0.28, xT = w * 0.72, y = h * 0.44;
    const rh = R * 0.2;

    // the tape speed: the full band drives it; a drop is a fast rewind
    let v = 0.55 + 0.95 * c.full;
    if (d && d.age < 0.8) v = -2.6 * (1 - d.age / 0.8);
    v *= dir;

    // integrate the transport from the last frame
    if (last < 0 || t < last || t - last > 1) { last = t; } else {
      let dt = t - last;
      let steps = Math.max(1, Math.min(8, Math.round(dt * 60)));
      dt /= steps;
      for (let s = 0; s < steps; s++) {
        p += (v / P) * dt;
        if (p >= 1) { p = 1; dir = -1; }
        else if (p <= 0) { p = 0; dir = 1; }
        const rS = Math.sqrt((1 - p) * R * R + p * rh * rh);
        const rT = Math.sqrt(p * R * R + (1 - p) * rh * rh);
        // ω = v/R scaled so a normal play turns the small reel ~1 rev a second
        thS += (v * R * 0.55 / rS) * dt;
        thT += (v * R * 0.55 / rT) * dt;
      }
      last = t;
    }

    const rS = Math.sqrt((1 - p) * R * R + p * rh * rh);
    const rT = Math.sqrt(p * R * R + (1 - p) * rh * rh);

    // one reel: rim, tape pack, hub and its turning marks
    const reel = (cx, rp, th) => {
      // the tape pack (faint, so the scene shows through)
      ctx.beginPath(); ctx.arc(cx, y, rp, 0, TAU);
      ctx.fillStyle = "rgba(255,250,240,0.18)";
      ctx.fill();
      // the rim
      ctx.beginPath(); ctx.arc(cx, y, R, 0, TAU);
      ctx.strokeStyle = "rgba(255,251,244,0.85)";
      ctx.lineWidth = 2.6;
      ctx.stroke();
      // the hub and three dots that turn with it
      ctx.beginPath(); ctx.arc(cx, y, rh, 0, TAU);
      ctx.strokeStyle = "rgba(255,252,246,0.9)";
      ctx.lineWidth = 2;
      ctx.stroke();
      for (let k = 0; k < 3; k++) {
        const a = th + (k * TAU) / 3;
        ctx.beginPath(); ctx.arc(cx + rh * 0.5 * Math.cos(a), y + rh * 0.5 * Math.sin(a), Math.max(1.2, rh * 0.14), 0, TAU);
        ctx.fillStyle = "rgba(255,253,248,0.95)";
        ctx.fill();
      }
      // flange windows, where the pack has not reached the rim yet
      if (R - rp > R * 0.06) {
        const m = (rp + R) / 2;
        for (let k = 0; k < 3; k++) {
          const a = th + (k * TAU) / 3 + TAU / 6;
          ctx.beginPath(); ctx.arc(cx + m * Math.cos(a), y + m * Math.sin(a), (R - rp) * 0.34, 0, TAU);
          ctx.strokeStyle = "rgba(255,251,244,0.55)";
          ctx.lineWidth = 1.1;
          ctx.stroke();
        }
      }
    };
    reel(xS, rS, thS);
    reel(xT, rT, thT);

    // the tape between them: off the top of the supply, a sag, onto the top
    // of the takeup, through the head block between
    const yS = y - rS, yT = y - rT;
    const mx = (xS + xT) / 2;
    const sag = Math.min(rS, rT, R * 0.55) * 0.55;
    ctx.beginPath();
    ctx.moveTo(xS, yS);
    ctx.quadraticCurveTo(mx, Math.max(yS, yT) + sag, xT, yT);
    ctx.strokeStyle = "rgba(255,252,246,0.85)";
    ctx.lineWidth = Math.max(2.5, R * 0.055);
    ctx.stroke();
    // the head block where the tape dips
    const hx = mx, hy = Math.max(yS, yT) + sag * 0.62;
    ctx.beginPath();
    ctx.moveTo(hx - R * 0.14, hy - R * 0.05);
    ctx.lineTo(hx + R * 0.14, hy - R * 0.05);
    ctx.lineTo(hx + R * 0.1, hy + R * 0.07);
    ctx.lineTo(hx - R * 0.1, hy + R * 0.07);
    ctx.closePath();
    ctx.strokeStyle = "rgba(255,253,248,0.9)";
    ctx.lineWidth = 2;
    ctx.stroke();
    const hg = ctx.createRadialGradient(hx, hy, 0, hx, hy, R * 0.2);
    hg.addColorStop(0, `rgba(255,253,250,${0.3 + 0.3 * c.full})`);
    hg.addColorStop(1, "rgba(255,250,240,0)");
    ctx.fillStyle = hg;
    ctx.beginPath(); ctx.arc(hx, hy, R * 0.2, 0, TAU); ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
