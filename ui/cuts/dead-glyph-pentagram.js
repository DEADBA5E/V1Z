// dead-glyph-pentagram — the pentagram: the pentagon's five diagonals, forever.
//
// Draw a pentagon's diagonals and they cross in a smaller pentagon; draw its
// diagonals and the figure recurs without end, every length in it in golden
// ratio to the next. The pentalpha was the Pythagoreans' own sign. Here the
// recursion is drawn level on level: the star turns slowly with the mids, the
// lows swell the figure, each beat strikes the star's five points, and a drop
// fires the recursion — the star flashes down through its levels to the
// smallest and back. Light on nothing: only the star's lines are drawn.

const TAU = Math.PI * 2, PHI = (1 + Math.sqrt(5)) / 2;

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

// a regular pentagon's vertices, one vertex up
function pentagon(R, rot) {
  const pts = [];
  for (let k = 0; k < 5; k++) pts.push([R * Math.sin(rot + k * TAU / 5), -R * Math.cos(rot + k * TAU / 5)]);
  return pts;
}

export default {
  name: "dead-glyph-pentagram",
  about: "the pentagram and its recursion: each star's crossings make the next pentagon, in golden ratio without end; the beat strikes the points, a drop fires down the levels",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const ink = Math.min(1, 0.42 + 0.5 * c.full);
    const strike = Math.pow(1 - c.phase, 3);
    // the pentalpha stands point-up; it sways with the mids but never turns over
    const rot = 0.12 * c.mid * Math.sin(t * 0.23);
    const breathe = 1 + 0.05 * Math.sin(t * 0.9) * (0.4 + 0.6 * c.low);
    const R = Math.min(w, h) * 0.40 * breathe;

    // a drop fires down the levels: a flash that sweeps from the outermost
    // star to the smallest and back over a bar
    let fire = -1;
    if (d && d.age < 4 * beat) fire = (d.age / (4 * beat)) * 2;

    // the recursion: pentagon -> pentagram -> inner pentagon -> its pentagram.
    // Each level's pentagon is the last's diagonal crossings; the radius shrinks
    // by phi^2 each level.
    const LEVELS = 7;
    let rad = R, rr = rot;
    for (let L = 0; L < LEVELS; L++) {
      const pts = pentagon(rad, rr).map(([x, y]) => [cx + x, cy + y]);
      // how lit this level is: the drop's fire passes level by level
      const at = L / (LEVELS - 1) * 2;                    // 0..2 out and back
      const onFire = fire >= 0 ? Math.max(0, 1 - Math.abs(fire - at) * 3) : 0;
      // the pentagram: join every second vertex
      ctx.beginPath();
      for (let k = 0; k < 5; k++) {
        const a = pts[k], b = pts[(k + 2) % 5];
        ctx.moveTo(a[0], a[1]);
        ctx.lineTo(b[0], b[1]);
      }
      ctx.strokeStyle = `rgba(255,249,240,${Math.min(1, (0.30 + 0.22 * strike + 0.5 * onFire) * ink)})`;
      ctx.lineWidth = Math.max(0.6, rad * 0.012 * (1 + 0.5 * strike + onFire));
      ctx.stroke();
      // the pentagon itself, faint
      ctx.beginPath();
      ctx.moveTo(pts[0][0], pts[0][1]);
      for (let k = 1; k <= 5; k++) ctx.lineTo(pts[k % 5][0], pts[k % 5][1]);
      ctx.strokeStyle = `rgba(255,246,236,${(0.14 + 0.2 * onFire) * ink})`;
      ctx.lineWidth = Math.max(0.5, rad * 0.007);
      ctx.stroke();
      // recur: the diagonals' crossings are the next pentagon's vertices, at
      // radius rad/phi^2, rotated by half a turn of the pentagon's symmetry
      rad /= PHI * PHI;
      rr += Math.PI / 5;
      if (rad < 2) break;
    }

    // the five points of the outermost star, as small flames on the beat
    const outer = pentagon(R, rot).map(([x, y]) => [cx + x, cy + y]);
    for (const [x, y] of outer) {
      const pr = Math.max(1, R * 0.011) * (1 + 0.8 * strike);
      const g = ctx.createRadialGradient(x, y, 0, x, y, pr * 3);
      g.addColorStop(0, `rgba(255,252,246,${(0.35 + 0.55 * strike) * ink})`);
      g.addColorStop(1, "rgba(255,244,228,0)");
      ctx.fillStyle = g;
      ctx.beginPath(); ctx.arc(x, y, pr * 3, 0, TAU); ctx.fill();
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
