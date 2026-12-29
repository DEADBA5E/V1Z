// dead-mandelbrot — an endless deep zoom into the Mandelbrot set (webgl2).
//
// One fragment shader iterates z ↦ z² + c for every pixel and colours the escape
// time with a palette that turns once a bar. The camera zooms forever toward an
// anchor on the set's boundary, chosen from a list of rich deep-zoom sites, and
// sweeps a small orbit around it as it zooms so the boundary — and therefore
// detail, never flat black or flat colour — always crosses the frame. Between
// moments the zoom rate follows the energy; a drop jumps to the next anchor and a
// fresh depth. The low band lifts the brightness, the highs thin the filaments.
//
// Transparent where it draws nothing: the set's body and the far exterior fade to
// alpha 0, so only the bright boundary filaments sit over MilkDrop. The droid
// recolours by brightness, so the filaments' own luma is the picture.

const VERT = `#version 300 es
void main() {
  vec2 p = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0);
  gl_Position = vec4(p, 0.0, 1.0);
}`;

const FRAG = `#version 300 es
precision highp float;
uniform vec2 uRes;      // canvas size in pixels
uniform vec2 uCenter;   // centre of the view, in complex plane
uniform float uScale;   // height of the view, in complex-plane units
uniform float uPalette; // palette phase, 0..1 (turns once a bar)
uniform float uEnergy;  // 0..1 (the full band)
uniform float uTime;    // seconds, for the slow sweep
out vec4 o;

vec3 ramp(float x) {
  // a bright palette that stays saturated across its whole cycle
  return 0.5 + 0.5 * cos(6.28318 * (x + vec3(0.0, 0.33, 0.67)));
}

void main() {
  vec2 p = (gl_FragCoord.xy / uRes) * 2.0 - 1.0;
  p.x *= uRes.x / uRes.y;
  // a slow twist, faster when the energy is up, so a still is never flat
  float ang = uTime * (0.02 + 0.06 * uEnergy);
  vec2 cs = vec2(cos(ang), sin(ang));
  vec2 c = uCenter + vec2(p.x * cs.x - p.y * cs.y, p.x * cs.y + p.y * cs.x) * uScale;

  vec2 z = vec2(0.0);
  float n = 0.0;
  bool escaped = false;
  for (int i = 0; i < 128; i++) {
    z = vec2(z.x * z.x - z.y * z.y, 2.0 * z.x * z.y) + c;
    if (dot(z, z) > 65536.0) { escaped = true; break; }
    n += 1.0;
  }

  float m = n;
  if (escaped) m = n + 1.0 - log2(log2(length(z)));   // smooth iteration count

  // The set's body and the far exterior are transparent; the boundary filaments
  // (high, finite escape count) are the picture.
  float alpha = escaped ? smoothstep(2.0, 26.0, m) : 0.0;

  float hue = uPalette + m * 0.055;
  vec3 col = ramp(hue);
  col *= 0.55 + 0.75 * uEnergy;

  // premultiplied, for the default premultipliedAlpha canvas the layer opens
  o = vec4(col * alpha, alpha);
}`;

// Rich deep-zoom anchors, all on the set's boundary. The orbit radius (half the
// view height) means the boundary through the anchor is always in frame, so a
// slightly off coordinate still never lands in flat black or flat colour.
const ANCHORS = [
  [0.25, 0.0],                  // the cardioid's cusp
  [-0.75, 0.0],                 // the neck into the period-2 bulb
  [-0.743643887, 0.131825904],  // seahorse valley
  [0.282, 0.01],                // elephant valley
  [-1.768778833, 0.001738996],  // dendritic arm
  [0.360240443, -0.641313061],  // the double spiral
  [-0.101096, 0.956287],        // a tendril off the main cardioid
  [-1.25066, 0.02012],          // a minibrot's antenna
];

const BASE = 3.2;       // the widest view, in complex-plane units (height)
const ZMIN = 3.0;       // log2 zoom at the start of each moment
const ZMAX = 20.0;      // log2 zoom cap (float precision, still full of detail)
const ZPER_BAR = 0.5;   // log2 zoom gained per bar, scaled by energy

const smooth = (k) => (k <= 0 ? 0 : k >= 1 ? 1 : k * k * (3 - 2 * k));

