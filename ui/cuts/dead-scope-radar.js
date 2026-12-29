// dead-scope-radar — a radar scope: a beam sweeping round, the waveform laid
// along the radius, and a phosphor afterglow fading what the beam has passed.
//
// One revolution a beat, so the beam is locked to the signal's fundamental:
// the three bands are the harmonics of the radius as the beam goes round, and
// the picture it leaves is a ring whose distance from the centre is the
// waveform. The afterglow is brightest just behind the beam and dies away
// ahead of it; a drop throws the radius out wide.

const TAU = Math.PI * 2;

function band(r, t, key) {
  const e = r.energy;
  const u = Math.max(0, Math.min(e[key].length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e[key].length - 1, i + 1), f = u - i;
  return e[key][i] + (e[key][j] - e[key][i]) * f;
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-scope-radar",
  about: "a radar scope: the beam sweeps one turn a beat, the radius is the waveform, and the afterglow fades what the beam has passed",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const len = 60 / r.bpm;
    const w0 = TAU / len;
    const R0 = Math.min(w, h) * 0.42;

    const wave = (u) => {
      const low = band(r, u, "low"), mid = band(r, u, "mid"), high = band(r, u, "high");
      const ph = w0 * u;
      return low * Math.sin(ph) + 0.7 * mid * Math.sin(2 * ph + 0.6) + 0.5 * high * Math.sin(4 * ph + 1.3);
    };

    const drop = lastDrop(r, t);
    const surge = drop ? Math.max(0, 1 - drop.age / len) : 0;
    const depth = 0.34 * (1 + 0.45 * surge);
    const beam = TAU * ((t / len) % 1);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // range rings
    ctx.strokeStyle = "rgba(255,255,250,0.09)";
    ctx.lineWidth = 1;
    for (const f of [0.33, 0.66, 1]) {
      ctx.beginPath();
      ctx.arc(cx, cy, R0 * f, 0, TAU);
      ctx.stroke();
    }
    // cross hairs
    ctx.strokeStyle = "rgba(255,255,250,0.05)";
    ctx.beginPath();
    ctx.moveTo(cx - R0, cy); ctx.lineTo(cx + R0, cy);
    ctx.moveTo(cx, cy - R0); ctx.lineTo(cx, cy + R0);
    ctx.stroke();

    // the revealed ring: points behind the beam, fading with age
    const N = 180;
    const full = (band(r, t, "low") + band(r, t, "mid") + band(r, t, "high")) / 3;
    let [x0, y0] = [cx + R0 * (1 + depth * wave(t)) * Math.cos(beam), cy + R0 * (1 + depth * wave(t)) * Math.sin(beam)];
    for (let i = 1; i <= N; i++) {
      const age = i / N;
      const u = t - age * len;
      const phi = beam - age * TAU;
      const rad = R0 * (1 + depth * wave(u));
      const x = cx + rad * Math.cos(phi);
      const y = cy + rad * Math.sin(phi);
      const glow = Math.pow(1 - age, 1.3);
      ctx.strokeStyle = `rgba(255,252,244,${(glow * (0.5 + 0.5 * band(r, u, "low")) + 0.05).toFixed(3)})`;
      ctx.lineWidth = Math.max(0.7, 1.3 + 1.4 * band(r, u, "high") * (1 - age));
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.lineTo(x, y);
      ctx.stroke();
      x0 = x; y0 = y;
    }

    // the beam and its bright head
    const bx = cx + R0 * (1 + depth * wave(t)) * Math.cos(beam);
    const by = cy + R0 * (1 + depth * wave(t)) * Math.sin(beam);
    ctx.strokeStyle = `rgba(255,255,250,${0.4 + 0.3 * surge})`;
    ctx.lineWidth = 1.4;
    ctx.beginPath();
    ctx.moveTo(cx, cy);
    ctx.lineTo(bx, by);
    ctx.stroke();
    ctx.fillStyle = `rgba(255,255,254,${0.6 + 0.4 * full})`;
    ctx.beginPath();
    ctx.arc(bx, by, Math.max(1.5, 2.2 + 3 * surge), 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
