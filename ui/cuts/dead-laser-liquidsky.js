// dead-laser-liquidsky — the rolling sheet a laser lays over the crowd.
//
// Through haze a fanned beam becomes a soft sheet of light; aim it low and
// sweep it and the sheet rolls over the room like a slow sky. Here it is one
// broad band whose near edge undulates with the music: the mids write the
// waves along its crest, the bass swells the whole sheet, and the highs send
// fine ripples down it. The kick flashes the crest and a drop throws the
// sheet high and lets it pour back down. Light on nothing: only the sheet's
// glow and its bright lip are drawn, the room shows through below.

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

export default {
  name: "dead-laser-liquidsky",
  about: "a rolling sheet of light over the crowd: the mids write the waves on its crest, the bass swells it, the highs ripple it; the drop throws it high and lets it pour down",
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

    // where the sheet sits: the bass swells it up the frame
    let swell = 0.55 + 0.18 * c.low;
    // a drop throws the sheet high, then it pours back down over two bars
    if (d && d.age < 2 * beat) swell -= 0.2 * Math.sin(Math.PI * Math.min(1, d.age / (2 * beat)));
    const base = h * swell;

    // the crest: a sum of slow waves the mids drive, with a fine ripple from
    // the highs riding on top
    const N = 140;
    const lip = [];
    for (let k = 0; k <= N; k++) {
      const x = (k / N) * w;
      const u = k / N;
      const wave =
        Math.sin(u * 5.0 + t * (0.5 + 0.5 * c.mid)) * 0.5 +
        Math.sin(u * 9.0 - t * (0.35 + 0.6 * c.mid) + 2.0) * 0.3 +
        Math.sin(u * 3.0 + t * 0.2 + 4.0) * 0.2;
      const ripple = c.high * 0.35 * Math.sin(u * 40 - t * (4 + 6 * c.high));
      const amp = h * (0.05 + 0.05 * c.mid);
      lip.push([x, base - (wave * amp + ripple * h * 0.02)]);
    }

    // the sheet: a soft fill from the lip down, strongest at the lip
    const depth = h * (0.34 + 0.12 * c.low);
    const grad = ctx.createLinearGradient(0, base - h * 0.1, 0, base + depth);
    const ink = Math.min(1, 0.5 + 0.5 * c.full);
    grad.addColorStop(0, `rgba(255,249,240,${0.72 * ink + 0.28 * strike})`);
    grad.addColorStop(0.25, `rgba(255,244,230,${0.36 * ink})`);
    grad.addColorStop(1, "rgba(255,238,220,0)");
    ctx.fillStyle = grad;
    ctx.beginPath();
    ctx.moveTo(0, h);
    for (const [x, y] of lip) ctx.lineTo(x, y);
    ctx.lineTo(w, h);
    ctx.closePath();
    ctx.fill();

    // the bright lip along the crest, flashing on the kick
    ctx.beginPath();
    for (let k = 0; k <= N; k++) {
      const [x, y] = lip[k];
      if (k === 0) ctx.moveTo(x, y); else ctx.lineTo(x, y);
    }
    ctx.strokeStyle = `rgba(255,252,248,${Math.min(1, (0.65 + 0.35 * strike) * (0.65 + 0.35 * c.full))})`;
    ctx.lineWidth = Math.max(1.2, 2.4 + 3.4 * strike);
    ctx.stroke();

    ctx.globalCompositeOperation = "source-over";
  },
};
