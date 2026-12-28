import { GpuLayer, type Surface } from "./gpu";
import type { Audio, Params } from "./layers";

const SHADER = `
struct U {
  res: vec2f,
  time: f32,
  bass: f32,
  mid: f32,
  treb: f32,
  gain: f32,
  rings: f32,
}

@group(0) @binding(0) var<uniform> u: U;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4f(p * 2.0 - 1.0, 0.0, 1.0);
}

fn hue(h: f32) -> vec3f {
  return 0.5 + 0.5 * cos(6.28318 * (h + vec3f(0.0, 0.33, 0.67)));
}

@fragment
fn fs(@builtin(position) frag: vec4f) -> @location(0) vec4f {
  let p = (frag.xy - 0.5 * u.res) / min(u.res.x, u.res.y);
  let r = length(p);
  let a = atan2(p.y, p.x);
  let kick = max(u.bass - 1.0, 0.0);
  let wave = r * u.rings - u.time * (0.6 + 0.8 * u.mid) + 0.15 * sin(a * 6.0 + u.time) * u.treb;
  let ring = pow(0.5 + 0.5 * cos(6.28318 * wave), 12.0);
  let glow = ring * (0.5 + kick) * u.gain * smoothstep(0.9, 0.05, r);
  let alpha = clamp(glow, 0.0, 1.0);
  return vec4f(hue(r * 0.6 + u.time * 0.05 + 0.2 * u.treb) * alpha, alpha);
}
`;

export class Rings extends GpuLayer {
  readonly id = "rings";
  readonly name = "Rings";
  readonly params = [
    { id: "gain", label: "Gain", max: 2, min: 0, step: 0.05, value: 1 },
    { id: "rings", label: "Rings", max: 24, min: 2, step: 1, value: 8 },
  ];

  private bind?: GPUBindGroup;
  private pipeline?: GPURenderPipeline;
  private uniforms?: GPUBuffer;
  private values = new Float32Array(8);

  protected build({ device, format }: Surface) {
    const module = device.createShaderModule({ code: SHADER });
    this.pipeline = device.createRenderPipeline({
      fragment: { entryPoint: "fs", module, targets: [{ format }] },
      layout: "auto",
      vertex: { entryPoint: "vs", module },
    });
    this.uniforms = device.createBuffer({ size: this.values.byteLength, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
    this.bind = device.createBindGroup({ entries: [{ binding: 0, resource: { buffer: this.uniforms } }], layout: this.pipeline.getBindGroupLayout(0) });
  }

  protected update(device: GPUDevice, _: GPUCommandEncoder, audio: Audio, params: Params) {
    this.values.set([...this.size, audio.time, audio.bass, audio.mid, audio.treb, params.gain, params.rings]);
    device.queue.writeBuffer(this.uniforms!, 0, this.values);
  }

  protected draw(pass: GPURenderPassEncoder) {
    pass.setPipeline(this.pipeline!);
    pass.setBindGroup(0, this.bind!);
    pass.draw(3);
  }
}