// --- the reading's beat clock, inlined (self-contained module) ---
function clock(r, t) {
  const beats = r.beats, bars = r.bars, len = 60 / r.bpm;
  const find = (a) => {
    let lo = 0, hi = a.length;
    while (lo < hi) { const m = (lo + hi) >> 1; if (a[m] <= t) lo = m + 1; else hi = m; }
    return lo - 1;
  };
  const b = find(beats), bar = find(bars);
  const phase = b < 0 ? 0 : Math.min(1, (t - beats[b]) / ((b + 1 < beats.length ? beats[b + 1] : beats[b] + len) - beats[b]));
  const barPhase = bar < 0 ? 0 : Math.min(1, (t - bars[bar]) / ((bar + 1 < bars.length ? bars[bar + 1] : bars[bar] + len * r.beats_per_bar) - bars[bar]));
  const e = r.energy, hz = e.hz, u = Math.max(0, Math.min(e.full.length - 1, t * hz));
  const i = Math.floor(u), j = Math.min(e.full.length - 1, i + 1), f = u - i;
  const lerp = (a) => a[i] + (a[j] - a[i]) * f;
  return {
    beat: b, phase, bar, barPhase,
    beatInBar: bar < 0 ? 0 : b - (r.bar_beat[bar] ?? 0),
    low: lerp(e.low), mid: lerp(e.mid), high: lerp(e.high), full: lerp(e.full),
    novelty: b < 0 ? 0 : (r.novelty[b] || 0),
  };
}

function lastMoment(r, t) {
  let out = null, n = -1;
  for (const m of r.moments) { if (m.t > t) break; n++; out = m; }
  return out && { ...out, n, age: t - out.t };
}

const barAt = (r, t) => Math.floor(t / (60 / r.bpm * r.beats_per_bar));

let programs = new WeakMap();
function prog(gl) {
  let p = programs.get(gl);
  if (p) return p;
  const mk = (type, src) => {
    const s = gl.createShader(type);
    gl.shaderSource(s, src);
    gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) throw new Error("dead-mandelbrot: " + gl.getShaderInfoLog(s));
    return s;
  };
  const pr = gl.createProgram();
  gl.attachShader(pr, mk(gl.VERTEX_SHADER, VERT));
  gl.attachShader(pr, mk(gl.FRAGMENT_SHADER, FRAG));
  gl.linkProgram(pr);
  if (!gl.getProgramParameter(pr, gl.LINK_STATUS)) throw new Error("dead-mandelbrot: " + gl.getProgramInfoLog(pr));
  p = {
    pr,
    u: {
      res: gl.getUniformLocation(pr, "uRes"),
      center: gl.getUniformLocation(pr, "uCenter"),
      scale: gl.getUniformLocation(pr, "uScale"),
      palette: gl.getUniformLocation(pr, "uPalette"),
      energy: gl.getUniformLocation(pr, "uEnergy"),
      time: gl.getUniformLocation(pr, "uTime"),
    },
  };
  programs.set(gl, p);
  return p;
}

export default {
  name: "dead-mandelbrot",
  about: "an endless deep zoom into the Mandelbrot set: the boundary filaments burn over MilkDrop, the zoom rides the energy, a drop jumps to a new site, the palette turns each bar",
  inputs: ["reading", "moments", "lanes"],
  context: "webgl2",

  draw(gl, t, shape, input) {
    const r = input.reading;
    const c = clock(r, t);
    const lm = lastMoment(r, t);

    // the site we are zooming into, and the one we left (a drop jumps sites)
    const epoch = lm ? (r.moments.filter((m) => m.kind === "drop" && m.t <= t).length) : 0;
    const anchor = ANCHORS[((epoch % ANCHORS.length) + ANCHORS.length) % ANCHORS.length];
    const prev = ANCHORS[(((epoch - 1) % ANCHORS.length) + ANCHORS.length) % ANCHORS.length];

    // depth restarts at each moment (drop or phrase), so the zoom is endless
    const bar0 = lm ? barAt(r, lm.t) : 0;
    const sinceBar = Math.max(0, c.bar - bar0);
    const zlog = Math.min(ZMAX, ZMIN + sinceBar * ZPER_BAR * (0.35 + c.full));
    const scale = BASE * Math.pow(2, -zlog);

    // the orbit: the boundary through the anchor stays in frame at every depth
    const th = t * 0.6;
    let cx = anchor[0] + Math.cos(th) * scale * 0.5;
    let cy = anchor[1] + Math.sin(th) * scale * 0.5;
    // a drop jumps to the new site over a fifth of a beat
    if (lm && lm.kind === "drop" && lm.age < 0.2 * (60 / r.bpm)) {
      const k = smooth(lm.age / (0.2 * (60 / r.bpm)));
      const ox = prev[0] + Math.cos(th) * scale * 0.5;
      const oy = prev[1] + Math.sin(th) * scale * 0.5;
      cx = ox + (cx - ox) * k;
      cy = oy + (cy - oy) * k;
    }

    const glp = prog(gl);
    gl.disable(gl.BLEND);
    gl.useProgram(glp.pr);
    gl.uniform2f(glp.u.res, shape.w, shape.h);
    gl.uniform2f(glp.u.center, cx, cy);
    gl.uniform1f(glp.u.scale, scale);
    gl.uniform1f(glp.u.palette, c.bar + c.barPhase);
    gl.uniform1f(glp.u.energy, c.full);
    gl.uniform1f(glp.u.time, t);
    gl.viewport(0, 0, shape.w, shape.h);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  },
};
