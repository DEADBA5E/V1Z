import { GpuLayer, type Surface } from "../gpu";
import type { Audio, Param, Params } from "../layers";
import { mulberry } from "./random";
import { type Reading, Signal } from "./signal";

export const GRID = 128;
const MAX_CATCH_UP_SECONDS = 0.1;
const WORKGROUP = 8;

export enum Wipe {
  None,
  Left,
  Right,
  Top,
  Bottom,
  All,
}

export interface Stir {
  cut?: { at: number; vertical: boolean };
  drop?: { amount: number; x: number; y: number };
  rates: [number, number, number];
  wipe: Wipe;
}

export interface Reaction {
  readonly hz: number;
  readonly id: string;
  readonly name: string;
  readonly params: readonly Param[];
  readonly shader: string;
  seed(): Float32Array<ArrayBuffer>;
  stir(reading: Reading, params: Params): Stir;
}

const SHADER = `
struct U {
  res: vec2f,
  contrast: f32,
  relief: f32,
  rates: vec3f,
  wipe: f32,
  drop: vec4f,
  cut: vec4f,
}

const N = ${GRID};

@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var<storage, read> src: array<vec2f>;
@group(0) @binding(2) var<storage, read_write> dst: array<vec2f>;

fn at(p: vec2i) -> vec2f {
  let q = (p + N) % N;
  return src[q.y * N + q.x];
}

fn cross4(p: vec2i) -> vec2f {
  return at(p + vec2i(1, 0)) + at(p - vec2i(1, 0)) + at(p + vec2i(0, 1)) + at(p - vec2i(0, 1));
}

fn corners(p: vec2i) -> vec2f {
  return at(p + vec2i(1, 1)) + at(p - vec2i(1, 1)) + at(p + vec2i(1, -1)) + at(p + vec2i(-1, 1));
}

fn wiped(p: vec2i) -> bool {
  switch i32(u.wipe) {
    case ${Wipe.Left}: { return p.x < N / 2; }
    case ${Wipe.Right}: { return p.x >= N / 2; }
    case ${Wipe.Top}: { return p.y < N / 2; }
    case ${Wipe.Bottom}: { return p.y >= N / 2; }
    case ${Wipe.All}: { return true; }
    default: { return false; }
  }
}

fn around(d: vec2f) -> vec2f {
  return d - round(d / f32(N)) * f32(N);
}

@compute @workgroup_size(${WORKGROUP}, ${WORKGROUP})
fn stir(@builtin(global_invocation_id) id: vec3u) {
  let p = vec2i(id.xy);
  var c = at(p);
  let d = around(vec2f(p) - u.drop.xy) / DROP_RADIUS;
  if (dot(d, d) < 9.0) {
    c += DROP_CHANNEL * u.drop.z * exp(-dot(d, d));
  }
  if (u.cut.z > 0.0 && abs(around(vec2f(p) - u.cut.xx)[i32(u.cut.y)]) <= 2.0) {
    c = vec2f(0.0);
  }
  if (wiped(p)) {
    c *= WIPE_KEEPS;
  }
  dst[p.y * N + p.x] = c;
}

@compute @workgroup_size(${WORKGROUP}, ${WORKGROUP})
fn step(@builtin(global_invocation_id) id: vec3u) {
  let p = vec2i(id.xy);
  dst[p.y * N + p.x] = clamp(react(p, at(p)), vec2f(0.0), vec2f(1.0));
}

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

fn spline(t: f32) -> vec4f {
  let s = 1.0 - t;
  return vec4f(s * s * s, 3.0 * t * t * t - 6.0 * t * t + 4.0, 3.0 * s * s * s - 6.0 * s * s + 4.0, t * t * t) / 6.0;
}

fn slope(t: f32) -> vec4f {
  let s = 1.0 - t;
  return vec4f(-s * s, 3.0 * t * t - 4.0 * t, 4.0 * s - 3.0 * s * s, t * t) / 2.0;
}

fn lit(c: vec3f, g: vec2f) -> vec3f {
  let n = normalize(vec3f(-u.relief * g, 1.0));
  let light = max(dot(n, normalize(vec3f(0.55, -0.75, 0.42))), 0.0);
  return c * (0.52 + 0.48 * light) + 0.35 * pow(light, 24.0);
}

const LINK = vec3f(10.0, 132.0, 255.0) / 255.0;

@fragment
fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
  let side = max(u.res.x, u.res.y);
  let q = (frag.xy - 0.5 * u.res) / side * f32(N) + 0.5 * f32(N) - 0.5;
  let base = vec2i(floor(q));
  let f = fract(q);
  let wx = spline(f.x);
  let wy = spline(f.y);
  let sx = slope(f.x);
  let sy = slope(f.y);
  var c = vec2f(0.0);
  var dx = vec2f(0.0);
  var dy = vec2f(0.0);
  for (var j = 0; j < 4; j++) {
    for (var i = 0; i < 4; i++) {
      let s = at(base + vec2i(i, j) - 1);
      c += s * wx[i] * wy[j];
      dx += s * sx[i] * wy[j];
      dy += s * wx[i] * sy[j];
    }
  }
  let rgb = clamp(tint(c, dx, dy), vec3f(0.0), vec3f(1.0));
  return vec4f(rgb, max(rgb.r, max(rgb.g, rgb.b)));
}
`;

