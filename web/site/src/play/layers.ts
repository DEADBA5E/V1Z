export interface Bands {
  bass: number;
  mid: number;
  treb: number;
}

export interface Audio extends Bands {
  dt: number;
  time: number;
}

export interface Param {
  id: string;
  label: string;
  max: number;
  min: number;
  step?: number;
  value: number;
}

export type Params = Record<string, number>;

export type Blend = "normal" | "screen" | "plus-lighter" | "multiply";

export const BLENDS: readonly Blend[] = ["normal", "screen", "plus-lighter", "multiply"];

export interface LayerContext {
  canvas: HTMLCanvasElement;
  height: number;
  width: number;
}

export interface LayerFrame {
  bands?: Bands;
  cpu_ms?: number;
  gpu_ms?: number;
}

export interface Layer {
  readonly id: string;
  readonly name: string;
  readonly params: readonly Param[];
  readonly source?: boolean;
  dispose(): void;
  frame(audio: Audio, params: Params): LayerFrame | void;
  init(ctx: LayerContext): Promise<void>;
  resize(width: number, height: number): void;
}

export interface Placement {
  blend: Blend;
  opacity: number;
  visible: boolean;
}

export interface LayerStats {
  blend: Blend;
  cpu_ms: number;
  error: string;
  gpu_ms: number;
  opacity: number;
  visible: boolean;
}

export interface Stats {
  fps: number;
  frames: number;
  layers: Record<string, LayerStats>;
}

const MAX_DPR = 2;
const FED_MS = 500;
const SMOOTHING = 0.05;

interface Entry {
  canvas: HTMLCanvasElement;
  layer: Layer;
  params: Params;
  placement: Placement;
  stats: LayerStats;
}

export class Stack {
  readonly stats: Stats = { fps: 0, frames: 0, layers: {} };

  private bands: Bands = { bass: 1, mid: 1, treb: 1 };
  private fedAt = -Infinity;
  private entries: Entry[] = [];
  private last = 0;
  private running = false;
  private started = 0;

  constructor(private root: HTMLElement) {
    new ResizeObserver(() => this.fit()).observe(root);
  }

  get layers(): readonly Layer[] {
    return this.entries.map((e) => e.layer);
  }

  async add(layer: Layer, placement: Partial<Placement> = {}): Promise<void> {
    const entry = await this.open(layer, placement, null);
    this.entries.push(entry);
    this.show(entry);
  }

  async replace(id: string, layer: Layer): Promise<void> {
    const old = this.find(id);
    const entry = await this.open(layer, old.placement, old.canvas.nextSibling);
    this.entries.splice(this.entries.indexOf(old), 0, entry);
    this.remove(id);
    this.show(entry);
  }

  exchange(a: string, b: string) {
    const [first, second] = [this.find(a), this.find(b)];
    const [i, j] = [this.entries.indexOf(first), this.entries.indexOf(second)];
    [this.entries[i], this.entries[j]] = [second, first];
    [first.placement, second.placement] = [second.placement, first.placement];
    this.root.append(...this.entries.map((e) => e.canvas));
    this.place(first);
    this.place(second);
  }

  private async open(layer: Layer, placement: Partial<Placement>, before: Node | null): Promise<Entry> {
    const canvas = document.createElement("canvas");
    canvas.dataset.layer = layer.id;
    this.root.insertBefore(canvas, before);
    const [width, height] = size(canvas);
    canvas.width = width;
    canvas.height = height;
    const entry: Entry = {
      canvas,
      layer,
      params: Object.fromEntries(layer.params.map((p) => [p.id, p.value])),
      placement: { blend: "normal", opacity: 1, visible: true, ...placement },
      stats: { blend: "normal", cpu_ms: 0, error: "", gpu_ms: 0, opacity: 1, visible: true },
    };
    try {
      await layer.init({ canvas, height, width });
    } catch (e) {
      canvas.remove();
      throw e;
    }
    return entry;
  }

  private show(entry: Entry) {
    this.stats.layers[entry.layer.id] = entry.stats;
    this.place(entry);
  }

  placement(id: string): Placement {
    return { ...this.find(id).placement };
  }

  set(id: string, placement: Partial<Placement>) {
    const entry = this.find(id);
    entry.placement = { ...entry.placement, ...placement };
    this.place(entry);
  }

