// dead-laser-chladni — a beam dwelling on a Chladni plate's nodal lines.
//
// A plate driven at a mode throws its sand to the lines that do not move, the
// nodes, and those lines trace the mode's figure. Here a scanned beam plays
// the plate: it runs along the nodal lines of a standing mode, u·sin(mx)·
// sin(ny) − sin(nx)·sin(my), and the mode is the music's — the bass picks m,
// the mids n, so the figure the beam draws is the one the track is humming.
// The kick re-fires the beam's bright head along the lines and a drop jumps
// the plate to a new mode. Light on nothing: only the nodal figure is drawn.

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

// The standing-wave field of a square plate: a mix of two modes. Its zero set
// is the nodal figure the sand gathers on.
function field(m, n, x, y, shake) {
  return Math.sin(m * Math.PI * x + shake) * Math.sin(n * Math.PI * y) -
         Math.sin(n * Math.PI * x) * Math.sin(m * Math.PI * y + shake);
}

export default {
  name: "dead-laser-chladni",
  about: "a beam dwelling on a Chladni plate's nodal lines: the bass picks the mode m, the mids n, the highs shake the plate; the drop jumps it to a new mode",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 2);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the mode: small whole numbers, the bass on m and the mids on n
    const m = 1 + Math.round(c.low * 5);
    const n = 2 + Math.round(c.mid * 5);
    // the highs shake the plate: a small wobble on the drive
    const shake = c.high * 0.6 * Math.sin(t * (3 + 6 * c.high));

    const cx = w / 2, cy = h / 2;
    const S = Math.min(w, h) * 0.44;
    const ink = Math.min(1, 0.5 + 0.5 * c.full);

    // March the plate and draw the nodal lines as glowing segments where the
    // field changes sign across a cell edge. One field grid is sampled once,
    // then both the row and column crossings read off it.
    const N = 88;
    const cell = (S * 2) / N;
    const grid = new Float32Array((N + 1) * (N + 1));
    for (let iy = 0; iy <= N; iy++) {
      const y = (iy / N) * 2 - 1;
      for (let ix = 0; ix <= N; ix++) {
        grid[iy * (N + 1) + ix] = field(m, n, (ix / N) * 2 - 1, y, shake);
      }
    }
    const haze = [];
    for (let iy = 0; iy <= N; iy++) {
      const y = (iy / N) * 2 - 1;
      const sy = cy + y * S;
      for (let ix = 1; ix <= N; ix++) {
        const pv = grid[iy * (N + 1) + ix - 1], v = grid[iy * (N + 1) + ix];
        if ((pv < 0) !== (v < 0)) {
          const x0 = ((ix - 1) / N) * 2 - 1, x1 = (ix / N) * 2 - 1;
          const fx = x0 + (x1 - x0) * (Math.abs(pv) / (Math.abs(pv) + Math.abs(v)));
          const sx = cx + fx * S;
          haze.push([sx - cell * 0.5, sy, sx + cell * 0.5, sy]);
        }
      }
    }
    for (let ix = 0; ix <= N; ix++) {
      const x = (ix / N) * 2 - 1;
      const sx = cx + x * S;
      for (let iy = 1; iy <= N; iy++) {
        const pv = grid[(iy - 1) * (N + 1) + ix], v = grid[iy * (N + 1) + ix];
        if ((pv < 0) !== (v < 0)) {
          const y0 = ((iy - 1) / N) * 2 - 1, y1 = (iy / N) * 2 - 1;
          const fy = y0 + (y1 - y0) * (Math.abs(pv) / (Math.abs(pv) + Math.abs(v)));
          const sy = cy + fy * S;
          haze.push([sx, sy - cell * 0.5, sx, sy + cell * 0.5]);
        }
      }
    }

    // the haze pass then the bright core, one batched path each
    const alpha = Math.min(1, (0.4 + 0.6 * c.full) * (0.6 + 0.4 * strike));
    for (const [lw, a, col] of [[cell * 2.6, alpha * 0.18, "255,240,224"], [cell * 1.1, alpha * 0.85, "255,251,244"]]) {
      ctx.beginPath();
      for (const [x0, y0, x1, y1] of haze) { ctx.moveTo(x0, y0); ctx.lineTo(x1, y1); }
      ctx.strokeStyle = `rgba(${col},${a})`;
      ctx.lineWidth = lw;
      ctx.lineCap = "round";
      ctx.stroke();
    }
    ctx.lineCap = "butt";

    // the beam's bright head where it dwells now, riding the figure
    const u = (t * (0.5 + c.full)) % 1;
    const ha = u * TAU;
    const hx = cx + S * Math.sin(m * ha + shake) * Math.cos(n * ha * 0.5);
    const hy = cy + S * Math.sin(n * ha) * Math.cos(m * ha * 0.5);
    const pr = Math.max(2, 3 * (1 + strike));
    const g = ctx.createRadialGradient(hx, hy, 0, hx, hy, pr * 6);
    g.addColorStop(0, `rgba(255,253,250,${0.65 + 0.35 * strike})`);
    g.addColorStop(1, "rgba(255,246,232,0)");
    ctx.fillStyle = g;
    ctx.beginPath(); ctx.arc(hx, hy, pr * 6, 0, TAU); ctx.fill();

    // the drop jumps the plate: a frame flash
    if (d && d.age < beat * 0.5) {
      const flash = Math.pow(1 - d.age / (beat * 0.5), 2);
      ctx.strokeStyle = `rgba(255,252,248,${0.4 * flash})`;
      ctx.lineWidth = 2;
      ctx.strokeRect(cx - S, cy - S, S * 2, S * 2);
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