const LOOK: Param[] = [
  { id: "contrast", label: "Contrast", max: 3, min: 0.5, step: 0.1, value: 1.5 },
  { id: "relief", label: "Relief", max: 6, min: 0.5, step: 0.1, value: 2.5 },
];

export class Turing implements Reaction {
  readonly hz = 60;
  readonly id = "turing";
  readonly name = "Turing";
  readonly params = [
    { id: "feed", label: "Feed", max: 0.07, min: 0.02, step: 0.0001, value: 0.029 },
    { id: "kill", label: "Kill", max: 0.072, min: 0.05, step: 0.0001, value: 0.057 },
    { id: "growth", label: "Growth", max: 0.02, min: 0, step: 0.001, value: 0.006 },
    { id: "jitter", label: "Jitter", max: 0.02, min: 0, step: 0.001, value: 0.004 },
    { id: "speed", label: "Speed", max: 16, min: 1, step: 1, value: 8 },
    ...LOOK,
  ];
  readonly shader = `
const DROP_CHANNEL = vec2f(0.0, 1.0);
const DROP_RADIUS = 3.0;
const WIPE_KEEPS = vec2f(1.0, 0.0);

fn react(p: vec2i, c: vec2f) -> vec2f {
  let lap = 0.2 * cross4(p) + 0.05 * corners(p) - c;
  let uvv = c.x * c.y * c.y;
  return c + vec2f(0.16 * lap.x - uvv + u.rates.x * (1.0 - c.x), 0.08 * lap.y + uvv - (u.rates.x + u.rates.y) * c.y);
}

fn tint(c: vec2f, dx: vec2f, dy: vec2f) -> vec3f {
  let d = 1.0 - exp(-u.contrast * c.y);
  let ramp = select(mix(LINK, vec3f(1.0), d * 2.0 - 1.0), LINK * d * 2.0, d < 0.5);
  return lit(ramp, vec2f(dx.y, dy.y));
}
`;

  private static readonly COLONIES = 4;
  private next: () => number;

  constructor(seed: number) {
    this.next = mulberry(seed);
  }

  seed() {
    const cells = new Float32Array(GRID * GRID * 2);
    const colonies = Array.from({ length: Turing.COLONIES }, () => [this.next() * GRID, this.next() * GRID]);
    const around = (d: number) => d - Math.round(d / GRID) * GRID;
    for (let i = 0; i < GRID * GRID; i++) {
      cells[i * 2] = 1;
      for (const [x, y] of colonies) {
        const d2 = (around((i % GRID) - x) ** 2 + around(Math.floor(i / GRID) - y) ** 2) / 9;
        if (d2 < 9) cells[i * 2 + 1] += 0.5 * Math.exp(-d2);
      }
    }
    return cells;
  }

  stir({ drop, high, kick, low }: Reading, { feed, growth, jitter, kill }: Params): Stir {
    return {
      drop: kick ? { amount: 0.3 + 0.4 * low, x: this.next() * GRID, y: this.next() * GRID } : undefined,
      rates: [clamp(feed + growth * low, 0.02, 0.075), clamp(kill + jitter * high, 0.045, 0.08), 0],
      wipe: drop ? Wipe.Left + Math.floor(this.next() * 4) : Wipe.None,
    };
  }
}

export class Bz implements Reaction {
  readonly hz = 120;
  readonly id = "bz";
  readonly name = "BZ";
  readonly params = [
    { id: "excite", label: "Excite", max: 0.9, min: 0.65, step: 0.01, value: 0.75 },
    { id: "refract", label: "Refract", max: 0.04, min: 0.006, step: 0.001, value: 0.01 },
    { id: "sharp", label: "Sharp", max: 0.06, min: 0.02, step: 0.001, value: 0.02 },
    { id: "speed", label: "Speed", max: 8, min: 1, step: 1, value: 2 },
    ...LOOK,
  ];
  readonly shader = `
const DROP_CHANNEL = vec2f(1.0, 0.0);
const DROP_RADIUS = 4.0;
const WIPE_KEEPS = vec2f(0.0);

fn react(p: vec2i, c: vec2f) -> vec2f {
  let lap = cross4(p) - 4.0 * c;
  let front = c.x * (1.0 - c.x) * (c.x - (c.y + u.rates.y) / u.rates.x) / u.rates.z;
  return c + vec2f(front + lap.x, c.x - c.y) / 120.0;
}

fn tint(c: vec2f, dx: vec2f, dy: vec2f) -> vec3f {
  let front = vec3f(1.0 - exp(-u.contrast * c.x));
  return lit(mix(front, LINK, (1.0 - c.x) * c.y * 0.8), vec2f(dx.x, dy.x));
}
`;

