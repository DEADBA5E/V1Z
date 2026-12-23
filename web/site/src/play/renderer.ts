import { bytes, loadRenderer, type Module, seed, type Viz } from "../viz";
import { type Library, presetUrl, textureUrl } from "./library";

const BLEND_SECONDS = 2.7;
const MAX_DPR = 2;
const FATAL_WINDOW_MS = 3000;
const PERIOD_SAMPLES = 120;

export function supported(): string {
  if (!window.isSecureContext) return "The visuals need HTTPS.";
  if (!("gpu" in navigator)) return "This browser doesn't support WebGPU. Try a recent Chrome, Edge or Safari.";
  return "";
}

function sceneSize(canvas: HTMLCanvasElement): [number, number] {
  const coarse = matchMedia("(pointer: coarse)").matches;
  const budget = coarse ? 1280 * 720 : 1920 * 1080;
  const w = Math.max(1, canvas.clientWidth);
  const h = Math.max(1, canvas.clientHeight);
  const k = Math.sqrt(budget / (w * h));
  const even = (n: number) => Math.max(16, Math.round(n / 2) * 2);
  return [even(w * k), even(h * k)];
}

export class Renderer {
  onError?: (preset: string, message: string, compile: boolean) => void;
  onFrame?: (fps: number) => void;

  private loaded = "";
  private loadedAt = 0;
  private pending = "";
  private fps = 0;
  private intervals: number[] = [];

  private constructor(
    private canvas: HTMLCanvasElement,
    private wasm: Module,
    private viz: Viz,
    readonly scene: [number, number],
  ) {
    new ResizeObserver(() => this.fit()).observe(canvas);
    viz.set_look(1, 0, 0, 0, 0);
    const tick = () => {
      requestAnimationFrame(tick);
      this.tick();
    };
    requestAnimationFrame(tick);
  }

  static async create(canvas: HTMLCanvasElement, lib: Promise<Library>, status: (s: string) => void): Promise<Renderer> {
    status("Loading the renderer…");
    const wasm = await loadRenderer();
    status("Loading textures…");
    const { textures } = await lib;
    await Promise.all(
      textures.map(async (t) => {
        try {
          wasm.add_file(`/milkdrop/textures/${t}`, await bytes(textureUrl(t)));
        } catch (e) {
          console.warn(`texture ${t}: ${e}`);
        }
      }),
    );
    status("Starting WebGPU…");
    fitCanvas(canvas);
    const scene = sceneSize(canvas);
    return new Renderer(canvas, wasm, await wasm.Viz.create(canvas, scene[0], scene[1], seed()), scene);
  }

  get adapter() {
    return this.viz.adapter();
  }

  get preset() {
    return this.loaded;
  }

  async load(preset: string): Promise<boolean> {
    if (preset === this.loaded && !this.pending) return true;
    this.pending = preset;
    const path = `/presets/${preset}.milk`;
    try {
      if (!this.wasm.has_file(path)) this.wasm.add_file(path, await bytes(presetUrl(preset)));
      if (this.pending !== preset) return false;
      this.viz.load(path, this.loaded ? BLEND_SECONDS : 0);
      this.loaded = preset;
      this.loadedAt = performance.now();
      return true;
    } catch (e) {
      this.onError?.(preset, String(e), false);
      return false;
    } finally {
      if (this.pending === preset) this.pending = "";
    }
  }

  private fit() {
    if (!fitCanvas(this.canvas)) return;
    this.viz.resize(this.canvas.width, this.canvas.height);
  }

  private tick() {
    this.viz.set_audio(undefined, undefined);
    let interval: number;
    try {
      const f = this.viz.frame();
      interval = f.interval_ms;
      f.free();
    } catch (e) {
      console.error(e);
      return;
    }
    for (const m of this.viz.messages()) {
      console.warn(`milkdrop: ${m}`);
      if (m.startsWith("error:") && this.loaded && performance.now() - this.loadedAt < FATAL_WINDOW_MS) this.onError?.(this.loaded, m.slice(6).trim(), true);
    }
    if (interval > 0) {
      this.fps = this.fps ? this.fps * 0.95 + (1000 / interval) * 0.05 : 1000 / interval;
      if (this.intervals.length < PERIOD_SAMPLES) {
        this.intervals.push(interval);
        if (this.intervals.length === PERIOD_SAMPLES) this.viz.set_period_ms([...this.intervals].sort((a, b) => a - b)[PERIOD_SAMPLES / 2]);
      }
      this.onFrame?.(this.fps);
    }
  }
}

function fitCanvas(canvas: HTMLCanvasElement): boolean {
  const dpr = Math.min(window.devicePixelRatio || 1, MAX_DPR);
  const w = Math.max(1, Math.round(canvas.clientWidth * dpr));
  const h = Math.max(1, Math.round(canvas.clientHeight * dpr));
  if (w === canvas.width && h === canvas.height) return false;
  canvas.width = w;
  canvas.height = h;
  return true;
}
