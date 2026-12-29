// dead-swarm-embers — a fire's worth of embers rising off the floor.
//
// Each ember is a coal with a little buoyancy and a little drag, riding a
// turbulent flow (curl noise: divergence-free, so the air neither gathers nor
// thins, it only swirls). An ember's glow is its temperature: born white-hot
// at the floor, cooling as it climbs, stoked brighter when the highs crackle,
// and winking as its own turbulence buffet it. The lows feed the fire: the
// bass sets how many coals are alight and how hard they rise. A drop throws
// up a whole log's worth at once — a fountain of sparks that the flow bends
// and tears. Light on nothing: only the coals and their smokeless glow.

const TAU = Math.PI * 2;
const N = 380;
let px, py, vx, vy, temp, life, maxLife, wob;
let last = -1, stokeFor = -2, glow = null;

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
  let out = null, n = -1;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { out = m; n++; } }
  return out && { ...out, age: t - out.t, n };
}

const hash = (n) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

// a cheap divergence-free-ish flow: two sine fields cross-fed (a poor man's curl noise)
function flow(x, y, t, s) {
  const u = Math.sin(y * 0.006 + t * 0.7) + Math.sin((x + y) * 0.004 - t * 0.43);
  const v = Math.cos(x * 0.005 - t * 0.61) + Math.cos((x - y) * 0.0045 + t * 0.37);
  return [u * s, v * s];
}

function makeGlow() {
  const S = 32;
  const cv = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(S, S) : Object.assign(document.createElement("canvas"), { width: S, height: S });
  const g2 = cv.getContext("2d");
  const g = g2.createRadialGradient(S / 2, S / 2, 0, S / 2, S / 2, S / 2);
  g.addColorStop(0, "rgba(255,252,244,1)");
  g.addColorStop(0.35, "rgba(255,248,236,0.35)");
  g.addColorStop(1, "rgba(255,246,230,0)");
  g2.fillStyle = g;
  g2.fillRect(0, 0, S, S);
  return cv;
}

function born(i, w, h, t, hot) {
  px[i] = w * hash(i * 1.9 + t * 0.13);
  py[i] = h + 6;
  const a = -Math.PI / 2 + (hash(i * 3.1 + t) - 0.5) * 0.7;
  const sp = (30 + 60 * hash(i * 5.3 + t)) * hot;
  vx[i] = Math.cos(a) * sp; vy[i] = Math.sin(a) * sp * 1.6;
  temp[i] = 0.7 + 0.5 * hash(i * 7.7 + t);
  maxLife[i] = 3.5 + 4 * hash(i * 9.1 + t);
  life[i] = maxLife[i];
  wob[i] = TAU * hash(i * 11.3 + t);
}

export default {
  name: "dead-swarm-embers",
  about: "embers riding a turbulent flow off the floor: born hot, cooling as they climb; the bass feeds the fire, the highs make them crackle, a drop throws a fountain of sparks",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const dn = d ? d.n : -1;
    if (!glow) glow = makeGlow();
    if (last < 0 || t < last || t - last > 2) {
      px = new Float32Array(N); py = new Float32Array(N);
      vx = new Float32Array(N); vy = new Float32Array(N);
      temp = new Float32Array(N); life = new Float32Array(N);
      maxLife = new Float32Array(N); wob = new Float32Array(N);
      for (let i = 0; i < N; i++) { born(i, w, h, i * 0.7 + dn, 1); py[i] = h * hash(i * 2.3 + 7); life[i] *= hash(i + dn); }
    }
    if (d && d.age < 0.15 && stokeFor !== dn) {
      // a drop throws a log on: a fountain of sparks from the middle third
      stokeFor = dn;
      for (let i = 0; i < N; i++) {
        if (hash(i * 3.7 + dn) > 0.55) continue;
        px[i] = w * (0.25 + 0.5 * hash(i + dn));
        py[i] = h * (0.75 + 0.25 * hash(i * 2 + dn));
        const a = -Math.PI / 2 + (hash(i * 5 + dn) - 0.5) * 1.4;
        const sp = 160 + 240 * hash(i * 7 + dn);
        vx[i] = Math.cos(a) * sp; vy[i] = Math.sin(a) * sp;
        temp[i] = 1.3; life[i] = maxLife[i] = 2.5 + 2.5 * hash(i * 9 + dn);
      }
    }

    const dt = Math.min(0.1, Math.max(0, t - (last < 0 ? t : last)));
    last = t;
    const feed = 0.4 + 1.1 * c.low;         // the bass stokes the fire
    const crackle = c.high;                 // the highs make it spark
    const stir = 26 + 30 * c.mid;           // the mids stir the air
    if (dt > 0) {
      for (let i = 0; i < N; i++) {
        life[i] -= dt;
        if (life[i] <= 0 || py[i] < -20) {
          // only reborn as fast as the bass feeds the fire
          if (hash(i * 13.7 + t) < feed * 0.65) born(i, w, h, t, 0.8 + 0.5 * c.low);
          else { life[i] = 0.05; py[i] = -30; }
          continue;
        }
        const [fu, fv] = flow(px[i], py[i], t + wob[i], stir);
        // buoyancy rises with temperature; drag settles the coal into the flow
        vy[i] += (-46 * temp[i] - 8) * dt;
        vx[i] += (fu - vx[i]) * 1.6 * dt;
        vy[i] += (fv - vy[i] * 0.2) * 0.5 * dt;
        px[i] += vx[i] * dt; py[i] += vy[i] * dt;
        temp[i] = Math.max(0.12, temp[i] - dt * 0.22 + crackle * dt * 0.5 * (hash(i * 3 + Math.floor(t * 9)) > 0.93 ? 1 : 0));
      }
    }

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    // each coal: a glow sized and dimmed by its temperature, winking as it tumbles
    for (let i = 0; i < N; i++) {
      if (life[i] <= 0 || py[i] < -10 || py[i] > h + 10) continue;
      const flick = 0.75 + 0.25 * Math.sin(t * (6 + hash(i) * 6) + wob[i]);
      const b = Math.min(1.2, temp[i]) * flick * Math.min(1, life[i] / (0.2 * maxLife[i]));
      if (b < 0.03) continue;
      const rad = 1.6 + 3.4 * Math.min(1, temp[i]);
      ctx.globalAlpha = Math.min(1, b);
      ctx.drawImage(glow, px[i] - rad * 2, py[i] - rad * 2, rad * 4, rad * 4);
    }
    ctx.globalAlpha = 1;
    ctx.globalCompositeOperation = "source-over";
  },
};