  private next: () => number;
  private pacemaker: { x: number; y: number };

  constructor(seed: number) {
    this.next = mulberry(seed);
    this.pacemaker = this.place();
  }

  seed() {
    const cells = new Float32Array(GRID * GRID * 2);
    const [cx, cy] = [GRID * (0.3 + 0.4 * this.next()), GRID * (0.3 + 0.4 * this.next())];
    const ahead = (d: number) => (d + GRID) % GRID < GRID / 2;
    for (let i = 0; i < GRID * GRID; i++) {
      cells[i * 2] = ahead((i % GRID) - cx) ? 1 : 0;
      cells[i * 2 + 1] = ahead(Math.floor(i / GRID) - cy) ? 0.5 : 0;
    }
    return cells;
  }

  stir({ drop, kick, low, snare }: Reading, { excite, refract, sharp }: Params): Stir {
    if (drop) this.pacemaker = this.place();
    return {
      cut: snare ? { at: this.next() * GRID, vertical: this.next() > 0.5 } : undefined,
      drop: kick && !drop ? { amount: 0.6 + 0.4 * low, ...this.pacemaker } : undefined,
      rates: [excite, refract, sharp],
      wipe: drop ? Wipe.All : Wipe.None,
    };
  }

  private place() {
    return { x: this.next() * GRID, y: this.next() * GRID };
  }
}

export class Liquid extends GpuLayer {
  readonly id;
  readonly name;
  readonly params;

  private binds: GPUBindGroup[] = [];
  private due = 0;
  private now = 0;
  private render?: GPURenderPipeline;
  private signal = new Signal();
  private step?: GPUComputePipeline;
  private stir?: GPUComputePipeline;
  private uniforms?: GPUBuffer;
  private values = new Float32Array(16);

  constructor(private reaction: Reaction) {
    super();
    ({ id: this.id, name: this.name, params: this.params } = reaction);
  }

  protected build({ device, format }: Surface) {
    const module = device.createShaderModule({ code: SHADER + this.reaction.shader });
    const group = device.createBindGroupLayout({
      entries: [
        { binding: 0, buffer: { type: "uniform" }, visibility: GPUShaderStage.COMPUTE | GPUShaderStage.FRAGMENT },
        { binding: 1, buffer: { type: "read-only-storage" }, visibility: GPUShaderStage.COMPUTE | GPUShaderStage.FRAGMENT },
        { binding: 2, buffer: { type: "storage" }, visibility: GPUShaderStage.COMPUTE },
      ],
    });
    const layout = device.createPipelineLayout({ bindGroupLayouts: [group] });
    this.stir = device.createComputePipeline({ compute: { entryPoint: "stir", module }, layout });
    this.step = device.createComputePipeline({ compute: { entryPoint: "step", module }, layout });
    this.render = device.createRenderPipeline({ fragment: { entryPoint: "fs", module, targets: [{ format }] }, layout, vertex: { entryPoint: "vs", module } });
    const cells = this.reaction.seed();
    const uniforms = device.createBuffer({ size: this.values.byteLength, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
    const fields = [0, 1].map(() => device.createBuffer({ size: cells.byteLength, usage: GPUBufferUsage.STORAGE | GPUBufferUsage.COPY_DST }));
    device.queue.writeBuffer(fields[0], 0, cells);
    this.binds = [fields, [...fields].reverse()].map(([from, to]) =>
      device.createBindGroup({
        entries: [uniforms, from, to].map((buffer, binding) => ({ binding, resource: { buffer } })),
        layout: group,
      }),
    );
    this.uniforms = uniforms;
  }

  protected update(device: GPUDevice, encoder: GPUCommandEncoder, audio: Audio, params: Params) {
    const { cut, drop, rates, wipe } = this.reaction.stir(this.signal.read(audio), params);
    this.values.set([...this.size, params.contrast, params.relief, ...rates, wipe, drop?.x ?? 0, drop?.y ?? 0, drop?.amount ?? 0, 0, cut?.at ?? 0, cut?.vertical ? 0 : 1, cut ? 1 : 0, 0]);
    device.queue.writeBuffer(this.uniforms!, 0, this.values);
    const pass = encoder.beginComputePass();
    if (cut || drop || wipe !== Wipe.None) this.run(pass, this.stir!);
    this.due += Math.min(audio.dt, MAX_CATCH_UP_SECONDS) * this.reaction.hz * params.speed;
    for (; this.due >= 1; this.due--) this.run(pass, this.step!);
    pass.end();
  }

  protected draw(pass: GPURenderPassEncoder) {
    pass.setPipeline(this.render!);
    pass.setBindGroup(0, this.binds[this.now]);
    pass.draw(3);
  }

  private run(pass: GPUComputePassEncoder, pipeline: GPUComputePipeline) {
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, this.binds[this.now]);
    pass.dispatchWorkgroups(GRID / WORKGROUP, GRID / WORKGROUP);
    this.now ^= 1;
  }
}

function clamp(v: number, min: number, max: number) {
  return Math.min(max, Math.max(min, v));
}
