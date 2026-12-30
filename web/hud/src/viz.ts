import { effectIndex, type State } from "@v1z/ui";
import type { AudioWindow, Telemetry } from "@v1z/ui/gen/protocol";
import type { HubSocket } from "./socket";

const ROOT = "/milkdrop";
const BLEND_SECONDS = 2.7;
const POINTS = 256;

interface Frame {
  cpu_ms: number;
  gpu_ms: number;
  interval_ms: number;
  missed: number;
  bass: number;
  mid: number;
  treb: number;
  waveform: Uint8Array;
  spectrum: Uint8Array;
  free(): void;
}

interface Viz {
  adapter(): string;
  load(name: string, blendSeconds: number, source?: string): void;
  resize(width: number, height: number): void;
  sizes(): Uint32Array;
  tend(changing: boolean): boolean;
  unseen(): void;
  set_period_ms(ms: number): void;
  set_audio(left?: Uint8Array, right?: Uint8Array): void;
  warp_source(): string;
  set_look(viz: number, art: number, warp: number, grade: number, effect: number): void;
  set_palette(name: string): void;
  add_artwork(name: string, bytes: Uint8Array): void;
  show_artwork(name: string): boolean;
  messages(): string[];
  frame(): Frame;
}

interface Module {
  default(): Promise<unknown>;
  add_file(path: string, data: Uint8Array): void;
  has_file(path: string): boolean;
  Viz: { create(canvas: HTMLCanvasElement, gpu: string, touch: boolean, seed: number): Promise<Viz> };
}

export interface VizView {
  status: string;
  local: Partial<State>;
  changed(): void;
}

const AUDIO_STALE_MS = 250;
let audio: { at: number; left: Uint8Array; right: Uint8Array } | undefined;

export function onAudio(w: AudioWindow) {
  audio = { at: performance.now(), left: w.left, right: w.right };
}

async function bytes(url: string): Promise<Uint8Array> {
  const r = await fetch(url);
  if (!r.ok) throw new Error(`${url}: ${r.status}`);
  return new Uint8Array(await r.arrayBuffer());
}

function presetUrl(name: string) {
  return `/presets/${name.split("/").map(encodeURIComponent).join("/")}.milk`;
}

function pick(src: Uint8Array, points: number, max: boolean) {
  if (src.length <= points) return src;
  const out = new Uint8Array(points);
  for (let i = 0; i < points; i++) {
    const a = Math.floor((i * src.length) / points);
    const b = Math.max(Math.floor(((i + 1) * src.length) / points), a + 1);
    out[i] = max ? Math.max(...src.subarray(a, b)) : src[a];
  }
  return out;
}

async function loadRoot(wasm: Module): Promise<Set<string>> {
  const manifest: { data: string[]; textures: string[]; native: string[] } = await (await fetch(`${ROOT}/manifest.json`)).json();
  const files = [...manifest.data.map((n) => `data/${n}`), ...manifest.textures.map((n) => `textures/${n}`)];
  await Promise.all(files.map(async (f) => wasm.add_file(`${ROOT}/${f}`, await bytes(`${ROOT}/${f}`))));
  return new Set(manifest.native.map((f) => `native/${f}`));
}

