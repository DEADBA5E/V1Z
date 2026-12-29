// dead-frame-sprocket — the picture is a frame of 35mm film, and the
// transport is running.
//
// The perforations, the frame lines, the edge code and the registration pins
// of a projector's gate, drawn as the light they catch. The film pulls down
// one perforation every beat the way a Geneva drive pulls it: a fast smooth
// advance (a cycloidal ease, the star wheel's own profile) and then a dwell
// while the frame is shown — advance, dwell, advance. On the beat's dwell
// the registration pins slide in and hold the frame steady.
//
// On the music: the low band widens the gate glow, the highs sharpen the
// perforation edges, and a drop tears the loop: the strip jumps six
// perforations with a damped mechanical jolt and the torn frame line flares.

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
  let n = -1, out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") { n++; out = m; } }
  return out && { ...out, n, age: t - out.t };
}

// the Geneva profile: engage for the first E of the beat with a cycloidal
// rise (zero velocity at both ends, like the star wheel), dwell the rest
const ENGAGE = 0.38;
const pull = (p) => {
  if (p >= ENGAGE) return 1;
  const s = p / ENGAGE;
  return s - Math.sin(TAU * s) / TAU;
};

export default {
  name: "dead-frame-sprocket",
  about: "a 35mm transport over the scene: perforations, frame lines and registration pins pulling down one perf a beat on a Geneva profile; a drop tears the loop",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);

    ctx.clearRect(0, 0, w, h);

    const pitch = h / 11;                    // one perforation pitch
    const perfW = Math.min(w, h) * 0.030;    // hole width (across the film)
    const perfH = pitch * 0.52;
    const railIn = Math.min(w, h) * 0.012;   // film edge
    const gx = Math.min(w, h) * 0.075;       // gate line: how far the pins reach in

    // the pull-down: one pitch per beat on the Geneva profile
    let travel = (c.beat + pull(c.phase)) * pitch;
    // the drop tears the loop: an instant six-perf jump and a mechanical jolt
    let jolt = 0, flare = 0;
    if (d && d.age < 1.2) {
      travel += 6 * pitch;
      jolt = 5 * Math.exp(-7 * d.age) * Math.sin(TAU * 9 * d.age);
      flare = Math.exp(-4 * d.age);
    }
    const y0 = (travel % pitch) - pitch + jolt;

    const engaged = c.phase < ENGAGE ? 0 : 1;  // pins move during dwell
    const pinIn = c.phase < ENGAGE ? 0 : Math.min(1, (c.phase - ENGAGE) / 0.12);
    const strike = Math.pow(1 - c.phase, 2);

    // the film edges (the rails) and the frame lines riding the pull-down
    ctx.strokeStyle = `rgba(255,248,238,${0.14 + 0.10 * c.low})`;
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(railIn, 0); ctx.lineTo(railIn, h);
    ctx.moveTo(w - railIn, 0); ctx.lineTo(w - railIn, h);
    ctx.stroke();

    ctx.strokeStyle = `rgba(255,250,242,${0.16 + 0.22 * strike + 0.5 * flare})`;
    ctx.lineWidth = flare > 0.3 ? 1.8 : 1;
    ctx.beginPath();
    for (let y = y0; y < h + pitch; y += 4 * pitch) {   // a frame line every four perfs
      ctx.moveTo(0, y); ctx.lineTo(w, y);
    }
    ctx.stroke();

    // the perforations, both margins
    ctx.lineWidth = 1 + 0.8 * c.high;
    ctx.strokeStyle = `rgba(255,252,246,${0.55 + 0.35 * strike})`;
    ctx.beginPath();
    const px = [railIn + perfW * 0.9, w - railIn - perfW * 0.9];
    for (let y = y0 + pitch * 0.2; y < h + pitch; y += pitch) {
      for (const x of px) {
        const hw = perfW / 2, hh = perfH / 2, rr = Math.min(hw, hh) * 0.5;
        // a rounded hole, by hand (the projector lamp rims it)
        ctx.moveTo(x - hw + rr, y - hh);
        ctx.arcTo(x + hw, y - hh, x + hw, y + hh, rr);
        ctx.arcTo(x + hw, y + hh, x - hw, y + hh, rr);
        ctx.arcTo(x - hw, y + hh, x - hw, y - hh, rr);
        ctx.arcTo(x - hw, y - hh, x + hw, y - hh, rr);
        ctx.closePath();
      }
    }
    ctx.stroke();

    // the edge code: a faint mark between the perfs, running with the film
    ctx.fillStyle = `rgba(255,246,236,${0.22 + 0.25 * c.mid})`;
    for (let y = y0 + pitch * 0.72; y < h + pitch; y += pitch) {
      ctx.fillRect(railIn + perfW * 2.1, y, 2.2, 2.2);
      ctx.fillRect(w - railIn - perfW * 2.1 - 2.2, y, 2.2, 2.2);
    }

    // the registration pins at the gate: they slide in on the dwell
    const reach = pinIn * gx * 0.35;
    ctx.fillStyle = `rgba(255,255,250,${0.35 + 0.55 * strike * pinIn})`;
    const py = h / 2;
    ctx.fillRect(railIn + perfW * 1.8 + reach, py - perfH * 0.7, gx * 0.28, 3);
    ctx.fillRect(w - railIn - perfW * 1.8 - reach - gx * 0.28, py - perfH * 0.7, gx * 0.28, 3);
    ctx.fillRect(railIn + perfW * 1.8 + reach, py + perfH * 0.7 - 3, gx * 0.28, 3);
    ctx.fillRect(w - railIn - perfW * 1.8 - reach - gx * 0.28, py + perfH * 0.7 - 3, gx * 0.28, 3);

    // the tear at a drop: one frame line flares hot as it passes the gate
    if (flare > 0.02) {
      const ty = ((d.t + 0.0001) % (4 * (60 / r.bpm))) / (4 * (60 / r.bpm));
      ctx.strokeStyle = `rgba(255,255,252,${0.55 * flare})`;
      ctx.lineWidth = 2.2;
      ctx.beginPath();
      ctx.moveTo(0, py + (ty - 0.5) * 40); ctx.lineTo(w, py + (ty - 0.5) * 40);
      ctx.stroke();
    }
  },
};
