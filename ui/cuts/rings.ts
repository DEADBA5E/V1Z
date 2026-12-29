import { bright, type Color, mix } from "../../web/ui/src/cuts/colors";
import type { Cut } from "../../web/ui/src/cuts/cut";
import { contextOf, programOf, SCREEN } from "../../web/ui/src/cuts/gl";

const OWN: Color[] = [[0.2, 0.7, 1], [0.7, 0.3, 1], [1, 0.4, 0.5]];

const SHADER = `#version 300 es
precision highp float;
uniform vec2 size;
uniform vec4 sound;
uniform vec3 ink0;
uniform vec3 ink1;
uniform vec3 ink2;
out vec4 light;
void main() {
  vec2 p = (gl_FragCoord.xy - .5 * size) / min(size.x, size.y);
  float r = length(p), a = atan(p.y, p.x);
  float wave = r * 8. - sound.x + .15 * sin(a * 6. + sound.x) * sound.w;
  float ring = pow(.5 + .5 * cos(6.28318 * wave), 12.);
  float glow = clamp(ring * (.45 + .75 * sound.y) * smoothstep(1., .05, r), 0., 1.);
  float at = fract(floor(wave + .5) / 3.) * 3.;
  vec3 ink = at < .5 ? ink0 : at < 1.5 ? ink1 : ink2;
  light = vec4(ink * glow, glow);
}`;

const rings: Cut = {
  detail: 0.5,
  open(canvas) {
    const gl = contextOf(canvas, true);
    const { program, set } = programOf(gl, SCREEN, SHADER);
    gl.useProgram(program);
    return ({ bass, beat, colors, grade, mid, treble }) => {
      gl.viewport(0, 0, canvas.width, canvas.height);
      set("size", canvas.width, canvas.height);
      set("sound", beat / 2, bass, mid, treble);
      OWN.forEach((own, i) => set(`ink${i}`, ...mix(own, bright(colors[i]), grade)));
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    };
  },
};

export default rings;
