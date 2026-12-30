import type { Audio, Layer, LayerContext, Params } from "./layers";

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

export class Rings implements Layer {
  readonly id = "rings";
  readonly name = "Rings";
  readonly params = [
    { id: "gain", label: "Gain", max: 2, min: 0, step: 0.05, value: 1 },
    { id: "rings", label: "Rings", max: 24, min: 2, step: 1, value: 8 },
  ];

  private bind?: GPUBindGroup;
  private context?: GPUCanvasContext;
  private device?: GPUDevice;
  private pipeline?: GPURenderPipeline;
  private size: [number, number] = [1, 1];
  private uniforms?: GPUBuffer;
  private values = new Float32Array(8);

  async init({ canvas, height, width }: LayerContext) {
    const adapter = await navigator.gpu.requestAdapter();
    if (!adapter) throw new Error("no WebGPU adapter");
    const device = await adapter.requestDevice();
    const context = canvas.getContext("webgpu");
    if (!context) throw new Error("no WebGPU canvas context");
    const format = navigator.gpu.getPreferredCanvasFormat();
    context.configure({ alphaMode: "premultiplied", device, format });
    const module = device.createShaderModule({ code: SHADER });
    const pipeline = device.createRenderPipeline({
      fragment: { entryPoint: "fs", module, targets: [{ format }] },
      layout: "auto",
      vertex: { entryPoint: "vs", module },
    });
    const uniforms = device.createBuffer({ size: this.values.byteLength, usage: GPUBufferUsage.UNIFORM | GPUBufferUsage.COPY_DST });
    this.bind = device.createBindGroup({ entries: [{ binding: 0, resource: { buffer: uniforms } }], layout: pipeline.getBindGroupLayout(0) });
    Object.assign(this, { context, device, pipeline, size: [width, height], uniforms });
  }

  resize(width: number, height: number) {
    this.size = [width, height];
    if (this.context) Object.assign(this.context.canvas, { height, width });
  }

  frame(audio: Audio, params: Params) {
    const { bind, context, device, pipeline, uniforms } = this;
    if (!bind || !context || !device || !pipeline || !uniforms) return;
    this.values.set([this.size[0], this.size[1], audio.time, audio.bass, audio.mid, audio.treb, params.gain, params.rings]);
    device.queue.writeBuffer(uniforms, 0, this.values);
    const encoder = device.createCommandEncoder();
    const pass = encoder.beginRenderPass({
      colorAttachments: [{ clearValue: [0, 0, 0, 0], loadOp: "clear", storeOp: "store", view: context.getCurrentTexture().createView() }],
    });
    pass.setPipeline(pipeline);
    pass.setBindGroup(0, bind);
    pass.draw(3);
    pass.end();
    device.queue.submit([encoder.finish()]);
  }

  dispose() {
    this.uniforms?.destroy();
    this.device?.destroy();
    this.device = undefined;
  }
}
