import { bright, type Color, type Colors, dim, pure } from "./colors";
import type { Cut, Draw, Frame } from "./cut";
import { contextOf, programOf } from "./gl";

export const TAU = Math.PI * 2;

const DETAIL = 2;
const STRENGTH = 1.25;
const LINE = 0.0022;
const DOT = 0.01;
const GLOW = 5;
const HALO = 0.16;
const FLOOR = 0.16;
const RUSH_BEATS = 8;
const FLOATS = 8;

type Point = readonly [x: number, y: number];

export interface Stage extends Frame {
  aspect: number;
  bar: number;
  kick: number;
  rush: number;
  dot(x: number, y: number, color: Color, level?: number): void;
  line(a: Point, b: Point, color: Color, level?: number): void;
  path(count: number, at: (k: number) => Point, color: (k: number) => Color): void;
}

export const chance = (n: number) => {
  const x = Math.sin(n * 127.1 + 311.7) * 43758.5453;
  return x - Math.floor(x);
};

export const ease = (x: number) => {
  const k = Math.min(1, Math.max(0, x));
  return k * k * (3 - 2 * k);
};

export const snap = (beat: number, speed = 3) => Math.floor(beat) + ease((beat - Math.floor(beat)) * speed);

const VERTEX = `#version 300 es
layout(location=0) in vec4 ends;
layout(location=1) in vec4 ink;
uniform vec2 size;
out vec3 color;
out vec2 at;
flat out vec2 span;
flat out float radius;
void main() {
  vec2 a = ends.xy * size.y * .5, b = ends.zw * size.y * .5, d = b - a;
  float len = length(d);
  vec2 x = len > .001 ? d / len : vec2(1., 0.), y = vec2(-x.y, x.x);
  radius = max(ink.w * size.y, .75);
  float reach = radius * ${GLOW}.;
  vec2 corner = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2. - 1.;
  at = vec2(corner.x * (len * .5 + reach), corner.y * reach);
  span = vec2(len * .5, reach);
  color = ink.rgb;
  gl_Position = vec4(((a + b) * .5 + x * at.x + y * at.y) * 2. / size, 0., 1.);
}`;

const FRAGMENT = `#version 300 es
precision mediump float;
in vec3 color;
in highp vec2 at;
flat in highp vec2 span;
flat in highp float radius;
out vec4 light;
void main() {
  highp float d = length(vec2(max(abs(at.x) - span.x, 0.), at.y));
  float halo = max(0., 1. - d / span.y);
  vec3 lit = color * max(1. - smoothstep(radius - .75, radius + .75, d), halo * halo * ${HALO});
  light = vec4(lit, max(lit.r, max(lit.g, lit.b)));
}`;

function open(canvas: HTMLCanvasElement, show: (stage: Stage) => void): Draw {
  const gl = contextOf(canvas, true);
  const { program, set } = programOf(gl, VERTEX, FRAGMENT);
  gl.useProgram(program);
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  for (const i of [0, 1]) {
    gl.enableVertexAttribArray(i);
    gl.vertexAttribPointer(i, 4, gl.FLOAT, false, FLOATS * 4, i * 16);
    gl.vertexAttribDivisor(i, 1);
  }
  gl.enable(gl.BLEND);
  gl.blendEquation(gl.MAX);
  gl.clearColor(0, 0, 0, 0);

  let beams: number[] = [];
  const beam = ([ax, ay]: Point, [bx, by]: Point, c: Color, width: number) => void beams.push(ax, ay, bx, by, c[0], c[1], c[2], width);
  const line: Stage["line"] = (a, b, color, level = 1) => beam(a, b, dim(color, level), LINE);
  const dot: Stage["dot"] = (x, y, color, level = 1) => beam([x, y], [x, y], dim(color, level), DOT);
  const path: Stage["path"] = (count, at, color) => {
    for (let i = 0; i < count; i++) line(at(i / count), at((i + 1) / count), color((i + 0.5) / count));
  };

  return (frame) => {
    const { height, width } = canvas;
    const { beat, colors, drop } = frame;
    beams = [];
    show({
      ...frame,
      aspect: width / height,
      bar: Math.floor(beat / 4),
      colors: colors.map((c) => bright(pure(c), FLOOR)) as unknown as Colors,
      dot,
      kick: (1 - (beat - Math.floor(beat))) ** 2,
      line,
      path,
      rush: Math.max(0, 1 - drop / RUSH_BEATS),
    });
    gl.viewport(0, 0, width, height);
    set("size", width, height);
    gl.clear(gl.COLOR_BUFFER_BIT);
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(beams), gl.STREAM_DRAW);
    gl.drawArraysInstanced(gl.TRIANGLE_STRIP, 0, 4, beams.length / FLOATS);
  };
}

export const laser = (show: (stage: Stage) => void): Cut => ({ detail: DETAIL, open: (canvas) => open(canvas, show), strength: STRENGTH });
