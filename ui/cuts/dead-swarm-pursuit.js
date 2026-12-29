// dead-swarm-pursuit — an ant mill: the pursuit curve, closing on itself.
//
// The old "four bugs" problem, run round a ring: every ant pursues the one
// ahead, and pursuit curves are logarithmic spirals into the centre — but
// army ants do not spiral in, they hold a mill: a marching ring that turns
// for days. The model here is cyclic pursuit with a desired spacing: chase
// the ant ahead, but fall back when you are on its heels. The ring breathes,
// wobbles into polygons as the pursuit tightens, and re-rounds itself. The
// beat marches the mill round (the whole ring steps); the mids set the
// pursuit angle, which makes the mill a many-pointed star that slowly turns;
// a drop collapses the ring into the spiral it always wanted to be — and the
// ants march back out. Light on nothing: only the ants and their faint track.

const TAU = Math.PI * 2;
const N = 160;                 // the ants
let px, py, vx, vy;
let last = -1, collapseFor = -2, trace = null, traceCtx = null;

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

function seed(w, h, n) {
  px = new Float32Array(N); py = new Float32Array(N);
  vx = new Float32Array(N); vy = new Float32Array(N);
  const rr = Math.min(w, h) * 0.34;
  for (let i = 0; i < N; i++) {
    const a = TAU * i / N + 0.08 * (hash(i * 3.1 + n) - 0.5);
    px[i] = w / 2 + (rr + 24 * (hash(i * 5.7 + n) - 0.5)) * Math.cos(a);
    py[i] = h / 2 + (rr + 24 * (hash(i * 7.3 + n) - 0.5)) * Math.sin(a);
    // marching round, each after the next
    vx[i] = -Math.sin(a) * 70; vy[i] = Math.cos(a) * 70;
  }
  // the track the mill leaves: a fading offscreen canvas
  trace = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(w, h) : Object.assign(document.createElement("canvas"), { width: w, height: h });
  traceCtx = trace.getContext("2d");
}

export default {
  name: "dead-swarm-pursuit",
  about: "an ant mill: cyclic pursuit round a ring, each ant chasing the one ahead with a spacing; the mids turn the mill into a turning star, the beat marches it, a drop collapses it into the spiral it always wanted",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const dn = d ? d.n : -1;

    if (last < 0 || t < last || t - last > 2 || !trace) seed(w, h, dn + 1);
    if (d && d.age < 0.12 && collapseFor !== dn) {
      // a drop: every ant turns hard inward — the mill falls into its spiral
      collapseFor = dn;
      for (let i = 0; i < N; i++) {
        const dx = w / 2 - px[i], dy = h / 2 - py[i], m = Math.hypot(dx, dy) || 1;
        vx[i] = dx / m * 240; vy[i] = dy / m * 240;
      }
    }
    const dt = Math.min(0.1, Math.max(0, t - (last < 0 ? t : last)));
    last = t;

    // pursuit with spacing: chase the ant ahead, brake at its heels; the mids
    // slew the pursuit angle off the leader, which folds the ring into a star
    const want = 26 + 30 * (1 - c.low);          // spacing the mill keeps; bass packs it
    const slew = (c.mid - 0.35) * 0.9;           // off-axis pursuit: the star's points
    const march = 60 + 120 * Math.pow(1 - c.phase, 2); // the beat's step
    if (dt > 0) {
      for (let i = 0; i < N; i++) {
        const j = (i + 1) % N;
        const dx = px[j] - px[i], dy = py[j] - py[i];
        const dist = Math.hypot(dx, dy) || 1;
        const ux = dx / dist, uy = dy / dist;
        // pursue, but slew off the direct line by the chase angle
        const cs = Math.cos(slew), sn = Math.sin(slew);
        const ax = ux * cs - uy * sn, ay = ux * sn + uy * cs;
        const close = (dist - want) / want;      // + too far, − too close
        const speed = 90 * Math.max(-0.6, Math.min(2.2, close * 2)) ;
        vx[i] += (ax * (march + speed) - vx[i]) * 3.2 * dt;
        vy[i] += (ay * (march + speed) - vy[i]) * 3.2 * dt;
        px[i] += vx[i] * dt; py[i] += vy[i] * dt;
      }
    }

    // the mill's faint track: ants draw into the trace, which fades
    traceCtx.globalCompositeOperation = "destination-out";
    traceCtx.fillStyle = "rgba(0,0,0,0.045)";
    traceCtx.fillRect(0, 0, w, h);
    traceCtx.globalCompositeOperation = "lighter";
    traceCtx.strokeStyle = "rgba(255,246,236,0.5)";
    traceCtx.lineWidth = 1;
    traceCtx.beginPath();
    for (let i = 0; i < N; i++) {
      const sp = Math.hypot(vx[i], vy[i]) || 1;
      traceCtx.moveTo(px[i] - vx[i] / sp * 2, py[i] - vy[i] / sp * 2);
      traceCtx.lineTo(px[i], py[i]);
    }
    traceCtx.stroke();

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.globalAlpha = 0.5;
    ctx.drawImage(trace, 0, 0);
    ctx.globalAlpha = 1;
    // the ants themselves: bright strokes along the march
    ctx.lineCap = "round";
    ctx.beginPath();
    for (let i = 0; i < N; i++) {
      const sp = Math.hypot(vx[i], vy[i]) || 1;
      const L = 3.8;
      ctx.moveTo(px[i] - vx[i] / sp * L, py[i] - vy[i] / sp * L);
      ctx.lineTo(px[i] + vx[i] / sp * L, py[i] + vy[i] / sp * L);
    }
    ctx.strokeStyle = "rgba(255,251,244,0.75)";
    ctx.lineWidth = 1.6;
    ctx.stroke();
    ctx.globalCompositeOperation = "source-over";
  },
};