export async function startViz(canvas: HTMLCanvasElement, conn: HubSocket, view: VizView) {
  const set = (patch: Partial<State> & { status?: string }) => {
    const { status, ...local } = patch;
    if (status !== undefined) view.status = status;
    view.local = { ...view.local, ...local };
    view.changed();
  };
  if (!window.isSecureContext) throw new Error(`WebGPU needs HTTPS or localhost; ${location.host} is plain HTTP`);
  if (!("gpu" in navigator)) throw new Error("this browser has no WebGPU");
  const wasm: Module = await import(/* @vite-ignore */ `${location.origin}/viz/web.js`);
  await wasm.default();
  set({ status: "loading MilkDrop data" });
  const shaders = await loadRoot(wasm);

  const fit = () => {
    const dpr = window.devicePixelRatio || 1;
    return [Math.max(1, Math.round(canvas.clientWidth * dpr)), Math.max(1, Math.round(canvas.clientHeight * dpr))] as const;
  };
  [canvas.width, canvas.height] = fit();
  set({ status: "starting WebGPU" });
  const info = (await navigator.gpu.requestAdapter())?.info;
  const viz: Viz = await wasm.Viz.create(canvas, [info?.vendor, info?.architecture].join(" ").toLowerCase(), matchMedia("(pointer: coarse)").matches, (Math.random() * 2 ** 32) >>> 0);
  const adapter = viz.adapter();
  const describe = () => {
    const [w, h, sw, sh] = viz.sizes();
    const output = `${w}x${h} · scene ${sw}x${sh}${adapter ? ` · ${adapter}` : ""}`;
    if (output !== view.local.output) set({ output });
  };
  document.addEventListener("visibilitychange", () => viz.unseen());
  new ResizeObserver(() => {
    const [w, h] = fit();
    if (w === canvas.width && h === canvas.height) return;
    [canvas.width, canvas.height] = [w, h];
    viz.resize(w, h);
  }).observe(canvas);

  const art = new Set<string>();
  let loaded = "";
  let pending: string | undefined;
  const loadPreset = async (name: string) => {
    if (name === loaded) pending = undefined;
    if (!name || name === loaded || name === pending) return;
    pending = name;
    try {
      const path = `/presets/${name}.milk`;
      const native = name.startsWith("native/");
      const source = shaders.has(`${name}.wgsl`) ? new TextDecoder().decode(await bytes(`/${name}.wgsl`)) : undefined;
      if (!native && !wasm.has_file(path)) wasm.add_file(path, await bytes(presetUrl(name)));
      if (pending !== name) return;
      viz.load(name, loaded ? BLEND_SECONDS : 0, source);
      loaded = name;
      set({ status: "" });
    } catch (e) {
      console.warn(`viz: ${name}: ${e}`);
    } finally {
      if (pending === name) pending = undefined;
    }
  };
  let artImage = "";
  let attempted = "";
  let look = "";
  let palette: string | undefined;
  const showArt = async (name: string) => {
    try {
      if (!art.has(name)) {
        viz.add_artwork(name, await bytes(`/art/${name.split("/").map(encodeURIComponent).join("/")}`));
        art.add(name);
      }
      viz.show_artwork(name);
    } catch (e) {
      console.warn(`viz: art ${name}: ${e}`);
    }
  };
  const follow = () => {
    const s = conn.state;
    if (s.preset !== attempted) {
      attempted = s.preset;
      void loadPreset(s.preset);
    }
    if (s.art_image && s.art_image !== artImage) void showArt(s.art_image);
    artImage = s.art_image;
    const next = [s.viz_opacity, s.art ? s.art_opacity : 0, s.art_warp, s.art_grade, effectIndex(s.art_effect)] as const;
    if (next.join() !== look) {
      look = next.join();
      viz.set_look(...next);
    }
    if (s.art_palette !== palette) {
      palette = s.art_palette;
      viz.set_palette(palette);
    }
  };
  conn.subscribe(follow);
  follow();

  let frame = 0;
  let seq = 0;
  let fps = 0;
  const intervals: number[] = [];
  const t0 = performance.now();
  const tick = () => {
    requestAnimationFrame(tick);
    const live = !!audio && performance.now() - audio.at < AUDIO_STALE_MS;
    viz.set_audio(live ? audio!.left : undefined, live ? audio!.right : undefined);
    const label = live ? "nuc audio" : "test pulse";
    if (label !== view.local.audio) set({ audio: label });
    let f;
    try {
      f = viz.frame();
    } catch (e) {
      console.error(e);
      return;
    }
    viz.tend(false);
    describe();
    for (const m of viz.messages()) console.warn(`milkdrop: ${m}`);
    const warp = viz.warp_source();
    if (warp !== view.local.art_warp_source) set({ art_warp_source: warp });
    frame++;
    if (f.interval_ms > 0) {
      fps = fps ? fps * 0.95 + (1000 / f.interval_ms) * 0.05 : 1000 / f.interval_ms;
      if (intervals.length < 120) {
        intervals.push(f.interval_ms);
        if (intervals.length === 120) viz.set_period_ms([...intervals].sort((a, b) => a - b)[60]);
      }
    }
    const t: Telemetry = {
      seq: seq++,
      time: (performance.now() - t0) / 1000,
      frame,
      fps,
      cpu_ms: f.cpu_ms,
      gpu_ms: f.gpu_ms,
      missed: f.missed,
      bass: f.bass,
      mid: f.mid,
      treb: f.treb,
      waveform: pick(f.waveform, POINTS, false),
      spectrum: pick(f.spectrum, POINTS, true),
    };
    f.free();
    conn.publish(t);
  };
  requestAnimationFrame(tick);
}
