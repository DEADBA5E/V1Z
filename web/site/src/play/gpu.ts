import type { Audio, Layer, LayerContext, Param, Params } from "./layers";

export interface Surface {
  device: GPUDevice;
  format: GPUTextureFormat;
}

export abstract class GpuLayer implements Layer {
  abstract readonly id: string;
  abstract readonly name: string;
  abstract readonly params: readonly Param[];

  protected size: [number, number] = [1, 1];

  private context?: GPUCanvasContext;
  private device?: GPUDevice;

  async init({ canvas, height, width }: LayerContext) {
    const adapter = await navigator.gpu.requestAdapter();
    if (!adapter) throw new Error("no WebGPU adapter");
    const device = await adapter.requestDevice();
    const context = canvas.getContext("webgpu");
    if (!context) throw new Error("no WebGPU canvas context");
    const format = navigator.gpu.getPreferredCanvasFormat();
    context.configure({ alphaMode: "premultiplied", device, format });
    this.size = [width, height];
    this.build({ device, format });
    this.context = context;
    this.device = device;
  }

  resize(width: number, height: number) {
    this.size = [width, height];
  }

  frame(audio: Audio, params: Params) {
    const { context, device } = this;
    if (!context || !device) return;
    const encoder = device.createCommandEncoder();
    this.update(device, encoder, audio, params);
    const pass = encoder.beginRenderPass({
      colorAttachments: [{ clearValue: [0, 0, 0, 0], loadOp: "clear", storeOp: "store", view: context.getCurrentTexture().createView() }],
    });
    this.draw(pass);
    pass.end();
    device.queue.submit([encoder.finish()]);
  }

  dispose() {
    this.device?.destroy();
    this.device = undefined;
  }

  protected abstract build(surface: Surface): void;
  protected abstract draw(pass: GPURenderPassEncoder): void;
  protected abstract update(device: GPUDevice, encoder: GPUCommandEncoder, audio: Audio, params: Params): void;
}
