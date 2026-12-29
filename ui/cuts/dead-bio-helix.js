// dead-bio-helix — a DNA double helix: two sugar-phosphate backbones wound
// around each other with 10.5 base pairs to the turn, the real B-DNA number.
// The backbones are two helices half a turn apart; the rungs that join them
// are the base pairs, and because 10.5 is not a whole number the rungs do not
// line up from one turn to the next but walk around the helix, exactly as they
// do in DNA. The whole molecule spins on its axis; the near half of each
// backbone is bright, the far half faint, so it reads as a turning 3D ladder.
// The mids spin it, the lows set its girth, and on a drop it unzips — the two
// strands pull apart and zip back together.

const TAU = Math.PI * 2;

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, u = Math.max(0, Math.min(e.full.length - 1, t * e.hz));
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
  name: "dead-bio-helix",
  about: "a DNA double helix spinning on its axis, 10.5 base pairs to the turn; the near strand is bright, the far faint, and on a drop the two strands unzip",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const portrait = h > w * 1.5;
    const cx = w / 2, cy = h / 2;
    const span = (portrait ? h : w) * 0.8;
    const R = Math.min(w, h) * 0.14;
    const BP = 10.5;                    // base pairs per turn, B-DNA
    const TURNS = portrait ? 5.5 : 4.5;
    const nRungs = Math.round(TURNS * BP);
    const beatLen = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);
    const d = lastDrop(r, t);

    // a drop unzips the helix: the strands pull apart and zip back
    const unzip = d && d.age < beatLen * 1.6 ? Math.sin(Math.PI * Math.min(1, d.age / (beatLen * 1.6))) : 0;
    const Rnow = R * (1 + 0.9 * unzip) * (0.9 + 0.3 * c.low);
    const spin = t * (1.1 + 1.7 * c.mid) + (d && d.age < beatLen ? 3 * strike : 0);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";

    // sample the two backbones finely, splitting each into a near and far half
    const M = nRungs * 4;
    const strand = (sign) => {
      const pts = [];
      for (let k = 0; k <= M; k++) {
        const u = k / M;
        const along = -span / 2 + u * span;
        const th = TAU * (u * TURNS) + spin;
        const off = sign * Rnow * Math.cos(th);
        const depth = sign * Math.sin(th);
        pts.push({ along, off, depth });
      }
      return pts;
    };
    const toXY = (p) => portrait ? { x: cx + p.off, y: cy + p.along } : { x: cx + p.along, y: cy + p.off };

    const drawStrand = (pts, alpha, lw) => {
      ctx.strokeStyle = `rgba(255,255,252,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      let pen = false;
      for (const p of pts) {
        const { x, y } = toXY(p);
        if (!pen) { ctx.moveTo(x, y); pen = true; } else ctx.lineTo(x, y);
      }
      ctx.stroke();
    };
    // a strand's front half is where its depth faces the viewer
    const drawStrandHalf = (pts, front, alpha, lw) => {
      ctx.strokeStyle = `rgba(255,255,252,${alpha})`;
      ctx.lineWidth = lw;
      ctx.beginPath();
      let pen = false;
      for (const p of pts) {
        const near = front ? p.depth > 0 : p.depth <= 0;
        const { x, y } = toXY(p);
        if (near) { if (!pen) { ctx.moveTo(x, y); pen = true; } else ctx.lineTo(x, y); }
        else pen = false;
      }
      ctx.stroke();
    };

    const A = strand(1), B = strand(-1);

    // the rungs: the base pairs, one path, foreshortened as they turn
    ctx.strokeStyle = `rgba(255,255,250,${0.32 + 0.28 * strike})`;
    ctx.lineWidth = 0.7;
    ctx.beginPath();
    for (let k = 0; k <= nRungs; k++) {
      const u = k / nRungs;
      const along = -span / 2 + u * span;
      const th = TAU * (u * TURNS) + spin;
      const off = Rnow * Math.cos(th);
      const a = portrait ? { x: cx + off, y: cy + along } : { x: cx + along, y: cy + off };
      const b = portrait ? { x: cx - off, y: cy + along } : { x: cx + along, y: cy - off };
      ctx.moveTo(a.x, a.y); ctx.lineTo(b.x, b.y);
    }
    ctx.stroke();

    // far halves first, faint; then near halves, bright
    drawStrandHalf(A, false, 0.22, 1);
    drawStrandHalf(B, false, 0.22, 1);
    drawStrandHalf(A, true, 0.85, 1.5);
    drawStrandHalf(B, true, 0.85, 1.5);

    ctx.globalCompositeOperation = "source-over";
  },
};
