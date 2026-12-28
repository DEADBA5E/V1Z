import { GpuLayer, type Surface } from "../gpu";
import type { Audio, Params } from "../layers";
import { Pen, STRIDE } from "./pen";
import { Signal } from "./signal";
import type { Sketch } from "./sketches";

const DESIGN_HEIGHT = 1080;

const SHADER = `
@group(0) @binding(0) var<uniform> res: vec2f;

struct Out {
  @builtin(position) position: vec4f,
  @location(0) across: f32,
  @location(1) @interpolate(flat) half: f32,
  @location(2) @interpolate(flat) color: vec4f,
}

@vertex
fn vs(@builtin(vertex_index) i: u32, @location(0) ends: vec4f, @location(1) width: f32, @location(2) color: vec4f) -> Out {
  let along = ends.zw - ends.xy;
  let dir = along / max(length(along), 1e-6);
  let half = width * 0.5;
  let across = (f32(i & 1u) * 2.0 - 1.0) * (half + 0.5);
  let p = mix(ends.xy, ends.zw, f32(i >> 1u)) + vec2f(-dir.y, dir.x) * across;
  return Out(vec4f(p / res * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0), across, half, color);
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
  let alpha = in.color.a * clamp(in.half + 0.5 - abs(in.across), 0.0, 1.0);
  return vec4f(in.color.rgb * alpha, alpha);
}
`;

export class Strokes extends GpuLayer {
  readonly id;
  readonly name;
  readonly params;

  private bind?: GPUBindGroup;
  private pen = new Pen();
  private pipeline?: GPURenderPipeline;
  private signal = new Signal();
  private strokes?: GPUBuffer;
  private uniforms?: GPUBuffer;

  constructor(private sketch: Sketch) {
    super();
    ({ id: this.id, name: this.name, params: this.params } = sketch);
  }

  protected build({ device, format }: Surface) {
    const module = device.createShaderModule({ code: SHADER });
    const over: GPUBlendComponent = { dstFactor: "one-minus-src-alpha", srcFactor: "one" };
    this.pipeline = device.createRenderPipeline({
      fragment: { entryPoint: "fs", module, targets: [{ blend: { alpha: over, color: over }, format }] },
      layout: "auto",
      primitive: { topology: "triangle-strip" },
      vertex: {
        buffers: [
          {
            arrayStride: STRIDE * 4,
            attributes: [
              { format: "float32x4", offset: 0, shaderLocation: 0 },
              { format: "float32", offset: 16, shaderLocation: 1 },
              { format: "float32x4", offset: 20, shaderLocation: 2 },
            ],
            stepMode: "instance",
          },
        ],
        entryPoint: "vs",
        module,
      },
    });
    this.uniforms = device.createBuffer({ size: 8, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
    this.bind = device.createBindGroup({ entries: [{ binding: 0, resource: { buffer: this.uniforms } }], layout: this.pipeline.getBindGroupLayout(0) });
  }

  protected update(device: GPUDevice, _: GPUCommandEncoder, audio: Audio, params: Params) {
    const [width, height] = this.size;
    this.pen.clear();
    this.sketch.draw(this.pen, { height, scale: Math.max(1, Math.min(width, height) / DESIGN_HEIGHT), width }, this.signal.read(audio), params);
    const { count, data } = this.pen;
    if (!this.strokes || this.strokes.size < data.byteLength) {
      this.strokes?.destroy();
      this.strokes = device.createBuffer({ size: data.byteLength, usage: GPUBufferUsage.VERTEX | GPUBufferUsage.COPY_DST });
    }
    device.queue.writeBuffer(this.uniforms!, 0, new Float32Array(this.size));
    device.queue.writeBuffer(this.strokes, 0, data, 0, count * STRIDE);
  }

  protected draw(pass: GPURenderPassEncoder) {
    pass.setPipeline(this.pipeline!);
    pass.setBindGroup(0, this.bind!);
    pass.setVertexBuffer(0, this.strokes!);
    pass.draw(4, this.pen.count);
  }
}
