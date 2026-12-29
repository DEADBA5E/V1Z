// dead-frame-billiard — a laser in the frame's rim: billiards in a
// rectangular annulus.
//
// A point of light in the band between the outer frame and the inner frame,
// reflecting specularly off all eight walls: a billiard on a rectangle with
// a rectangular hole, a pseudo-integrable system whose path never repeats
// and never leaves the rim. It reads as a laser running round the inside of
// a picture frame in fog, its path glowing a moment and fading.
//
// On the music: the beat is pumped into the head of the ray (the brighter
// the strike, the hotter the head), each wall strike catches the light, and
// a drop scatters the ray into a fan of seven that thin out over two bars
// before the next drop reloads the frame.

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

const hash = (n) => { const x = Math.sin(n * 127.1 + 311.7) * 43758.5453; return x - Math.floor(x); };

// one billiard ray in the annulus between [0,0,w,h] and the inner rect,
// simulated from its birth to tEnd, keeping only the path after tKeep.
// Returns { pts: [x,y,...] (the kept path, ending at the head), hits: [x,y,age...] }.
function trace(x0, y0, ang, birth, tEnd, tKeep, w, h, iw, ih, speed) {
  let x = x0, y = y0;
  let dx = Math.cos(ang), dy = Math.sin(ang);
  const ox = (w - iw) / 2, oy = (h - ih) / 2;   // inner rect origin
  let tNow = birth;
  const pts = [], hits = [];
  const put = (t0, a, b) => { if (t0 >= tKeep) { pts.push(a, b); return true; } return false; };
  put(tNow, x, y);
  let guard = 0;
  while (tNow < tEnd && guard++ < 600) {
    // distance to each wall along the ray; the annulus walls: the outer rect
    // from inside, the inner rect from outside
    let best = Infinity, nx = 0, ny = 0;
    // outer walls
    if (dx > 1e-12) { const s = (w - x) / dx; if (s > 1e-9 && s < best) { best = s; nx = -1; ny = 0; } }
    if (dx < -1e-12) { const s = (0 - x) / dx; if (s > 1e-9 && s < best) { best = s; nx = 1; ny = 0; } }
    if (dy > 1e-12) { const s = (h - y) / dy; if (s > 1e-9 && s < best) { best = s; nx = 0; ny = -1; } }
    if (dy < -1e-12) { const s = (0 - y) / dy; if (s > 1e-9 && s < best) { best = s; nx = 0; ny = 1; } }
    // inner walls (only if the hit is on the inner rect's span)
    if (dx > 1e-12) { const s = (ox - x) / dx; if (s > 1e-9) { const yy = y + dy * s; if (yy > oy && yy < oy + ih && s < best) { best = s; nx = 1; ny = 0; } } }
    if (dx < -1e-12) { const s = (ox + iw - x) / dx; if (s > 1e-9) { const yy = y + dy * s; if (yy > oy && yy < oy + ih && s < best) { best = s; nx = -1; ny = 0; } } }
    if (dy > 1e-12) { const s = (oy - y) / dy; if (s > 1e-9) { const xx = x + dx * s; if (xx > ox && xx < ox + iw && s < best) { best = s; nx = 0; ny = 1; } } }
    if (dy < -1e-12) { const s = (oy + ih - y) / dy; if (s > 1e-9) { const xx = x + dx * s; if (xx > ox && xx < ox + iw && s < best) { best = s; nx = 0; ny = -1; } } }
    if (!isFinite(best)) break;
    // clamp the segment at tEnd
    const remain = (tEnd - tNow) * speed;
    const step = Math.min(best, remain);
    x += dx * step; y += dy * step; tNow += step / speed;
    put(tNow, x, y);
    if (step < best) break;   // ran out of time mid-flight
    // a wall strike
    hits.push(x, y, tNow);
    const dot = dx * nx + dy * ny;
    dx -= 2 * dot * nx; dy -= 2 * dot * ny;
    // nudge off the wall
    x += nx * 1e-6; y += ny * 1e-6;
  }
  return { pts, hits };
}

