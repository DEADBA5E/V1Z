// dead-scope-vectorscope — a stereo vectorscope (goniometer): the two audio
// channels plotted against each other, the way a mastering desk shows the
// stereo image.
//
// The left and right channels are synthesised from the three bands at a
// beat-locked fundamental: mono content lies on the diagonal, stereo width
// opens the trace into an ellipse. The dot traces the field leaving a
// phosphor comet trail, so the stereo image accumulates as a glowing cloud;
// the highs open the image wide, the bass fattens the dot, a drop blooms the
// whole field.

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
  name: "dead-scope-vectorscope",
  about: "a stereo vectorscope: two synthesised channels plotted against each other, the stereo image as a glowing comet cloud; the highs open it wide, a drop blooms it",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const cx = w / 2, cy = h / 2;
    const len = 60 / r.bpm;
    const w0 = TAU / len;
    const drop = lastDrop(r, t);
    const bloom = drop ? Math.max(0, 1 - drop.age / len) : 0;

    // stereo width: the highs open the image, with a slow ambient drift
    const width = 0.3 + 0.5 * band(r, t, "high") + 0.3 * Math.sin(t * 0.7);

    // the two channels at a time u
    const ch = (u) => {
      const low = band(r, u, "low"), mid = band(r, u, "mid"), high = band(r, u, "high");
      const ph = w0 * u;
      const L = low * Math.sin(ph) + 0.7 * high * Math.sin(2 * ph + 0.7);
      const R = mid * Math.sin(ph + width * TAU) + 0.55 * low * Math.sin(3 * ph + 1.3);
      return { L, R, full: (low + mid + high) / 3 };
    };

    // map a channel pair onto the frame
    const R0 = Math.min(w, h) * 0.42 * (1 + 0.45 * bloom);
    const at = (u) => {
      const { L, R } = ch(u);
      return [cx + L * R0, cy + R * R0];
    };

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    // the comet trail: the dot's recent path, fading with age
    const trail = 144;
    const dt = len / 48;
    let [px0, py0] = at(t - trail * dt);
    for (let k = trail - 1; k >= 1; k--) {
      const u = t - k * dt;
      const [x0, y0] = at(u);
      const age = k / trail;
      const { full } = ch(u);
      const alpha = (1 - age) * (1 - age) * 0.6 * (0.4 + 0.6 * full);
      ctx.strokeStyle = `rgba(255,252,246,${alpha})`;
      ctx.lineWidth = Math.max(0.6, (1 - age) * (1.4 + 2.2 * band(r, u, "high")));
      ctx.beginPath();
      ctx.moveTo(x0, y0);
      ctx.lineTo(px0, py0);
      ctx.stroke();
      px0 = x0; py0 = y0;
    }

    // the beam: a bright head with a soft halo
    const [hx, hy] = at(t);
    const { full } = ch(t);
    ctx.strokeStyle = `rgba(255,254,252,${0.7 + 0.3 * full})`;
    ctx.lineWidth = 1.5;
    ctx.beginPath();
    ctx.arc(hx, hy, 1.5, 0, TAU);
    ctx.stroke();
    ctx.fillStyle = `rgba(255,255,254,${0.5 + 0.4 * full + 0.4 * bloom})`;
    ctx.beginPath();
    ctx.arc(hx, hy, Math.max(1.4, 2 + 3 * band(r, t, "low")), 0, TAU);
    ctx.fill();

    ctx.globalCompositeOperation = "source-over";
  },
};