  param(id: string, param: string, value: number) {
    const entry = this.find(id);
    const p = entry.layer.params.find((p) => p.id === param);
    if (!p) throw new Error(`${id} has no param ${param}`);
    entry.params[param] = Math.min(p.max, Math.max(p.min, value));
  }

  feed(bands: Partial<Bands>) {
    const pick = (v: unknown, fallback: number) => (Number.isFinite(Number(v)) ? Number(v) : fallback);
    this.bands = { bass: pick(bands.bass, this.bands.bass), mid: pick(bands.mid, this.bands.mid), treb: pick(bands.treb, this.bands.treb) };
    this.fedAt = performance.now();
  }

  remove(id: string) {
    const entry = this.find(id);
    entry.layer.dispose();
    entry.canvas.remove();
    this.entries = this.entries.filter((e) => e !== entry);
    delete this.stats.layers[id];
  }

  start() {
    if (this.running) return;
    this.running = true;
    this.started = this.last = performance.now();
    const tick = (now: number) => {
      if (!this.running) return;
      requestAnimationFrame(tick);
      this.tick(now);
    };
    requestAnimationFrame(tick);
  }

  stop() {
    this.running = false;
  }

  private find(id: string): Entry {
    const entry = this.entries.find((e) => e.layer.id === id);
    if (!entry) throw new Error(`no layer ${id}`);
    return entry;
  }

  private place(entry: Entry) {
    const { blend, opacity, visible } = entry.placement;
    entry.canvas.style.mixBlendMode = blend;
    entry.canvas.style.opacity = String(opacity);
    entry.canvas.style.display = visible ? "" : "none";
    Object.assign(entry.stats, { blend, opacity, visible });
    if (visible) this.fit();
  }

  private fit() {
    for (const e of this.entries) {
      if (!e.placement.visible) continue;
      const [w, h] = size(e.canvas);
      if (w === e.canvas.width && h === e.canvas.height) continue;
      e.canvas.width = w;
      e.canvas.height = h;
      e.layer.resize(w, h);
    }
  }

  private tick(now: number) {
    const dt = (now - this.last) / 1000;
    this.last = now;
    if (dt > 0) this.stats.fps = this.stats.fps ? this.stats.fps * (1 - SMOOTHING) + SMOOTHING / dt : 1 / dt;
    this.stats.frames++;
    for (const e of this.entries) {
      if (!e.placement.visible && !e.layer.source) continue;
      const started = performance.now();
      try {
        const out = e.layer.frame({ ...this.bands, dt, time: (now - this.started) / 1000 }, e.params);
        if (out?.bands && now - this.fedAt > FED_MS) this.bands = out.bands;
        e.stats.cpu_ms = smooth(e.stats.cpu_ms, out?.cpu_ms ?? performance.now() - started);
        if (out?.gpu_ms) e.stats.gpu_ms = smooth(e.stats.gpu_ms, out.gpu_ms);
      } catch (err) {
        const message = err instanceof Error ? err.message : String(err);
        if (message !== e.stats.error) console.error(`${e.layer.id}:`, err);
        e.stats.error = message;
      }
    }
  }
}

export interface Spec extends Partial<Placement> {
  id: string;
}

export function parseLayers(value: string | null, fallback: Spec[]): Spec[] {
  if (!value) return fallback;
  return value
    .split(",")
    .filter(Boolean)
    .map((part) => {
      const [id, ...opts] = part.split(":");
      const spec: Spec = { id };
      for (const o of opts) {
        if ((BLENDS as readonly string[]).includes(o)) spec.blend = o as Blend;
        else if (o === "hidden") spec.visible = false;
        else if (o !== "" && Number.isFinite(Number(o))) spec.opacity = Math.min(1, Math.max(0, Number(o)));
      }
      return spec;
    });
}

function smooth(prev: number, next: number): number {
  return prev ? prev * (1 - SMOOTHING) + next * SMOOTHING : next;
}

function size(canvas: HTMLCanvasElement): [number, number] {
  const dpr = Math.min(window.devicePixelRatio || 1, MAX_DPR);
  return [Math.max(1, Math.round(canvas.clientWidth * dpr)), Math.max(1, Math.round(canvas.clientHeight * dpr))];
}
