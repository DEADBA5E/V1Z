// dead-bio-neuron — a neuron firing: a cell body with a branching tree of
// dendrites, and one long axon down which an action potential travels. The
// pulse is a sech-squared bump of membrane voltage — the travelling-wave shape
// of the Hodgkin–Huxley action potential — and it jumps between the axon's
// nodes of Ranvier the way a real myelinated axon conducts saltatory. Every
// beat the cell fires one spike from the hillock; it races to the terminal
// and the synapse flashes when it lands. The highs set how fast it travels,
// the mids sway the dendrites. A drop is a volley: the whole dendritic tree
// lights and a burst of spikes runs the axon.

const TAU = Math.PI * 2;
const hash = (n) => { const x = Math.sin(n * 127.1) * 43758.5453; return x - Math.floor(x); };

function clock(r, t) {
  const beats = r.beats, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, u = Math.max(0, Math.min(e.full.length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

// a deterministic little RNG so the neuron keeps its shape every frame
function rng(seed) {
  let s = (0x9e3779b9 ^ (seed * 2654435761)) >>> 0;
  return () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
}

// the dendritic tree, grown once
function growDendrites(sx, sy, R, nd) {
  const rnd = rng(17);
  const segs = [];
  const grow = (x, y, ang, depth, L) => {
    const nx = x + Math.cos(ang) * L, ny = y + Math.sin(ang) * L;
    segs.push([x, y, nx, ny, depth]);
    if (depth <= 0) return;
    const spread = 0.5 + 0.35 * rnd();
    const n = depth > 1 ? 2 : 1;
    for (let k = 0; k < n; k++) {
      const na = ang + (k === 0 ? -spread : spread) + (rnd() - 0.5) * 0.22;
      grow(nx, ny, na, depth - 1, L * (0.7 + 0.08 * rnd()));
    }
  };
  for (let k = 0; k < nd; k++) {
    const ang = Math.PI + (k - (nd - 1) / 2) * 0.6 + (rnd() - 0.5) * 0.2;
    grow(sx, sy, ang, 3, R * 3.1);
  }
  return segs;
}

export default {
  name: "dead-bio-neuron",
  about: "a neuron firing: a dendritic tree, an axon, and a sech-squared action potential that jumps between the nodes of Ranvier every beat; a drop lights the whole tree",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const beatLen = 60 / r.bpm;
    const d = lastDrop(r, t);
    const sx = w * 0.24, sy = h * 0.5;
    const R = Math.min(w, h) * 0.05;

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";
    ctx.lineCap = "round";
    ctx.lineJoin = "round";

    // the dendritic tree, lit by the mids and, on a drop, all at once
    const segs = growDendrites(sx, sy, R, 4);
    const sway = c.mid * 0.05;
    const dropGlow = d && d.age < beatLen * 1.5 ? Math.sin(Math.PI * Math.min(1, d.age / (beatLen * 1.5))) : 0;
    // near branches bright, far tips faint
    for (const near of [true, false]) {
      ctx.strokeStyle = `rgba(255,255,250,${near ? 0.75 + 0.25 * dropGlow : 0.4 + 0.3 * dropGlow})`;
      ctx.lineWidth = near ? 1.1 : 0.8;
      ctx.beginPath();
      for (const [x1, y1, x2, y2, depth] of segs) {
        if ((depth >= 2) !== near) continue;
        const a = Math.sin(sway * 18 + depth * 1.2) * R * 0.7 * (4 - depth) / 4;
        ctx.moveTo(x1, y1 + a);
        ctx.lineTo(x2, y2 + a);
      }
      ctx.stroke();
    }

    // the soma
    ctx.strokeStyle = "rgba(255,255,252,0.8)";
    ctx.lineWidth = 1.2;
    ctx.beginPath();
    for (let k = 0; k <= 40; k++) {
      const a = k / 40 * TAU;
      const rr = R * 1.5 * (1 + 0.12 * Math.sin(a * 3 + t * 0.7));
      const x = sx + Math.cos(a) * rr, y = sy + Math.sin(a) * rr;
      if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.stroke();
    // the nucleus
    ctx.beginPath(); ctx.arc(sx, sy, R * 0.55, 0, TAU); ctx.stroke();

    // the axon: a wavy path to the right, with nodes of Ranvier
    const rnd = rng(29);
    const axN = 48;
    const ax = [];
    const axLen = w * 0.66;
    for (let k = 0; k <= axN; k++) {
      const u = k / axN;
      ax.push([sx + u * axLen, sy + Math.sin(u * Math.PI * 2.1 + 0.6) * h * 0.035 + (rnd() - 0.5) * h * 0.012]);
    }
    ctx.strokeStyle = "rgba(255,255,252,0.65)";
    ctx.lineWidth = 1.1;
    ctx.beginPath();
    for (let k = 0; k <= axN; k++) { if (k === 0) ctx.moveTo(ax[k][0], ax[k][1]); else ctx.lineTo(ax[k][0], ax[k][1]); }
    ctx.stroke();
    // the nodes of Ranvier: little gaps in the myelin
    ctx.strokeStyle = "rgba(255,255,252,0.35)";
    ctx.lineWidth = 0.7;
    ctx.beginPath();
    for (let k = 3; k < axN - 2; k += 4) {
      const [x, y] = ax[k];
      ctx.moveTo(x - 2, y - 4); ctx.lineTo(x + 2, y + 4);
      ctx.moveTo(x + 2, y - 4); ctx.lineTo(x - 2, y + 4);
    }
    ctx.stroke();

    // the terminal boutons
    ctx.strokeStyle = "rgba(255,255,252,0.6)";
    ctx.lineWidth = 0.9;
    ctx.beginPath();
    const tip = ax[axN];
    for (let k = -1; k <= 1; k++) {
      const ex = tip[0] + 12, ey = tip[1] + k * 9;
      ctx.moveTo(tip[0], tip[1]); ctx.lineTo(ex, ey);
    }
    ctx.stroke();

    // the action potential: a sech-squared bump racing down the axon each beat
    const speed = axLen / (beatLen * (0.55 - 0.25 * c.high));
    const fire = (beatT) => {
      const pos = (t - beatT) * speed;
      if (pos < -4 || pos > axLen + 6) return;
      const u = Math.max(0, Math.min(axN, pos / axLen * axN));
      const k = Math.round(u);
      const [x, y] = ax[k];
      const s = pos - k / axN * axLen;                       // along the local segment
      const gauss = Math.exp(-(s * s) / (2 * 7 * 7));
      ctx.fillStyle = `rgba(255,255,255,${0.9 * gauss})`;
      ctx.beginPath(); ctx.arc(x, y, 4.5 * gauss + 1.2, 0, TAU); ctx.fill();
      // the depolarised stretch of membrane behind it
      ctx.strokeStyle = `rgba(255,255,252,${0.5 * gauss})`;
      ctx.lineWidth = 3 * gauss + 0.5;
      ctx.beginPath(); ctx.moveTo(x, y); ctx.lineTo(x - 14 * gauss, y); ctx.stroke();
      // the synapse flashes as the pulse lands
      if (pos > axLen - 4 && pos < axLen + 4) {
        for (let k = -1; k <= 1; k++) {
          ctx.fillStyle = "rgba(255,255,255,0.8)";
          ctx.beginPath(); ctx.arc(tip[0] + 12, tip[1] + k * 9, 2.6, 0, TAU); ctx.fill();
        }
      }
    };
    for (let b = Math.max(0, c.beat - 1); b <= c.beat; b++) fire(r.beats[b]);
    if (d && d.age < beatLen) {
      fire(d.t + 0.04);
      fire(d.t + 0.1);
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
