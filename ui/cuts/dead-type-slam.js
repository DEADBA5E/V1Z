// dead-type-slam — the word slammed on the kick: it is winched up, then falls
// and hits a floor exactly on the beat.
//
// The word is a heavy title above a floor line a third of the way up. After
// each kick it is winched back up — a slow wind-up — hangs at the top of the
// frame, then drops under gravity and slams the floor square on the next
// kick: it squashes flat on impact and a shock ring runs out along the floor,
// the damped elastic impact of a dropped mass, which is a spring and a
// dashpot in one. The rise and the drop are one continuous cycle, so the word
// is always in sight. A drop throws it from higher and lands it harder; the
// lows set how heavy it lands, the highs how sharp the impact. Light on
// nothing: only the type, its floor-line and its shock are drawn, the scene
// shows everywhere else.

const TAU = Math.PI * 2;
const FACE = '"Stencil Gothic", Impact, "Arial Narrow", sans-serif';
const word = () => String(globalThis.CUT_TEXT || "SAYLESS").toUpperCase();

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
  name: "dead-type-slam",
  about: "the word slammed on the kick: winched up, dropped under gravity, squashed on the floor with a shock ring; a drop throws it from higher",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const text = word();
    ctx.clearRect(0, 0, w, h);
    const beat = 60 / r.bpm;
    const d = lastDrop(r, t);

    // one heavy line of type, sized to the frame
    const wide = w * 0.82, high = h * 0.26;
    ctx.font = `100px ${FACE}`;
    const natural = ctx.measureText(text).width;
    const px = Math.min((wide / natural) * 100, high);
    const floorY = h * 0.74;                      // the floor the word lands on
    const cx = w / 2;

    // a drop throws the word from higher; the lows make it land heavier
    const drop = d && d.age < 1.2 * beat ? Math.exp(-d.age / (0.5 * beat)) : 0;
    const heavy = 0.75 + 0.25 * c.low;
    const dropDist = (floorY - px * 0.5) * (1 + 0.55 * drop) * heavy;

    // one slam per beat: winched up after the kick, hung at the top, then
    // dropped to slam the floor exactly on the next kick — a continuous cycle
    const ph = c.phase;
    const RISE = 0.80;
    const centerY = (p) => {
      if (p < RISE) {
        const u = p / RISE;
        return floorY - dropDist * Math.pow(u, 1.4);   // the wind-up
      }
      const u = (p - RISE) / (1 - RISE);
      return floorY - dropDist * (1 - u * u);          // the slam, accelerating
    };

    // the impact: a narrow bump at the kick, where the word meets the floor
    const nearKick = Math.min(ph, 1 - ph);
    const impact = Math.exp(-Math.pow(nearKick / 0.06, 2));
    const squashY = 1 - 0.30 * impact;
    const squashX = 1 + 0.20 * impact;

    const drawWord = (p, alpha) => {
      ctx.save();
      ctx.translate(cx, centerY(p));
      ctx.scale(squashX, squashY);
      ctx.font = `${px}px ${FACE}`;
      ctx.textAlign = "center";
      ctx.textBaseline = "middle";
      ctx.fillStyle = `rgba(255,252,246,${alpha.toFixed(3)})`;
      ctx.fillText(text, 0, 0);
      ctx.restore();
    };

    // motion ghosts trailing the word, showing the direction it is moving
    for (let k = 2; k >= 1; k--) {
      const gp = ph - 0.06 * k;
      if (gp >= 0) drawWord(gp, 0.18 / k);
    }
    drawWord(ph, Math.min(1, 0.70 + 0.30 * impact));

    // a soft pool of light on the floor under the word, hot at the impact
    const floorLine = floorY + px * 0.55;
    const pool = ctx.createRadialGradient(cx, floorLine, 0, cx, floorLine, px * 1.5);
    pool.addColorStop(0, `rgba(255,251,244,${(0.20 + 0.5 * impact).toFixed(3)})`);
    pool.addColorStop(1, "rgba(255,251,244,0)");
    ctx.fillStyle = pool;
    ctx.save();
    ctx.translate(cx, floorLine);
    ctx.scale(1, 0.28);
    ctx.beginPath();
    ctx.arc(0, 0, px * 1.5, 0, TAU);
    ctx.fill();
    ctx.restore();

    // the floor: a hairline the word rests on
    ctx.strokeStyle = `rgba(255,250,242,${(0.16 + 0.5 * impact).toFixed(3)})`;
    ctx.lineWidth = Math.max(1, h * 0.0016);
    ctx.beginPath();
    ctx.moveTo(w * 0.07, floorLine);
    ctx.lineTo(w * 0.93, floorLine);
    ctx.stroke();

    // the shock ring running out along the floor after the impact
    const age = nearKick;
    if (age < 0.7) {
      const rw = age / 0.7;
      const ring = 1 - rw;
      ctx.strokeStyle = `rgba(255,251,244,${(0.55 * ring * (0.4 + 0.6 * c.high)).toFixed(3)})`;
      ctx.lineWidth = Math.max(1, h * 0.0022 * ring + 0.5);
      ctx.beginPath();
      ctx.ellipse(cx, floorLine, w * 0.30 * rw, h * 0.020 * (1 + rw), 0, 0, TAU);
      ctx.stroke();
    }
  },
};
