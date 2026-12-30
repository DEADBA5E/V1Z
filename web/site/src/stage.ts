import { type Palette, parsePalettes } from "@v1z/ui";
import { BASE, bytes, createViz, encodePath, type Frame, loadRenderer, type Module, type Viz } from "./viz";

export interface Look {
  viz: number;
  art: number;
  warp: number;
  grade: number;
  effect: number;
}

export interface Scene {
  preset: string;
  look: Partial<Look>;
  cover?: string;
  palette?: string;
}

export interface Levels {
  bass: number;
  mid: number;
  treb: number;
  warp: string;
}

const BLEND_SECONDS = 2.2;
const EASE_SECONDS = 0.45;
const MAX_DPR = 1.5;
const WARM_MS = 600;
const WARM_ART_MS = 1600;
const CALM: Look = { viz: 1, art: 0, warp: 0, grade: 0, effect: 0 };

export function supported(): boolean {
  return window.isSecureContext && !!navigator.gpu && !matchMedia("(prefers-reduced-motion: reduce)").matches;
}

export class Stage {
  readonly canvas = document.createElement("canvas");
  audio?: () => [Uint8Array, Uint8Array] | undefined;
  onFrame?: (levels: Levels) => void;
  onLive?: (slot: HTMLElement) => void;

  private wasm?: Module;
  private viz?: Viz;
  private look: Look = { ...CALM };
  private target: Look = { ...CALM };
  private loaded = "";
  private shade = "";
  private covers = new Map<string, () => Promise<Uint8Array>>();
  private added = new Set<string>();
  private slot?: HTMLElement;
  private size = [0, 0];
  private onScreen = false;
  private fresh = true;
  private warmUntil = 0;
  private frame = 0;
  private last = 0;
  private visibility = new IntersectionObserver((entries) => {
    this.onScreen = entries[entries.length - 1].isIntersecting;
    this.schedule();
  });

  constructor(private scene: [number, number]) {
    this.canvas.className = "stage-canvas";
    new ResizeObserver(() => this.fit()).observe(this.canvas);
    document.addEventListener("visibilitychange", () => this.schedule());
  }

  cover(name: string, png: () => Promise<Uint8Array>) {
    this.covers.set(name, png);
  }

  async start() {
    const wasm = await loadRenderer();
    this.fit();
    this.viz = await createViz(wasm, this.canvas);
    this.viz.pin_scene(...this.scene);
    this.wasm = wasm;
    this.schedule();
  }

  attach(slot: HTMLElement) {
    if (this.slot === slot) return;
    if (this.slot) {
      this.visibility.unobserve(this.slot);
      this.slot.classList.remove("is-live");
    }
    this.slot = slot;
    this.fresh = true;
    this.warmUntil = 0;
    slot.prepend(this.canvas);
    this.visibility.observe(slot);
  }

  async play(scene: Scene) {
    this.target = { ...CALM, ...scene.look };
    this.palette(scene.palette ?? "");
    const fresh = this.fresh && !!this.viz;
    if (fresh) {
      this.fresh = false;
      this.look = { ...this.target };
    }
    if (scene.cover) await this.showCover(scene.cover);
    await this.loadPreset(scene.preset, fresh);
    if (fresh) {
      const warm = this.slot && "fade" in this.slot.dataset ? 0 : scene.cover ? WARM_ART_MS : WARM_MS;
      this.warmUntil = performance.now() + warm;
    }
  }

  set(look: Partial<Look>) {
    Object.assign(this.target, look);
    if (look.effect !== undefined) this.look.effect = look.effect;
  }

  palette(name: string) {
    if (!this.viz || name === this.shade) return;
    this.shade = name;
    this.viz.set_palette(name);
  }

  palettes(): Palette[] {
    return this.wasm ? parsePalettes(this.wasm.Viz.palettes()) : [];
  }

  get current(): Look {
    return { ...this.target };
  }

  get preset(): string {
    return this.loaded;
  }

  private async loadPreset(file: string, cut = false) {
    const name = file.replace(/\.milk$/, "");
    if (!this.viz || !this.wasm || name === this.loaded) return;
    const path = `/presets/${name}.milk`;
    if (!this.wasm.has_file(path)) this.wasm.add_file(path, await bytes(`${BASE}presets/${encodePath(name)}.milk`));
    this.viz.load(name, this.loaded && !cut ? BLEND_SECONDS : 0);
    this.loaded = name;
  }

  private async showCover(name: string) {
    if (!this.viz) return;
    if (!this.added.has(name)) {
      const png = this.covers.get(name);
      if (!png) return;
      this.viz.add_artwork(name, await png());
      this.added.add(name);
    }
    this.viz.show_artwork(name);
  }

  private fit() {
    const dpr = Math.min(window.devicePixelRatio || 1, MAX_DPR);
    const w = Math.max(1, Math.round(this.canvas.clientWidth * dpr));
    const h = Math.max(1, Math.round(this.canvas.clientHeight * dpr));
    if (w === this.size[0] && h === this.size[1]) return;
    this.size = [w, h];
    if (this.viz) this.viz.resize(w, h);
    else [this.canvas.width, this.canvas.height] = [w, h];
  }

  private schedule() {
    if (!this.frame && this.running()) {
      this.last = performance.now();
      this.frame = requestAnimationFrame((t) => this.tick(t));
    }
  }

  private running() {
    return !!this.viz && !!this.slot && this.onScreen && !document.hidden;
  }

  private tick(now: number) {
    this.frame = 0;
    if (!this.running() || !this.viz) return;
    this.frame = requestAnimationFrame((t) => this.tick(t));
    const k = 1 - Math.exp(-Math.min(0.1, (now - this.last) / 1000) / EASE_SECONDS);
    this.last = now;
    for (const key of ["viz", "art", "warp", "grade"] as const) this.look[key] += (this.target[key] - this.look[key]) * k;
    this.look.effect = this.target.effect;
    const l = this.look;
    this.viz.set_look(l.viz, l.art, l.warp, l.grade, l.effect);
    const a = this.audio?.();
    this.viz.set_audio(a?.[0], a?.[1]);
    let f: Frame;
    try {
      f = this.viz.frame();
    } catch (e) {
      console.error(e);
      return;
    }
    for (const m of this.viz.messages()) console.warn(`milkdrop: ${m}`);
    const levels = { bass: f.bass, mid: f.mid, treb: f.treb, warp: this.viz.warp_source() };
    f.free();
    if (this.slot && this.warmUntil && now >= this.warmUntil && !this.slot.classList.contains("is-live")) {
      this.slot.classList.add("is-live");
      this.onLive?.(this.slot);
    }
    this.onFrame?.(levels);
  }

  windowSize(): number {
    return this.wasm?.window_size() ?? 576;
  }
}
