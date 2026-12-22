export const Effect = { None: 0, Vinyl: 1, Vhs: 2, Bounce: 3, Pixel: 4, Ascii: 5 } as const;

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
}

export interface Levels {
  bass: number;
  mid: number;
  treb: number;
  warp: string;
}

interface Frame {
  bass: number;
  mid: number;
  treb: number;
  free(): void;
}

interface Viz {
  load(path: string, blendSeconds: number): void;
  resize(width: number, height: number): void;
  set_audio(left?: Uint8Array, right?: Uint8Array): void;
  set_look(viz: number, art: number, warp: number, grade: number, effect: number): void;
  add_artwork(name: string, bytes: Uint8Array): void;
  show_artwork(name: string): boolean;
  warp_source(): string;
  messages(): string[];
  frame(): Frame;
}

interface Module {
  default(): Promise<unknown>;
  add_file(path: string, data: Uint8Array): void;
  has_file(path: string): boolean;
  window_size(): number;
  Viz: { create(canvas: HTMLCanvasElement, width: number, height: number, seed: number): Promise<Viz> };
}

const BASE = import.meta.env.BASE_URL;
const BLEND_SECONDS = 2.2;
const EASE_SECONDS = 0.45;
const MAX_DPR = 1.5;
const WARM_MS = 600;
const WARM_ART_MS = 1600;
const CALM: Look = { viz: 1, art: 0, warp: 0, grade: 0, effect: Effect.None };

async function bytes(url: string): Promise<Uint8Array> {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`${url}: ${r.status}`);
  return new Uint8Array(await r.arrayBuffer());
}

export function supported(): boolean {
  return window.isSecureContext && "gpu" in navigator && !matchMedia("(prefers-reduced-motion: reduce)").matches;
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
  private covers = new Map<string, () => Promise<Uint8Array>>();
  private added = new Set<string>();
  private slot?: HTMLElement;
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
    const wasm: Module = await import(/* @vite-ignore */ new URL(`${BASE}viz/web.js`, location.href).href);
    await wasm.default();
    const manifest: { data: string[]; textures: string[] } = await (await fetch(`${BASE}milkdrop/manifest.json`)).json();
    const files = [...manifest.data.map((n) => `data/${n}`), ...manifest.textures.map((n) => `textures/${n}`)];
    await Promise.all(files.map(async (f) => wasm.add_file(`/milkdrop/${f}`, await bytes(`${BASE}milkdrop/${f}`))));
    this.fit();
    this.viz = await wasm.Viz.create(this.canvas, this.scene[0], this.scene[1], (Math.random() * 2 ** 32) >>> 0);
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

  get current(): Look {
    return { ...this.target };
  }

  get preset(): string {
    return this.loaded;
  }

  private async loadPreset(name: string, cut = false) {
    if (!this.viz || !this.wasm || name === this.loaded) return;
    const path = `/presets/${name}`;
    if (!this.wasm.has_file(path)) this.wasm.add_file(path, await bytes(`${BASE}presets/${name.split("/").map(encodeURIComponent).join("/")}`));
    this.viz.load(path, this.loaded && !cut ? BLEND_SECONDS : 0);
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
    if (w === this.canvas.width && h === this.canvas.height) return;
    this.canvas.width = w;
    this.canvas.height = h;
    this.viz?.resize(w, h);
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
