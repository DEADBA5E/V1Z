// dead-swarm-physarum — a slime mould growing its network over the scene.
//
// Physarum polycephalum, simulated the way Jones's agents do it: each agent
// moves straight, deposits pheromone, and turns toward whichever of three
// forward sensors smells strongest. From those two rules the swarm builds the
// slime's own network — the minimal, fault-tolerant web that won it the Ig
// Nobel for out-routing the Tokyo rail engineers. The web is drawn as the
// trail field itself, bright where the mould runs thick; the mids set the
// agents' turn rate (how exploratory the web is), the lows the deposit (how
// bold the trunk lines), and a drop scatters the agents so the web is torn
// down and grown again. Light on nothing: only the web.

const GW = 240, GH = 135, GN = GW * GH;   // the trail field
const N = 1400;                            // agents
let trail, trail2, agx, agy, aga;          // field and agent state
let last = -1, owed = 0, dish = null, pixels = null;
let tornFor = -2;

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
const TAU = Math.PI * 2;

function seed(w, h, n) {
  trail = new Float32Array(GN); trail2 = new Float32Array(GN);
  agx = new Float32Array(N); agy = new Float32Array(N); aga = new Float32Array(N);
  for (let i = 0; i < N; i++) {
    // born in a loose ring: the plasmodium's fan
    const a = TAU * hash(i * 1.31 + n), rr = (0.1 + 0.25 * hash(i * 3.7 + n)) * GH;
    agx[i] = GW / 2 + rr * Math.cos(a); agy[i] = GH / 2 + rr * Math.sin(a);
    aga[i] = a; // facing outward
  }
}

const SENSE_A = 0.45, SENSE_D = 9;   // sensor angle and distance (grid px)

function agentStep(turn, deposit) {
  for (let i = 0; i < N; i++) {
    const x = agx[i], y = agy[i], a = aga[i];
    // three forward sensors: left, ahead, right
    const sl = sense(x, y, a - SENSE_A);
    const sa = sense(x, y, a);
    const sr = sense(x, y, a + SENSE_A);
    if (sa >= sl && sa >= sr) { /* keep course */ }
    else if (sl > sr) aga[i] = a - turn * (0.5 + hash(i + x));
    else aga[i] = a + turn * (0.5 + hash(i * 3 + y));
    const s = 1.15;
    let nx = x + Math.cos(aga[i]) * s, ny = y + Math.sin(aga[i]) * s;
    // the field's walls reflect as a random turn
    if (nx < 1 || nx >= GW - 1 || ny < 1 || ny >= GH - 1) {
      nx = Math.max(1, Math.min(GW - 2, nx)); ny = Math.max(1, Math.min(GH - 2, ny));
      aga[i] = TAU * hash(i * 7 + nx + ny);
    }
    agx[i] = nx; agy[i] = ny;
    trail[(ny | 0) * GW + (nx | 0)] += deposit;
  }
}

function sense(x, y, a) {
  const sx = Math.max(0, Math.min(GW - 1, Math.round(x + Math.cos(a) * SENSE_D)));
  const sy = Math.max(0, Math.min(GH - 1, Math.round(y + Math.sin(a) * SENSE_D)));
  return trail[sy * GW + sx];
}

// the field diffuses and evaporates
function fieldStep(decay) {
  for (let y = 0; y < GH; y++) {
    const up = ((y + GH - 1) % GH) * GW, at = y * GW, down = ((y + 1) % GH) * GW;
    for (let x = 0; x < GW; x++) {
      const l = (x + GW - 1) % GW, r = (x + 1) % GW;
      const sum = trail[up + l] + trail[up + x] + trail[up + r] + trail[at + l] + trail[at + x] + trail[at + r] + trail[down + l] + trail[down + x] + trail[down + r];
      trail2[at + x] = Math.max(0, (sum / 9) * decay - 0.004);
    }
  }
  [trail, trail2] = [trail2, trail];
}

export default {
  name: "dead-swarm-physarum",
  about: "a slime mould's network, grown by agents that deposit and follow pheromone: the mids set how exploratory it is, the lows how bold the trunks, a drop tears the web down to grow again",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const c = clock(r, t);
    const d = lastDrop(r, t);
    const dn = d ? d.n : -1;

    if (last < 0 || t < last || t - last > 2) { seed(w, h, dn + 1); owed = 30; }
    if (d && d.age < 0.12 && tornFor !== dn) {
      // a drop tears the web: scatter every agent, let the field evaporate
      tornFor = dn;
      for (let i = 0; i < N; i++) {
        agx[i] = GW * hash(i * 1.7 + dn); agy[i] = GH * hash(i * 3.1 + dn);
        aga[i] = TAU * hash(i * 5.3 + dn);
      }
      for (let i = 0; i < GN; i++) trail[i] *= 0.15;
    }

    // the sim runs at ~30 steps a second: exploratory turning on the mids,
    // bold deposit on the lows, evaporation a touch slower so webs persist
    owed += Math.min(0.1, Math.max(0, t - last)) * 30;
    last = t;
    let n = Math.min(4, owed | 0);
    owed -= n;
    const turn = 0.35 + 0.55 * c.mid;
    const deposit = 0.6 + 1.6 * c.low;
    while (n-- > 0) { agentStep(turn, deposit); fieldStep(0.965); }

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(GW, GH) : Object.assign(document.createElement("canvas"), { width: GW, height: GH });
      pixels = dish.getContext("2d").createImageData(GW, GH);
    }
    const px = pixels.data;
    for (let i = 0, o = 0; i < GN; i++, o += 4) {
      // the web, bright where the mould runs thick; a soft threshold keeps it lacy
      const v = trail[i];
      const b = v * v / (v * v + 2.2);
      px[o] = 255; px[o + 1] = 250; px[o + 2] = 241;
      px[o + 3] = 255 * Math.min(0.62, b * 1.35);
    }
    dish.getContext("2d").putImageData(pixels, 0, 0);

    ctx.clearRect(0, 0, w, h);
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.globalCompositeOperation = "lighter";
    ctx.drawImage(dish, 0, 0, w, h);
    ctx.globalCompositeOperation = "source-over";
  },
};
