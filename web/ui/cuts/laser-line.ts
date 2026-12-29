import { bright, pure } from "../src/cuts/colors";
import type { Cut } from "../src/cuts/cut";
import { contextOf, programOf } from "../src/cuts/gl";
import type { Reading } from "../src/cuts/reading";
import { sweepOf } from "../src/cuts/sweep";

const REACH = 0.94;
const THICKNESS = 0.01;
const GLOW = 6;
const HALO = 0.3;
const FLOOR = 0.16;
const OUTSIDE = 2;
const TRAIL_SECONDS = 0.06;
const TRAIL_STEPS = 24;
const TRAIL_LEVEL = 0.35;

const VERTEX = `#version 300 es
layout(location=0) in vec3 edge;
out vec2 at;
void main() {
  at = edge.yz;
  gl_Position = vec4(gl_VertexID % 2 == 0 ? -1. : 1., edge.x, 0., 1.);
}`;

const FRAGMENT = `#version 300 es
precision highp float;
in vec2 at;
uniform vec3 color;
out vec4 light;
void main() {
  float d = abs(at.x), halo = max(0., 1. - d);
  float beam = max(1. - smoothstep(.8 / ${GLOW}., 1.2 / ${GLOW}., d), halo * halo * ${HALO});
  light = vec4(color * max(beam, at.y), 1.);
}`;

const row = (y: number, across: number, level: number) => [y, across, level, y, across, level];

export default {
  detail: 2,
  fps: 60,
  strength: 1.25,
  open(canvas) {
    const gl = contextOf(canvas, false);
    const { program, set } = programOf(gl, VERTEX, FRAGMENT);
    gl.useProgram(program);
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.enableVertexAttribArray(0);
    gl.vertexAttribPointer(0, 3, gl.FLOAT, false, 0, 0);
    gl.enable(gl.BLEND);
    gl.blendEquation(gl.MAX);
    gl.clearColor(0, 0, 0, 1);
    let heard: Reading | undefined;
    let sweep = (_: number) => 0;

    return ({ beat, colors, reading, time }) => {
      if (reading !== heard) [heard, sweep] = [reading, sweepOf(reading)];
      const kick = (1 - (beat - Math.floor(beat))) ** 2;
      const half = THICKNESS * GLOW * (1 + 0.5 * kick);
      const y = REACH * sweep(time);
      const rows = [row(y - half, -1, 0), row(y + half, 1, 0)];
      for (let i = 0; i <= TRAIL_STEPS; i++) {
        const age = i / TRAIL_STEPS;
        rows.push(row(REACH * sweep(time - age * TRAIL_SECONDS), OUTSIDE, TRAIL_LEVEL * (1 - age) ** 2));
      }
      gl.viewport(0, 0, canvas.width, canvas.height);
      gl.clear(gl.COLOR_BUFFER_BIT);
      set("color", ...bright(pure(colors[0]), FLOOR));
      gl.bufferData(gl.ARRAY_BUFFER, new Float32Array(rows.flat()), gl.STREAM_DRAW);
      gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4);
      gl.drawArrays(gl.TRIANGLE_STRIP, 4, (rows.length - 2) * 2);
    };
  },
} satisfies Cut;