export default {
  name: "dead-frame-billiard",
  about: "a laser billiard in the frame's rim: specular reflection in a rectangular annulus, the head pumped by the beat, a drop scattering the ray to a fan",
  inputs: ["reading", "moments", "lanes"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const { w, h } = shape;
    const d = lastDrop(r, t);
    const mn = Math.min(w, h);
    const beatLen = 60 / r.bpm;

    ctx.clearRect(0, 0, w, h);

    // the two frames of the annulus
    const mo = mn * 0.028, band = mn * 0.075;
    const iw = w - 2 * (mo + band), ih = h - 2 * (mo + band);
    ctx.strokeStyle = `rgba(255,250,242,0.18)`;
    ctx.lineWidth = 1;
    ctx.strokeRect(mo, mo, w - 2 * mo, h - 2 * mo);
    ctx.strokeRect(mo + band, mo + band, iw, ih);

    // the ray is reloaded at each drop (or at 0), fanning into seven
    const birth = d ? d.t : 0;
    const seedBase = d ? d.n + 1 : 0;
    const nRays = 7;
    const speed = mn * 0.62;
    const trail = 6;                     // seconds of path kept lit
    const life = 2 * 4 * beatLen;        // the fan thins over two bars
    const strikeGlow = Math.pow(1 - c.phase, 2);

    // work in the annulus frame's own box
    const bx = mo, by = mo, bw = w - 2 * mo, bh = h - 2 * mo;

    ctx.lineCap = "round";
    for (let k = 0; k < nRays; k++) {
      // the fan: seven rays at generic angles (the shallow ones skim the
      // walls like a whispering gallery, the steeper ones circle the whole
      // rim), each re-picked at a drop so the weave never repeats
      const ang = 0.28 + 0.45 * hash(seedBase * 7 + k * 3);
      // launch from mid-band of the left side
      const sx = bx + band * 0.5, sy = by + bh * (0.25 + 0.5 * hash(seedBase + k * 11));
      const age = t - birth;
      const fade = Math.max(0, 1 - age / life);
      const alpha = (k === 3 ? 0.95 : 0.68) * (0.55 + 0.45 * fade);
      if (alpha <= 0.02) continue;
      const { pts, hits } = trace(sx - bx, sy - by, ang, birth, t, t - trail, bw, bh, bw - 2 * band, bh - 2 * band, speed);
      if (pts.length < 4) continue;
      // the trail, in two buckets of age
      const npt = pts.length / 2;
      const mid = Math.max(1, Math.floor(npt * 0.45));
      ctx.strokeStyle = `rgba(255,248,240,${alpha * 0.5})`;
      ctx.lineWidth = 1.2;
      ctx.beginPath();
      ctx.moveTo(bx + pts[0], by + pts[1]);
      for (let i = 1; i < mid; i++) ctx.lineTo(bx + pts[2 * i], by + pts[2 * i + 1]);
      ctx.stroke();
      ctx.strokeStyle = `rgba(255,252,246,${alpha * (0.65 + 0.35 * strikeGlow)})`;
      ctx.lineWidth = 1.8;
      ctx.beginPath();
      ctx.moveTo(bx + pts[2 * (mid - 1)], by + pts[2 * (mid - 1) + 1]);
      for (let i = mid; i < npt; i++) ctx.lineTo(bx + pts[2 * i], by + pts[2 * i + 1]);
      ctx.stroke();
      // the head: a hot point
      const hx = bx + pts[pts.length - 2], hy = by + pts[pts.length - 1];
      ctx.fillStyle = `rgba(255,255,252,${alpha * (0.7 + 0.3 * strikeGlow)})`;
      ctx.beginPath(); ctx.arc(hx, hy, 2.0 + 1.2 * strikeGlow, 0, TAU); ctx.fill();
      // the wall strikes, catching the light briefly
      for (let i = 0; i < hits.length; i += 3) {
        const hage = t - hits[i + 2];
        if (hage > 0.6) continue;
        const a2 = (1 - hage / 0.6) * 0.5 * alpha;
        ctx.fillStyle = `rgba(255,255,250,${a2})`;
        ctx.beginPath(); ctx.arc(bx + hits[i], by + hits[i + 1], 2.2, 0, TAU); ctx.fill();
      }
    }
  },
};
