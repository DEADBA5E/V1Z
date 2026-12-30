// dead-tape-dotmatrix — a dot-matrix printer putting the levels on paper.
//
// A dot-matrix head is a column of pins that shuttles across the page and
// strikes an ink ribbon, leaving round dots; the page advances a line at a
// time under it, held by its tractor-feed holes. Here the printer prints the
// track's three levels as it goes: each beat a fresh line of three vertical
// dot-bars — the lows, the mids, the highs — the dots laid down one pin at a
// time as the head shuttles, the page creeping left. A drop is a form feed:
// the page zips and the head lays a solid full-height banner, then settles
// back to the levels. Light on nothing: the dots, the head, the sprocket
// holes; the scene shows through everything else.

const TAU = Math.PI * 2;

// --- the reading's beat clock, inlined ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => { let lo = 0, hi = a.length; while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; } return lo - 1; };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return { beat: b, bar, phase, low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full) };
}

function lastDrop(r, t) {
  let out = null;
  for (const m of r.moments) { if (m.t > t) break; if (m.kind === "drop") out = m; }
  return out && { ...out, age: t - out.t };
}

let last = -1, headPh = 0;

export default {
  name: "dead-tape-dotmatrix",
  about: "a dot-matrix printer putting the levels on paper: each beat a line of three vertical dot-bars (lows, mids, highs) laid down as the head shuttles; a drop is a form feed with a full banner",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);

    ctx.clearRect(0, 0, w, h);
    ctx.globalCompositeOperation = "lighter";

    const beatLen = 60 / r.bpm;
    const x0 = w * 0.07, x1 = w * 0.93, pw = x1 - x0;
    const top = h * 0.18, bot = h * 0.86, ph = bot - top;
    const GW = pw / 18; // one beat's slot
    const dotsH = Math.floor(ph / 6); // max dots in a bar
    const dot = Math.max(2, Math.min(4, GW * 0.2));

    const dt0 = last < 0 || t < last || t - last > 1 ? 0 : t - last;
    last = t;

    // the page advances one slot a beat; a drop zips it
    const v = (d && d.age < 0.7 ? 9 : 1) * GW / beatLen;

    // which beats are on the page: those within the last pageful
    const bNow = c.beat;
    const first = Math.max(0, bNow - 20);

    // batch every dot into one path
    ctx.beginPath();
    for (let b = first; b <= bNow; b++) {
      const bt = r.beats[b];
      if (bt < 0) continue;
      const age = t - bt;
      const x = x1 - age * v;
      if (x < x0 - GW || x > x1 + GW) continue;
      const lv = clock(r, bt);
      const levels = [lv.low, lv.mid, lv.high];
      for (let k = 0; k < 3; k++) {
        const barX = x + k * (GW / 3);
        const n = Math.max(0, Math.round(levels[k] * dotsH));
        for (let p = 0; p < n; p++) {
          const dy = bot - (p + 1) * (dot + 1.5);
          ctx.rect(barX, dy, dot, dot);
        }
      }
    }
    ctx.fillStyle = "rgba(255,252,246,0.85)";
    ctx.fill();

    // the tractor-feed sprocket holes, creeping with the page
    const hole = 3.5;
    ctx.beginPath();
    for (let y = top + ((v * t) % 12); y < bot; y += 12) {
      ctx.moveTo(x0 - 12 + hole, y);
      ctx.arc(x0 - 12, y, hole, 0, TAU);
    }
    ctx.strokeStyle = "rgba(255,252,246,0.4)";
    ctx.lineWidth = 1.2;
    ctx.stroke();

    // the printhead: a small bright shuttle moving with the page's beat
    headPh = (headPh + dt0 * (1.4 + c.full)) % 1;
    const hx = x0 + headPh * pw;
    ctx.fillStyle = "rgba(255,254,250,0.9)";
    ctx.fillRect(hx - GW * 0.4, top - 8, GW * 0.8, 8);

    // a drop's banner: a solid full-height bar where the head just passed
    if (d && d.age < 0.7) {
      const bx = x1 - (d.age / 0.7) * pw;
      ctx.fillStyle = "rgba(255,254,250,0.7)";
      ctx.fillRect(bx - 2, top, 5, ph);
    }

    ctx.globalCompositeOperation = "source-over";
  },
};
