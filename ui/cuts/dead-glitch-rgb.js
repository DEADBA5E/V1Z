// dead-glitch-rgb — chromatic mis-registration: the three channels come apart.
//
// The broadcast "no signal" mark — a bold frame and a bold X — drawn three
// times, once per channel: the green ghost bright and centred, the red ghost
// dimmer and thrown left, the blue ghost dimmest and thrown right. At rest the
// three nearly coincide and only a faint double edge of mis-registration shows;
// every beat the channels snap apart into a triple ghost, and a drop throws
// them far and skews them apart like a lens. Light on nothing, so the scene
// shows through the middle.

function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, phase, bar, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

export default {
  name: "dead-glitch-rgb",
  about: "chromatic mis-registration: a bold no-signal frame and X drawn as three channels — green bright and centred, red and blue dim and thrown each way — coinciding at rest, snapping apart on the beat, a drop throwing them far and skewing the lens",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const beat = 60 / r.bpm;
    const strike = Math.pow(1 - c.phase, 3);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const inset = Math.min(w, h) * 0.07;
    // the channel split: a hair at rest (a faint double edge), wide on the beat,
    // thrown far on a drop. The highs also part the channels a little.
    let dpx = (2 + 3 * c.high) * (1 + 5 * strike);
    if (d && d.age < beat * 1.2) dpx += 90 * (1 - d.age / (beat * 1.2));
    // a drop also skews the outer channels vertically, like a lens
    const dpy = (d && d.age < beat * 1.2) ? 16 * (1 - d.age / (beat * 1.2)) : 0;

    // the mark: a frame and an X, drawn as three channels. The ghosts keep the
    // channel order (green brightest, then red, then blue) so, even tinted,
    // the three channels read apart.
    const channel = (dx, dy, alpha) => {
      ctx.strokeStyle = `rgba(255,252,246,${alpha.toFixed(3)})`;
      ctx.lineWidth = 3;
      ctx.beginPath();
      ctx.rect(inset + dx, inset + dy, w - 2 * inset, h - 2 * inset);
      ctx.moveTo(inset + dx, inset + dy);
      ctx.lineTo(w - inset + dx, h - inset + dy);
      ctx.moveTo(w - inset + dx, inset + dy);
      ctx.lineTo(inset + dx, h - inset + dy);
      ctx.stroke();
    };

    // red left, blue right, green between and brightest
    channel(-dpx, -dpy, 0.30);
    channel(0, 0, 0.52);
    channel(dpx, dpy, 0.20);

    ctx.globalCompositeOperation = "source-over";
  },
};
