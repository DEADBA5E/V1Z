export const SCREEN = `#version 300 es
void main() {
  vec2 p = vec2((gl_VertexID << 1) & 2, gl_VertexID & 2);
  gl_Position = vec4(p * 2. - 1., 0., 1.);
}`;

export function programOf(gl: WebGL2RenderingContext, vertex: string, fragment: string) {
  const program = gl.createProgram();
  for (const [kind, source] of [[gl.VERTEX_SHADER, vertex], [gl.FRAGMENT_SHADER, fragment]] as const) {
    const shader = gl.createShader(kind)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader) || "a shader didn't compile");
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program) || "a shader didn't link");
  const places = new Map<string, WebGLUniformLocation | null>();
  const set = (name: string, ...values: number[]) => {
    if (!places.has(name)) places.set(name, gl.getUniformLocation(program, name));
    const at = places.get(name)!;
    gl[`uniform${values.length as 1 | 2 | 3 | 4}fv`](at, values);
  };
  return { program, set };
}

export function contextOf(canvas: HTMLCanvasElement, alpha: boolean) {
  const gl = canvas.getContext("webgl2", { alpha, antialias: false });
  if (!gl) throw new Error("no WebGL");
  return gl;
}
