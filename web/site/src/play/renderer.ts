import { bytes, loadRenderer, type Module, seed, type Viz } from "../viz";
import type { Audio, Layer, LayerContext, LayerFrame } from "./layers";
import { type HudState, type Library, parsePalettes, presetUrl, textureUrl } from "@v1z/ui";

const BLEND_SECONDS = 2.7;
const FATAL_WINDOW_MS = 3000;
const PERIOD_SAMPLES = 120;

export function supported(): string {
  if (!window.isSecureContext) return "The visuals need HTTPS.";
  if (!navigator.gpu) return "This browser doesn't support WebGPU. Try a recent Chrome, Edge or Safari.";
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

export class Renderer implements Layer {
  readonly id = "milkdrop";
  readonly name = "MilkDrop";
  readonly params = [];
  readonly source = true;

  onError?: (preset: string, message: string, compile: boolean) => void;
  scene: [number, number] = [0, 0];

  private intervals: number[] = [];
  private loaded = "";
  private loadedAt = 0;
  private palette = "";
  private pending = "";
  private viz?: Viz;
  private wasm?: Module;

  constructor(
    private lib: Promise<Library>,
    private status: (s: string) => void,
  ) {}

  async init({ canvas }: LayerContext) {
    this.status("Loading the renderer…");
    const wasm = await loadRenderer();
    this.status("Loading textures…");
    const { textures } = await this.lib;
    await Promise.all(
      textures.map(async (t) => {
        try {
          wasm.add_file(`/milkdrop/textures/${t}`, await bytes(textureUrl(t)));
        } catch (e) {
          console.warn(`texture ${t}: ${e}`);
        }
      }),
    );
    this.status("Starting WebGPU…");
    this.scene = sceneSize(canvas);
    this.viz = await wasm.Viz.create(canvas, this.scene[0], this.scene[1], seed());
    this.viz.set_look(1, 0, 0, 0, 0);
    this.wasm = wasm;
  }

  get preset() {
    return this.loaded;
  }

  palettes() {
    return this.wasm ? parsePalettes(this.wasm.Viz.palettes()) : [];
  }

  look(s: Pick<HudState, "art_grade" | "art_opacity" | "art_palette" | "art_warp" | "viz_opacity">) {
    if (!this.viz) return;
    this.viz.set_look(s.viz_opacity, s.art_opacity, s.art_warp, s.art_grade, 0);
    if (s.art_palette !== this.palette) {
      this.palette = s.art_palette;
      this.viz.set_palette(s.art_palette);
    }
  }

  async load(preset: string): Promise<boolean> {
    const { viz, wasm } = this;
    if (!viz || !wasm) return false;
    if (preset === this.loaded && !this.pending) return true;
    this.pending = preset;
    const path = `/presets/${preset}.milk`;
    try {
      if (!wasm.has_file(path)) wasm.add_file(path, await bytes(presetUrl(preset)));
      if (this.pending !== preset) return false;
      viz.load(path, this.loaded ? BLEND_SECONDS : 0);
      this.loaded = preset;
      this.loadedAt = performance.now();
      return true;
    } catch (e) {
      if (this.pending === preset) this.onError?.(preset, String(e), false);
      return false;
    } finally {
      if (this.pending === preset) this.pending = "";
    }
  }

  resize(width: number, height: number) {
    this.viz?.resize(width, height);
  }

  frame(_audio: Audio): LayerFrame | void {
    const viz = this.viz;
    if (!viz) return;
    viz.set_audio(undefined, undefined);
    const f = viz.frame();
    const out = { bands: { bass: f.bass, mid: f.mid, treb: f.treb }, cpu_ms: f.cpu_ms, gpu_ms: f.gpu_ms };
    const interval = f.interval_ms;
    f.free();
    for (const m of viz.messages()) {
      console.warn(`milkdrop: ${m}`);
      if (m.startsWith("error:") && this.loaded && performance.now() - this.loadedAt < FATAL_WINDOW_MS) this.onError?.(this.loaded, m.slice(6).trim(), true);
    }
    if (interval > 0 && this.intervals.length < PERIOD_SAMPLES) {
      this.intervals.push(interval);
      if (this.intervals.length === PERIOD_SAMPLES) viz.set_period_ms([...this.intervals].sort((a, b) => a - b)[PERIOD_SAMPLES / 2]);
    }
    return out;
  }

  dispose() {
    this.viz?.free();
    this.viz = undefined;
  }
}
