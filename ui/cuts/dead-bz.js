// dead-bz — the Belousov–Zhabotinsky reaction, laid over the scene.
//
// Three species chase each other round a cycle (a feeds on b, b on c, c on a)
// and diffuse into their neighbours; from noise the dish organises itself into
// spiral waves that never settle. The reaction runs here on a small grid and
// is scaled up smooth. Only the fronts of one species are drawn, bright on
// nothing, so the scene shows through the troughs. The lows speed the
// reaction; a drop throws the dish back to noise.

const W = 160, H = 90, N = W * H;
// The three species share one rate: with unequal rates one of them takes the dish.
const REACT = 1.0, PUSH = 0.4;
const RATE = 22;          // steps a second at rest
const RATE_LOW = 26;      // and what the lows add
const MOST = 4;           // steps in one frame, at most

let a = new Float32Array(N), b = new Float32Array(N), c = new Float32Array(N);
let a2 = new Float32Array(N), b2 = new Float32Array(N), c2 = new Float32Array(N);
let last = -1, owed = 0, seededFor = -1, dish = null, pixels = null;

function seed(n) {
  let s = (0x9e3779b9 ^ (n * 2654435761)) >>> 0;
  const next = () => { s ^= s << 13; s >>>= 0; s ^= s >>> 17; s ^= s << 5; s >>>= 0; return s / 4294967296; };
  for (let i = 0; i < N; i++) { a[i] = next(); b[i] = next(); c[i] = next(); }
}

function step(k) {
  for (let y = 0; y < H; y++) {
    const up = ((y + H - 1) % H) * W, at = y * W, down = ((y + 1) % H) * W;
    for (let x = 0; x < W; x++) {
      const l = (x + W - 1) % W, r = (x + 1) % W;
      const sa = (a[up + l] + a[up + x] + a[up + r] + a[at + l] + a[at + x] + a[at + r] + a[down + l] + a[down + x] + a[down + r]) / 9;
      const sb = (b[up + l] + b[up + x] + b[up + r] + b[at + l] + b[at + x] + b[at + r] + b[down + l] + b[down + x] + b[down + r]) / 9;
      const sc = (c[up + l] + c[up + x] + c[up + r] + c[at + l] + c[at + x] + c[at + r] + c[down + l] + c[down + x] + c[down + r]) / 9;
      const na = sa + sa * k * (sb - sc);
      const nb = sb + sb * k * (sc - sa);
      const nc = sc + sc * k * (sa - sb);
      const i = at + x;
      a2[i] = na < 0 ? 0 : na > 1 ? 1 : na;
      b2[i] = nb < 0 ? 0 : nb > 1 ? 1 : nb;
      c2[i] = nc < 0 ? 0 : nc > 1 ? 1 : nc;
    }
  }
  [a, a2] = [a2, a]; [b, b2] = [b2, b]; [c, c2] = [c2, c];
}

function lowAt(r, t) {
  const e = r && r.energy;
  if (!e || !e.low || !e.low.length) return 0.4;
  const u = Math.max(0, Math.min(e.low.length - 1, t * e.hz));
  const i = Math.floor(u), j = Math.min(e.low.length - 1, i + 1);
  return e.low[i] + (e.low[j] - e.low[i]) * (u - i);
}

// The index of the last drop at or before t, or -1.
function dropAt(r, t) {
  let n = -1;
  const ms = (r && r.moments) || [];
  for (let i = 0; i < ms.length; i++) { if (ms[i].t > t) break; if (ms[i].kind === "drop") n = i; }
  return n;
}

export default {
  name: "dead-bz",
  about: "the Belousov-Zhabotinsky reaction: spiral waves that never settle, their fronts bright over the scene; the lows speed it, a drop throws it back to noise",
  inputs: ["reading", "moments"],

  draw(ctx, t, shape, input) {
    const r = input.reading;
    const { w, h } = shape;
    const drop = dropAt(r, t);
    if (last < 0 || t < last || t - last > 2 || drop !== seededFor) {
      // the first frame, a rewind, a long gap, or a new drop: fresh noise
      seed(drop + 1);
      seededFor = drop;
      owed = last < 0 || t < last || t - last > 2 ? 60 : 0;   // a fresh dish is run in, a drop is shown as noise
    } else {
      owed += (t - last) * (RATE + RATE_LOW * lowAt(r, t));
    }
    last = t;
    const low = lowAt(r, t);
    let n = Math.min(owed | 0, owed > 30 ? 60 : MOST);
    owed = Math.min(owed - n, 1);
    while (n-- > 0) step(REACT + PUSH * low);

    if (!dish) {
      dish = typeof OffscreenCanvas === "function" ? new OffscreenCanvas(W, H) : Object.assign(document.createElement("canvas"), { width: W, height: H });
      pixels = dish.getContext("2d").createImageData(W, H);
    }
    const px = pixels.data;
    for (let i = 0, o = 0; i < N; i++, o += 4) {
      // the front of a, where c has not yet caught it; b's front, fainter
      const fa = a[i] * (1 - c[i]), fb = b[i] * (1 - a[i]);
      const v = fa * fa, v2 = fb * fb * 0.45;
      px[o] = 255;
      px[o + 1] = 246 - 40 * v2;
      px[o + 2] = 232 - 90 * v2;
      px[o + 3] = 255 * Math.min(1, v * 1.15 + v2);
    }
    dish.getContext("2d").putImageData(pixels, 0, 0);

    ctx.clearRect(0, 0, w, h);
    ctx.imageSmoothingEnabled = true;
    ctx.imageSmoothingQuality = "high";
    ctx.drawImage(dish, 0, 0, w, h);
  },
};
