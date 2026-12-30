// dead-glitch-wave — two carriers beating: the herringbone of a mistuned signal.
//
// Two families of near-parallel lines (two RF carriers) cross at a small angle;
// where they meet they beat into slow moiré fringes — the herringbone a
// mistuned analog signal shows. The angle between the carriers is the detuning,
// driven by the mids: near-locked the fringes spread wide, detuned they crowd
// together. Every beat the detuning snaps, and a drop slams it wide then lets it
// lock back. Light on nothing.

const TAU = Math.PI * 2;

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
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-glitch-wave",
  about: "two carriers beating into moiré: near-parallel lines whose small angle is the detuning — near-locked the fringes spread wide, detuned they crowd, a drop slamming the tuning",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 3);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const s = 22;                    // line spacing of each carrier
    const theta = 0.9 + 0.25 * Math.sin(t * 0.13);   // the carriers drift together
    // the detuning: near zero the moiré spreads wide; the mids detune it
    let delta = 0.10 + 0.34 * c.mid + 0.9 * strike;
    if (d && d.age < beat * 1.2) delta += 1.2 * (1 - d.age / (beat * 1.2));
    delta = Math.min(delta, 0.9);

    const R = Math.hypot(w, h) * 1.25;
    const cos = Math.cos, sin = Math.sin;

    const family = (n, spacing, alpha, lw) => {
      const vx = -n[1], vy = n[0];
      ctx.strokeStyle = `rgba(255,252,246,${alpha.toFixed(3)})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      const count = Math.ceil(R / spacing) + 2;
      for (let m = -count; m <= count; m++) {
        const px = n[0] * m * spacing, py = n[1] * m * spacing;
        ctx.moveTo(px - vx * R, py - vy * R);
        ctx.lineTo(px + vx * R, py + vy * R);
      }
      ctx.stroke();
    };

    // the two carriers, near-parallel
    const n1 = [cos(theta), sin(theta)];
    const n2 = [cos(theta + delta), sin(theta + delta)];
    family(n1, s, 0.10, 1);
    family(n2, s, 0.10, 1);

    // the moiré bands: where the two carriers beat in phase, broad soft stripes
    // along the bisector. Their wavelength is the envelope of the beat:
    // lambda = s / sin(delta/2) — near-locked they spread wide, detuned they crowd.
    const phi = theta + delta / 2;
    const lambda = s / Math.sin(delta / 2);
    const halfw = lambda * 0.30;
    const mHat = [sin(phi), -cos(phi)];
    const bandCount = Math.ceil(R / lambda) + 1;
    for (let m = -bandCount; m <= bandCount; m++) {
      ctx.save();
      ctx.translate(mHat[0] * m * lambda, mHat[1] * m * lambda);
      ctx.rotate(-phi);
      const g = ctx.createLinearGradient(0, -halfw, 0, halfw);
      g.addColorStop(0, "rgba(255,252,246,0)");
      g.addColorStop(0.5, "rgba(255,255,252,0.36)");
      g.addColorStop(1, "rgba(255,252,246,0)");
      ctx.fillStyle = g;
      ctx.fillRect(-R, -halfw, R * 2, halfw * 2);
      ctx.restore();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
