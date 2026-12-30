import type { Playable } from "../playable";
import { bytes, createViz, loadRenderer, type Module, type Rules, seed, shaderOf, type Viz } from "../viz";
import type { Audio, Layer, LayerContext, LayerFrame } from "./layers";
import { effectIndex, type HudState, isNative, parsePalettes, presetUrl, type Telemetry, textureUrl } from "@v1z/ui";

const BLEND_SECONDS = 2.7;
const FATAL_WINDOW_MS = 3000;
const PERIOD_SAMPLES = 120;
const POINTS = 128;
const BANNED_KEY = "v1z-too-slow";
const LEARNED_KEY = "v1z-resolution";

function pick(src: Uint8Array, points: number, max: boolean) {
  if (src.length <= points) return src;
  const out = new Uint8Array(points);
  for (let i = 0; i < points; i++) {
    const a = Math.floor((i * src.length) / points);
    const b = Math.max(Math.floor(((i + 1) * src.length) / points), a + 1);
    let v = src[a];
    if (max) for (let j = a + 1; j < b; j++) v = Math.max(v, src[j]);
    out[i] = v;
  }
  return out;
}

export function supported(): string {
  if (!window.isSecureContext) return "The visuals need HTTPS.";
  if (!navigator.gpu) return "This browser doesn't support WebGPU. Try a recent Chrome, Edge or Safari.";
  return "";
}

const kept = (key: string) => {
  try {
    return localStorage.getItem(key) ?? "";
  } catch {
    return "";
  }
};

const keep = (key: string, value: string) => {
  try {
    localStorage.setItem(key, value);
  } catch {}
};

export class Renderer implements Layer {
  readonly id = "milkdrop";
  readonly name = "MilkDrop";
  readonly params = [];
  readonly source = true;

  onError?: (preset: string, message: string, compile: boolean) => void;
  onFrame?: (t: Telemetry) => void;
  onOver?: () => void;
  onSize?: (output: string) => void;
  changing: () => boolean = () => false;
  audio?: (samples: number) => [Uint8Array, Uint8Array] | undefined;

  private intervals: number[] = [];
  private frames = 0;
  private artwork = new Map<string, Promise<void>>();
  private shown = "";
  private presented = "";
  private cover?: () => Promise<Uint8Array>;
  private fps = 0;
  private learned = "";
  private size = "";
  private started = performance.now();
  private loaded = "";
  private loadedAt = 0;
  private palette = "";
  private pending = "";
  private viz?: Viz;
  private wasm?: Module;

  constructor(
    private playable: Promise<Playable>,
    private status: (s: string) => void,
  ) {}

  async init({ canvas }: LayerContext) {
    this.status("Loading the renderer…");
    const wasm = await loadRenderer();
    this.status("Loading textures…");
    const { lib, every, skipped } = await this.playable;
    await Promise.all(
      lib.textures.map(async (t) => {
        try {
          wasm.add_file(`/milkdrop/textures/${t}`, await bytes(textureUrl(t)));
        } catch (e) {
          console.warn(`texture ${t}: ${e}`);
        }
      }),
    );
    this.status("Starting WebGPU…");
    const viz = await createViz(wasm, canvas);
    viz.set_scenes(every, [...skipped, ...kept(BANNED_KEY).split("\n").filter(Boolean)]);
    this.learned = kept(LEARNED_KEY);
    viz.recall(this.learned);
    document.addEventListener("visibilitychange", this.unseen);
    this.viz = viz;
    viz.set_look(1, 0, 0, 0, 0);
    this.wasm = wasm;
  }

  get preset() {
    return this.loaded;
  }

  get output() {
    return this.size;
  }

  deal() {
    return this.viz?.deal();
  }

  rules(cuts: readonly string[], switchSeconds: number): Rules {
    if (!this.wasm) throw new Error("the renderer isn't loaded");
    return new this.wasm.Rules([...cuts], switchSeconds, seed());
  }

  palettes() {
    return this.wasm ? parsePalettes(this.wasm.Viz.palettes()) : [];
  }

