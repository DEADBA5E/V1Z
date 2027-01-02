// A PNG to the code that draws it: its flat colors, each traced to one outline.

const COLORS = 8;
/** How far apart two colors are to be two, squared. */
const APART = 42 ** 2;
const WORK = 1024;
const EPSILON = 0.45;

const far = (a, b) => (a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2;

/** The picture's main colors, the most used first. */
export function colorsOf({ data }) {
  const bins = new Map();
  let solid = 0;
  for (let i = 0; i < data.length; i += 4) {
    if (data[i + 3] < 200) continue;
    solid++;
    const key = ((data[i] >> 3) << 10) | ((data[i + 1] >> 3) << 5) | (data[i + 2] >> 3);
    const bin = bins.get(key) ?? [0, 0, 0, 0];
    for (let c = 0; c < 3; c++) bin[c] += data[i + c];
    bin[3]++;
    bins.set(key, bin);
  }
  const all = [...bins.values()].map(([r, g, b, n]) => ({ n, rgb: [r / n, g / n, b / n] })).sort((a, b) => b.n - a.n);
  let picked = [];
  let left = all.slice(0, 2000);
  while (picked.length < COLORS) {
    let [best, most] = [null, solid * 0.001];
    for (const { rgb } of left.slice(0, 300)) {
      const near = left.reduce((sum, o) => sum + (far(o.rgb, rgb) <= APART ? o.n : 0), 0);
      if (near > most) [best, most] = [rgb, near];
    }
    if (!best) break;
    picked.push(best);
    left = left.filter((o) => far(o.rgb, best) > APART);
  }
  if (!picked.length && all.length) picked = [all[0].rgb];
  for (let round = 0; round < 4; round++) {
    const sums = picked.map(() => [0, 0, 0, 0]);
    for (const { n, rgb } of all) {
      const near = nearest(picked, rgb);
      if (far(picked[near], rgb) > APART) continue;
      for (let c = 0; c < 3; c++) sums[near][c] += rgb[c] * n;
      sums[near][3] += n;
    }
    picked = picked.map((p, i) => (sums[i][3] ? sums[i].slice(0, 3).map((v) => v / sums[i][3]) : p));
  }
  return picked.map((p) => p.map(Math.round));
}

function nearest(colors, rgb) {
  let best = 0;
  for (let i = 1; i < colors.length; i++) if (far(colors[i], rgb) < far(colors[best], rgb)) best = i;
  return best;
}

/** Each pixel's color, a stray one (a soft edge between two others) given to its neighbours. */
function labelsOf({ data, height, width }, colors) {
  let labels = new Int8Array(width * height).fill(-1);
  for (let i = 0; i < labels.length; i++) if (data[i * 4 + 3] >= 128) labels[i] = nearest(colors, [data[i * 4], data[i * 4 + 1], data[i * 4 + 2]]);
  for (let round = 0; round < 3; round++) {
    const next = labels.slice();
    for (let y = 1; y < height - 1; y++) {
      for (let x = 1; x < width - 1; x++) {
        const at = y * width + x;
        const votes = new Int8Array(COLORS + 1);
        for (let dy = -1; dy <= 1; dy++) for (let dx = -1; dx <= 1; dx++) if (dx || dy) votes[labels[at + dy * width + dx] + 1]++;
        if (votes[labels[at] + 1] >= 3) continue;
        let most = 0;
        for (let k = 1; k <= COLORS; k++) if (votes[k] > votes[most]) most = k;
        next[at] = most - 1;
      }
    }
    labels = next;
  }
  return settle(settle(labels, height, width, colors), height, width, colors);
}

/** Where close shades meet, a ragged edge (a gradient's grain) takes the shade most around it. */
function settle(labels, height, width, colors) {
  const R = 4;
  const close = colors.map((a) => colors.map((b) => far(a, b) < 110 ** 2));
  const next = labels.slice();
  const votes = new Int16Array(COLORS + 1);
  for (let y = R; y < height - R; y++) {
    for (let x = R; x < width - R; x++) {
      const at = y * width + x, own = labels[at];
      if (own < 0 || (labels[at - R] === own && labels[at + R] === own && labels[at - R * width] === own && labels[at + R * width] === own)) continue;
      votes.fill(0);
      for (let dy = -R; dy <= R; dy++) for (let dx = -R; dx <= R; dx++) votes[labels[at + dy * width + dx] + 1]++;
      let most = own;
      for (let k = 0; k < colors.length; k++) if (close[own][k] && votes[k + 1] > votes[most + 1]) most = k;
      next[at] = most;
    }
  }
  return next;
}

/** How much of each point is this color, softened so a staircase reads as a line. */
function fieldOf(labels, width, height, color) {
  const w = width + 4, h = height + 4;
  const a = new Float32Array(w * h), b = new Float32Array(w * h);
  for (let y = 0; y < height; y++) for (let x = 0; x < width; x++) if (labels[y * width + x] === color) a[(y + 2) * w + x + 2] = 1;
  for (let i = 1; i < a.length - 1; i++) b[i] = (a[i - 1] + 2 * a[i] + a[i + 1]) / 4;
  for (let i = w; i < a.length - w; i++) a[i] = (b[i - w] + 2 * b[i] + b[i + w]) / 4;
  return { f: a, h, w };
}

/** The closed lines where the field crosses a half. */
function outlines({ f, h, w }) {
  const next = new Map();
  const cross = (i, j) => (0.5 - f[i]) / (f[j] - f[i]);
  const edge = (i, j) => (i < j ? i * 2 + (j === i + 1 ? 0 : 1) : j * 2 + (i === j + 1 ? 0 : 1));
  const spot = new Map();
  for (let y = 0; y < h - 1; y++) {
    for (let x = 0; x < w - 1; x++) {
      const c = [y * w + x, y * w + x + 1, (y + 1) * w + x + 1, (y + 1) * w + x];
      const on = c.map((i) => f[i] >= 0.5);
      const ins = [], outs = [];
      for (let k = 0; k < 4; k++) {
        const [i, j] = [c[k], c[(k + 1) % 4]];
        if (on[k] === on[(k + 1) % 4]) continue;
        const key = edge(i, j), t = cross(i, j);
        spot.set(key, [(i % w) + t * ((j % w) - (i % w)) - 1.5, Math.floor(i / w) + t * (Math.floor(j / w) - Math.floor(i / w)) - 1.5]);
        (on[k] ? outs : ins).push(key);
      }
      if (ins.length === 1) next.set(outs[0], ins[0]);
      else if (ins.length === 2) {
        const joined = f[c[0]] + f[c[1]] + f[c[2]] + f[c[3]] >= 2;
        const [o, n] = on[0] ? [outs, ins] : [outs, [ins[1], ins[0]]];
        next.set(o[0], joined ? n[0] : n[1]);
        next.set(o[1], joined ? n[1] : n[0]);
      }
    }
  }
  const lines = [];
  while (next.size) {
    const line = [];
    let [at] = next.keys();
    while (next.has(at)) {
      line.push(spot.get(at));
      const to = next.get(at);
      next.delete(at);
      at = to;
    }
    if (line.length > 2 && Math.abs(areaOf(line)) >= 6) lines.push(line);
  }
  return lines;
}

const areaOf = (line) => line.reduce((sum, [x, y], i) => { const [u, v] = line[(i + 1) % line.length]; return sum + (x * v - u * y) / 2; }, 0);

/** The fewest of a line's points that stay within `epsilon` of all of them. */
function simplify(line, epsilon) {
  let split = 0;
  for (let i = 1; i < line.length; i++) if (far([...line[i], 0], [...line[0], 0]) > far([...line[split], 0], [...line[0], 0])) split = i;
  const keep = new Set([0, split]);
  const stack = [[0, split], [split, line.length]];
  while (stack.length) {
    const [a, b] = stack.pop();
    const [[x, y], [u, v]] = [line[a], line[b % line.length]];
    const long = Math.hypot(u - x, v - y) || 1;
    let [worst, off] = [-1, epsilon];
    for (let i = a + 1; i < b; i++) {
      const d = Math.abs((u - x) * (line[i][1] - y) - (v - y) * (line[i][0] - x)) / long;
      if (d > off) [worst, off] = [i, d];
    }
    if (worst > 0) keep.add(worst), stack.push([a, worst], [worst, b]);
  }
  return [...keep].sort((a, b) => a - b).map((i) => line[i]);
}

/** A line as an SVG path in quarter pixels: curves, and corners where it turns hard. */
function pathOf(line) {
  const q = ([x, y]) => [Math.round(x * 4), Math.round(y * 4)];
  const n = line.length;
  const mid = (i) => { const [a, b] = [line[i % n], line[(i + 1) % n]]; return [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2]; };
  let at = q(mid(n - 1));
  let d = `M${at}`;
  const step = (letter, ...points) => {
    d += letter + points.flatMap((p) => [p[0] - at[0], p[1] - at[1]]).join(" ").replaceAll(" -", "-");
    at = points.at(-1);
  };
  for (let i = 0; i < n; i++) {
    const [p, here, to] = [line[(i + n - 1) % n], line[i], line[(i + 1) % n]];
    const [a, b] = [[here[0] - p[0], here[1] - p[1]], [to[0] - here[0], to[1] - here[1]]];
    const turn = Math.abs(Math.atan2(a[0] * b[1] - a[1] * b[0], a[0] * b[0] + a[1] * b[1]));
    const long = Math.min(Math.hypot(...a), Math.hypot(...b));
    if (turn > 0.9 || (turn > 0.35 && long > 24)) step("l", q(here)), step("l", q(mid(i)));
    else step("q", q(here), q(mid(i)));
  }
  return d + "z";
}

/** The picture's colors and the outline of each, in quarter pixels. */
export function trace(image) {
  const colors = colorsOf(image);
  const labels = labelsOf(image, colors);
  const layers = colors.map((rgb, i) => ({ path: outlines(fieldOf(labels, image.width, image.height, i)).map((l) => pathOf(simplify(l, EPSILON))).join(""), rgb }));
  return { height: image.height, layers: layers.filter((l) => l.path), width: image.width };
}

/** The size to trace at: small pictures are drawn up first, for smoother lines. */
export const workSize = (w, h) => {
  const by = WORK / Math.max(w, h);
  return [Math.max(1, Math.round(w * by)), Math.max(1, Math.round(h * by))];
};

// The cut both kinds share: centered, seen through, and a small jump on the beat.
const around = (setup, width, height, draw) => `${setup}
export default {
  open(canvas) {
    const c = canvas.getContext("2d");
    return ({ beat, colors, grade }) => {
      const { width: w, height: h } = canvas;
      const s = Math.min(w / ${width}, h / ${height}) * 0.8 * (1 + 0.05 * Math.exp(-5 * (((beat % 1) + 1) % 1)));
      c.setTransform(1, 0, 0, 1, 0, 0);
      c.clearRect(0, 0, w, h);
      c.setTransform(s, 0, 0, s, (w - ${width} * s) / 2, (h - ${height} * s) / 2);
      ${draw}
    };
  },
};
`;

// The show's colors for a picture: black, then its three accents from dark to
// light, as far along as the picture's own color is light.
const INK = `const light = ([r, g, b]) => 0.3 * r + 0.59 * g + 0.11 * b;
const ramp = (colors) => [[0, 0, 0], ...colors.map((c) => c.map((v) => v * 255)).sort((a, b) => light(a) - light(b))];
const ink = (stops, grade, rgb) => {
  const at = Math.min(2.999, (light(rgb) / 255) * 3), k = Math.floor(at);
  return rgb.map((v, i) => v + (stops[k][i] + (stops[k + 1][i] - stops[k][i]) * (at - k) - v) * grade);
};
`;

/** `follow`: the picture takes the show's colors, as strongly as the color fader says. */
export function pictureCut(dataUrl, width, height, follow) {
  const load = `const picture = new Image();\npicture.src = ${JSON.stringify(dataUrl)};\nawait picture.decode();`;
  if (!follow) return around(load, width, height, `c.drawImage(picture, 0, 0, ${width}, ${height});`);
  const by = Math.min(1, 960 / width, 540 / height);
  const [w, h] = [Math.max(1, Math.round(width * by)), Math.max(1, Math.round(height * by))];
  return around(`${INK}${load}
const inked = Object.assign(document.createElement("canvas"), { width: ${w}, height: ${h} });
const ic = inked.getContext("2d", { willReadFrequently: true });
ic.imageSmoothingQuality = "high";
ic.drawImage(picture, 0, 0, ${w}, ${h});
const own = ic.getImageData(0, 0, ${w}, ${h});
const now = ic.createImageData(${w}, ${h});
let last = "";
function dye(colors, grade) {
  const key = [...colors.flat(), grade].map((v) => v.toFixed(2)).join();
  if (key === last) return;
  last = key;
  const stops = ramp(colors);
  const shades = Array.from({ length: 256 }, (_, v) => ink(stops, 1, [v, v, v]));
  for (let i = 0; i < own.data.length; i += 4) {
    const shade = shades[Math.round(light([own.data[i], own.data[i + 1], own.data[i + 2]]))];
    for (let k = 0; k < 3; k++) now.data[i + k] = own.data[i + k] + (shade[k] - own.data[i + k]) * grade;
    now.data[i + 3] = own.data[i + 3];
  }
  ic.putImageData(now, 0, 0);
}`, width, height, `dye(colors, grade);
      c.drawImage(inked, 0, 0, ${width}, ${height});`);
}

export const tracedCut = ({ height, layers, width }, follow) => around(
  `${follow ? INK : ""}const shapes = ${JSON.stringify(layers.map((l) => [l.rgb, l.path]))}.map(([rgb, d]) => [rgb, new Path2D(d)]);`,
  width * 4, height * 4,
  `c.lineJoin = "round";
      c.lineWidth = 2;${follow ? "\n      const stops = ramp(colors);" : ""}
      for (const [rgb, path] of shapes) {
        c.fillStyle = c.strokeStyle = \`rgb(\${${follow ? "ink(stops, grade, rgb)" : "rgb"}.join(" ")})\`;
        c.fill(path, "evenodd");
        c.stroke(path);
      }`);

/** Four colors for a palette, darkest first: the picture's own, filled in where it has fewer. */
export function paletteOf(colors) {
  const light = ([r, g, b]) => 0.3 * r + 0.59 * g + 0.11 * b;
  const vivid = (c) => Math.max(...c) - Math.min(...c);
  const some = colors.slice().sort((a, b) => vivid(b) - vivid(a)).slice(0, 4);
  while (some.length < 4) some.push((some[0] ?? [128, 128, 128]).map((v) => v * [0, 0.2, 0.5, 0.75][some.length]));
  return some.sort((a, b) => light(a) - light(b)).map((c) => "#" + c.map((v) => Math.round(v).toString(16).padStart(2, "0")).join(""));
}
