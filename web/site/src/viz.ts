export interface Frame {
  cpu_ms: number;
  gpu_ms: number;
  interval_ms: number;
  missed: number;
  bass: number;
  mid: number;
  treb: number;
  readonly waveform: Uint8Array;
  readonly spectrum: Uint8Array;
  free(): void;
}

export interface Viz {
  adapter(): string;
  load(path: string, blendSeconds: number): void;
  resize(width: number, height: number): void;
  set_period_ms(ms: number): void;
  set_audio(left?: Uint8Array, right?: Uint8Array): void;
  set_look(viz: number, art: number, warp: number, grade: number, effect: number): void;
  set_palette(name: string): void;
  accents(): string[];
  add_artwork(name: string, bytes: Uint8Array): void;
  show_artwork(name: string): boolean;
  present_artwork(name: string, bytes: Uint8Array): void;
  warp_source(): string;
  messages(): string[];
  frame(): Frame;
  free(): void;
}

export interface Rules {
  set_autopilot(on: boolean, dials: string): string;
  mix(dials: string): string;
  hear(event: string, data: string): string | undefined;
  lead_waveform(): string;
  set_waveform(hash: string, columns: Uint8Array): void;
  unlink(): void;
  deal_cut(showing: string): string | undefined;
  pick_cut(name: string): boolean;
  retire_cut(name: string): void;
  set_auto_switch(on: boolean): void;
  switched(): void;
  joined(track: string): void;
  on_track(): boolean;
  switch_due(track?: string): boolean;
}

export interface Module {
  default(init?: { module_or_path: URL }): Promise<unknown>;
  add_file(path: string, data: Uint8Array): void;
  has_file(path: string): boolean;
  window_size(): number;
  Rules: new (cuts: string[], switchSeconds: number, seed: number) => Rules;
  Viz: { create(canvas: HTMLCanvasElement, width: number, height: number, seed: number): Promise<Viz>; palettes(): string[] };
}

export const BASE = import.meta.env.BASE_URL;

export async function bytes(url: string): Promise<Uint8Array> {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`${url}: ${r.status}`);
  return new Uint8Array(await r.arrayBuffer());
}

export function encodePath(p: string): string {
  return p.split("/").map(encodeURIComponent).join("/");
}

export async function loadRenderer(): Promise<Module> {
  const v = `?v=${import.meta.env.VITE_VIZ_VERSION}`;
  const wasm: Module = await import(/* @vite-ignore */ new URL(`${BASE}viz/web.js${v}`, location.href).href);
  await wasm.default({ module_or_path: new URL(`${BASE}viz/web_bg.wasm${v}`, location.href) });
  const manifest: { data: string[]; textures: string[] } = await (await fetch(`${BASE}milkdrop/manifest.json`)).json();
  const files = [...manifest.data.map((n) => `data/${n}`), ...manifest.textures.map((n) => `textures/${n}`)];
  await Promise.all(files.map(async (f) => wasm.add_file(`/milkdrop/${f}`, await bytes(`${BASE}milkdrop/${f}`))));
  return wasm;
}

export const seed = () => (Math.random() * 2 ** 32) >>> 0;