  accents() {
    return this.viz?.accents() ?? [];
  }

  look(s: Pick<HudState, "art" | "art_effect" | "art_grade" | "art_opacity" | "art_palette" | "art_warp" | "viz_opacity">) {
    if (!this.viz) return;
    this.viz.set_look(s.viz_opacity, s.art ? s.art_opacity : 0, s.art_warp, s.art_grade, effectIndex(s.art_effect));
    if (s.art_palette !== this.palette) {
      this.palette = s.art_palette;
      this.viz.set_palette(s.art_palette);
    }
  }

  async show(name: string, bytes: () => Promise<Uint8Array>): Promise<boolean> {
    const viz = this.viz;
    if (!viz) return false;
    this.shown = name;
    this.presented = "";
    let added = this.artwork.get(name);
    if (!added) {
      added = bytes().then((b) => {
        viz.add_artwork(name, b);
        this.restore();
      });
      this.artwork.set(name, added);
      added.catch(() => this.artwork.delete(name));
    }
    await added;
    return this.shown === name && viz.show_artwork(name);
  }

  async present(name: string, bytes: () => Promise<Uint8Array>): Promise<boolean> {
    const viz = this.viz;
    if (!viz) return false;
    this.shown = name;
    if (this.presented === name) return true;
    const b = await bytes();
    if (this.shown !== name) return false;
    viz.present_artwork(name, b);
    this.presented = name;
    this.cover = bytes;
    return true;
  }

  private restore() {
    const { presented, cover } = this;
    if (!presented || presented !== this.shown || !cover) return;
    this.presented = "";
    this.present(presented, cover).catch(() => {});
  }

  async load(preset: string): Promise<boolean> {
    const { viz, wasm } = this;
    if (!viz || !wasm) return false;
    if (preset === this.loaded && !this.pending) return true;
    this.pending = preset;
    const path = `/presets/${preset}.milk`;
    try {
      const source = isNative(preset) ? await shaderOf(preset) : undefined;
      if (!isNative(preset) && !wasm.has_file(path)) wasm.add_file(path, await bytes(presetUrl(preset)));
      if (this.pending !== preset) return false;
      viz.load(preset, this.loaded ? BLEND_SECONDS : 0, source);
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
    const a = this.wasm && this.audio?.(this.wasm.window_size());
    viz.set_audio(a?.[0], a?.[1]);
    const f = viz.frame();
    const out = { bands: { bass: f.bass, mid: f.mid, treb: f.treb }, cpu_ms: f.cpu_ms, gpu_ms: f.gpu_ms };
    const interval = f.interval_ms;
    if (interval > 0) this.fps = this.fps ? this.fps * 0.95 + (1000 / interval) * 0.05 : 1000 / interval;
    this.frames++;
    this.onFrame?.({
      seq: this.frames,
      time: (performance.now() - this.started) / 1000,
      frame: this.frames,
      fps: this.fps,
      cpu_ms: f.cpu_ms,
      gpu_ms: f.gpu_ms,
      missed: f.missed,
      bass: f.bass,
      mid: f.mid,
      treb: f.treb,
      waveform: pick(f.waveform, POINTS, false),
      spectrum: pick(f.spectrum, POINTS, true),
    });
    f.free();
    this.tend(viz);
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

  private tend(viz: Viz) {
    const over = viz.tend(this.changing());
    const banned = viz.banned();
    if (banned.length) keep(BANNED_KEY, [...new Set([...kept(BANNED_KEY).split("\n").filter(Boolean), ...banned])].join("\n"));
    const learned = viz.learned();
    if (learned !== this.learned) keep(LEARNED_KEY, (this.learned = learned));
    const [w, h, sw, sh] = viz.sizes();
    const size = `${w}x${h} · scene ${sw}x${sh}`;
    if (size !== this.size) this.onSize?.((this.size = size));
    if (over) this.onOver?.();
  }

  private unseen = () => this.viz?.unseen();

  dispose() {
    document.removeEventListener("visibilitychange", this.unseen);
    this.viz?.free();
    this.viz = undefined;
  }
}
