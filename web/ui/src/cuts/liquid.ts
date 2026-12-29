import { bright, type Color, mix } from "./colors";
import type { Cut, Frame } from "./cut";
import { contextOf, programOf, SCREEN } from "./gl";
import { type Beat, pulse } from "./pulse";

export const GRID = 128;
export const LINK: Color = [10 / 255, 132 / 255, 1];
export const WHITE: Color = [1, 1, 1];

export type Wipe = "all" | "bottom" | "left" | "right" | "top";

const WIPES: Record<Wipe, readonly number[]> = { all: [0, 0, 1, 1], bottom: [0, 0.5, 1, 1], left: [0, 0, 0.5, 1], right: [0.5, 0, 1, 1], top: [0, 0, 1, 0.5] };

export interface Stir {
  cut?: { at: number; vertical: boolean };
  drop?: { amount: number; x: number; y: number };
  rates: [number, number, number];
  wipe?: Wipe;
}

export interface Reaction {
  hz: number;
  inks: readonly [own: Color, own: Color];
  seed(): Float32Array;
  shader: string;
  stir(frame: Frame & Beat): Stir;
}

const COMMON = `#version 300 es
precision highp float;
uniform sampler2D field;
const int N = ${GRID};
vec2 at(ivec2 p) { return texelFetch(field, p & (N - 1), 0).xy; }
vec2 cross4(ivec2 p) { return at(p + ivec2(1, 0)) + at(p - ivec2(1, 0)) + at(p + ivec2(0, 1)) + at(p - ivec2(0, 1)); }
vec2 corners(ivec2 p) { return at(p + ivec2(1, 1)) + at(p - ivec2(1, 1)) + at(p + ivec2(1, -1)) + at(p + ivec2(-1, 1)); }
uniform vec3 rates;
uniform vec3 inkA;
uniform vec3 inkB;
vec3 lit(vec3 c, vec2 g) {
  vec3 n = normalize(vec3(-2.5 * g, 1.));
  float light = max(dot(n, normalize(vec3(.55, -.75, .42))), 0.);
  return c * (.52 + .48 * light) + .35 * pow(light, 24.);
}
`;

const STEP = `
out vec4 next;
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  next = vec4(clamp(react(p, at(p)), vec2(0.), vec2(1.)), 0., 1.);
}`;

const STIR = `
uniform vec4 drop;
uniform vec3 cut;
uniform vec4 wipe;
out vec4 next;
vec2 around(vec2 d) { return d - round(d / float(N)) * float(N); }
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec2 c = at(p), d = around(vec2(p) - drop.xy) / DROP_RADIUS, q = vec2(p) / float(N);
  if (dot(d, d) < 9.) c += DROP_CHANNEL * drop.z * exp(-dot(d, d));
  vec2 off = abs(around(vec2(p) - cut.xx));
  if (cut.z > 0. && (cut.y > 0. ? off.x : off.y) <= 2.) c = vec2(0.);
  if (all(greaterThanEqual(q, wipe.xy)) && all(lessThan(q, wipe.zw))) c *= WIPE_KEEPS;
  next = vec4(c, 0., 1.);
}`;

const LOOK = `
uniform vec2 size;
out vec4 light;
vec4 spline(float t) { float s = 1. - t; return vec4(s * s * s, 3. * t * t * t - 6. * t * t + 4., 3. * s * s * s - 6. * s * s + 4., t * t * t) / 6.; }
vec4 slope(float t) { float s = 1. - t; return vec4(-s * s, 3. * t * t - 4. * t, 4. * s - 3. * s * s, t * t) / 2.; }
void main() {
  vec2 q = (gl_FragCoord.xy - .5 * size) / max(size.x, size.y) * float(N) + .5 * float(N) - .5;
  ivec2 base = ivec2(floor(q));
  vec2 f = fract(q), c = vec2(0.), dx = vec2(0.), dy = vec2(0.);
  vec4 wx = spline(f.x), wy = spline(f.y), sx = slope(f.x), sy = slope(f.y);
  for (int j = 0; j < 4; j++) for (int i = 0; i < 4; i++) {
    vec2 s = at(base + ivec2(i, j) - 1);
    c += s * wx[i] * wy[j];
    dx += s * sx[i] * wy[j];
    dy += s * wx[i] * sy[j];
  }
  vec3 rgb = clamp(tint(c, dx, dy), vec3(0.), vec3(1.));
  light = vec4(rgb, max(rgb.r, max(rgb.g, rgb.b)));
}`;

function fieldOf(gl: WebGL2RenderingContext, cells: Float32Array | null) {
  const texture = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D, texture);
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RG32F, GRID, GRID, 0, gl.RG, gl.FLOAT, cells);
  for (const side of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, side, gl.NEAREST);
  const target = gl.createFramebuffer();
  gl.bindFramebuffer(gl.FRAMEBUFFER, target);
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0);
  return { target, texture };
}

export const liquid = (start: () => Reaction): Cut => ({
  detail: 0.5,
  open(canvas) {
    const gl = contextOf(canvas, true);
    if (!gl.getExtension("EXT_color_buffer_float")) throw new Error("no float textures");
    const [beat, reaction] = [pulse(), start()];
    const [step, stir, look] = [STEP, STIR, LOOK].map((main) => programOf(gl, SCREEN, COMMON + reaction.shader + main));
    let [from, to] = [fieldOf(gl, reaction.seed()), fieldOf(gl, null)];
    let due = 0;
    const run = ({ program }: typeof step) => {
      gl.useProgram(program);
      gl.bindFramebuffer(gl.FRAMEBUFFER, to.target);
      gl.bindTexture(gl.TEXTURE_2D, from.texture);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      [from, to] = [to, from];
    };
    return (frame) => {
      const now = beat(frame);
      const { cut, drop, rates, wipe } = reaction.stir({ ...frame, ...now });
      gl.viewport(0, 0, GRID, GRID);
      if (cut || drop || wipe) {
        gl.useProgram(stir.program);
        stir.set("drop", drop?.x ?? 0, drop?.y ?? 0, drop?.amount ?? 0, 0);
        stir.set("cut", cut?.at ?? 0, cut?.vertical ? 1 : 0, cut ? 1 : 0);
        stir.set("wipe", ...(wipe ? WIPES[wipe] : [0, 0, 0, 0]));
        run(stir);
      }
      gl.useProgram(step.program);
      step.set("rates", ...rates);
      for (due += now.dt * reaction.hz; due >= 1; due--) run(step);
      gl.useProgram(look.program);
      look.set("size", canvas.width, canvas.height);
      look.set("inkA", ...mix(reaction.inks[0], bright(frame.colors[0]), frame.grade));
      look.set("inkB", ...mix(reaction.inks[1], bright(frame.colors[1]), frame.grade));
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
      gl.bindTexture(gl.TEXTURE_2D, from.texture);
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    };
  },
});
