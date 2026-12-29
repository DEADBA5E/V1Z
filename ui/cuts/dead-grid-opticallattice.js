// dead-grid-opticallattice — the bright sites of an optical lattice: light
// standing still in a grid.
//
// Counter-propagating laser beams make a standing wave, and four of them —
// a pair along x, a pair along y — interfere to
//   I(x, y) ∝ (cos kx + cos ky)² ,
// whose maxima are a square lattice of bright spots at the nodes where atoms
// are trapped. The lattice constant is half the wavelength, so the bass — the
// wavelength — sets the spacing: deep bass, tight lattice. The mids shear the
// lattice square into an oblique one, the highs are the beam power (the
// brightness), each beat the sites swell, and a drop flashes every site
// together, the trapped atoms fluorescing, then lets the lattice relax. Light
// on nothing: only the bright sites and their faint halos are drawn.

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

const TAU = Math.PI * 2;

export default {
  name: "dead-grid-opticallattice",
  about: "an optical lattice: bright sites where standing laser waves trap atoms; the bass is the wavelength (the spacing), the mids shear the lattice, a drop flashes every site",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);
    const strike = Math.pow(1 - c.phase, 2);
    const dropGlow = d && d.age < beat * 1.5 ? Math.pow(1 - d.age / (beat * 1.5), 2) : 0;

    const cx = w / 2, cy = h / 2;
    // the wavelength: deep bass, tight lattice
    const s = 26 + 42 * (1 - c.low);
    const sh = 0.9 * (c.mid - 0.5);        // shear the square into an oblique lattice
    const power = 0.55 + 0.35 * c.high;     // the beam power: the brightness

    const M = Math.ceil(w / s) + 2, N = Math.ceil(h / s) + 2;
    const cores = [], halos = [];
    const rad = 2.6 + 1.0 * strike + 1.4 * dropGlow;
    const haloR = rad * 3.0;
    for (let m = 0; m < M; m++) {
      for (let n = 0; n < N; n++) {
        const y0 = (n - (N - 1) / 2) * s;
        const x0 = (m - (M - 1) / 2) * s + sh * y0;
        const px = cx + x0, py = cy + y0;
        if (px < -haloR || px > w + haloR || py < -haloR || py > h + haloR) continue;
        cores.push(px, py);
        halos.push(px, py);
      }
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    ctx.fillStyle = `rgba(255,252,248,${0.15 + 0.07 * c.high})`;
    ctx.beginPath();
    for (let k = 0; k < halos.length; k += 2) { ctx.moveTo(halos[k] + haloR, halos[k + 1]); ctx.arc(halos[k], halos[k + 1], haloR, 0, TAU); }
    ctx.fill();

    ctx.fillStyle = `rgba(255,254,250,${Math.min(0.9, power + 0.3 * strike + 0.5 * dropGlow)})`;
    ctx.beginPath();
    for (let k = 0; k < cores.length; k += 2) { ctx.moveTo(cores[k] + rad, cores[k + 1]); ctx.arc(cores[k], cores[k + 1], rad, 0, TAU); }
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
