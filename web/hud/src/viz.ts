import { createEffect, createSignal, getOwner, on, runWithOwner } from "solid-js";
import type { AudioWindow, Telemetry } from "@v1z/ui/gen/protocol";
import { ArtEffect } from "@v1z/ui/gen/protocol";
import type { Connection } from "./socket";

const ROOT = "/milkdrop";
const SCENE = [1920, 1080] as const;
const BLEND_SECONDS = 2.7;
const POINTS = 256;
const EFFECTS = [ArtEffect.None, ArtEffect.Vinyl, ArtEffect.Vhs, ArtEffect.Bounce, ArtEffect.Pixel, ArtEffect.Ascii];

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
  load(path: string, blendSeconds: number): void;
  resize(width: number, height: number): void;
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
  Viz: { create(canvas: HTMLCanvasElement, width: number, height: number, seed: number): Promise<Viz> };
}

export const [vizStatus, setVizStatus] = createSignal("loading renderer");
export const [vizOutput, setVizOutput] = createSignal("");
export const [vizAudio, setVizAudio] = createSignal("test pulse");
export const [vizWarp, setVizWarp] = createSignal("");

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

async function loadRoot(wasm: Module) {
  const manifest: { data: string[]; textures: string[] } = await (await fetch(`${ROOT}/manifest.json`)).json();
  const files = [...manifest.data.map((n) => `data/${n}`), ...manifest.textures.map((n) => `textures/${n}`)];
  await Promise.all(files.map(async (f) => wasm.add_file(`${ROOT}/${f}`, await bytes(`${ROOT}/${f}`))));
}

export async function startViz(canvas: HTMLCanvasElement, conn: Connection) {
  const owner = getOwner();
  if (!window.isSecureContext) throw new Error(`WebGPU needs HTTPS or localhost; ${location.host} is plain HTTP`);
  if (!("gpu" in navigator)) throw new Error("this browser has no WebGPU");
  const wasm: Module = await import(/* @vite-ignore */ `${location.origin}/viz/web.js`);
  await wasm.default();
  setVizStatus("loading MilkDrop data");
  await loadRoot(wasm);

  const fit = () => {
    const dpr = window.devicePixelRatio || 1;
    return [Math.max(1, Math.round(canvas.clientWidth * dpr)), Math.max(1, Math.round(canvas.clientHeight * dpr))] as const;
  };
  [canvas.width, canvas.height] = fit();
  setVizStatus("starting WebGPU");
  const viz: Viz = await wasm.Viz.create(canvas, SCENE[0], SCENE[1], (Math.random() * 2 ** 32) >>> 0);
  const adapter = viz.adapter();
  const describe = () => setVizOutput(`${canvas.width}x${canvas.height} · scene ${SCENE[0]}x${SCENE[1]}${adapter ? ` · ${adapter}` : ""}`);
  describe();
  new ResizeObserver(() => {
    const [w, h] = fit();
    if (w === canvas.width && h === canvas.height) return;
    [canvas.width, canvas.height] = [w, h];
    viz.resize(w, h);
    describe();
  }).observe(canvas);

  const art = new Set<string>();
  let loaded = "";
  let pending: string | undefined;
  const loadPreset = async (name: string) => {
    if (!name || name === loaded) return;
    pending = name;
    try {
      const path = presetUrl(name);
      if (!wasm.has_file(path)) wasm.add_file(path, await bytes(path));
      if (pending !== name) return;
      viz.load(path, loaded ? BLEND_SECONDS : 0);
      loaded = name;
      setVizStatus("");
    } catch (e) {
      console.warn(`viz: ${name}: ${e}`);
    }
  };
  runWithOwner(owner, () => {
    createEffect(on(() => conn.state.preset, (p) => void loadPreset(p)));

    createEffect(
      on(
        () => conn.state.art_image,
        async (name) => {
          if (!name) return;
          try {
            if (!art.has(name)) {
              viz.add_artwork(name, await bytes(`/art/${name.split("/").map(encodeURIComponent).join("/")}`));
              art.add(name);
            }
            viz.show_artwork(name);
          } catch (e) {
            console.warn(`viz: art ${name}: ${e}`);
          }
        },
      ),
    );

    createEffect(() => {
      const s = conn.state;
      viz.set_look(s.viz_opacity, s.art ? s.art_opacity : 0, s.art_warp, s.art_grade, Math.max(0, EFFECTS.indexOf(s.art_effect)));
    });
    createEffect(() => viz.set_palette(conn.state.art_palette));
  });

  let frame = 0;
  let seq = 0;
  let fps = 0;
  const intervals: number[] = [];
  const t0 = performance.now();
  const tick = () => {
    requestAnimationFrame(tick);
    const live = !!audio && performance.now() - audio.at < AUDIO_STALE_MS;
    viz.set_audio(live ? audio!.left : undefined, live ? audio!.right : undefined);
    setVizAudio(live ? "nuc audio" : "test pulse");
    let f;
    try {
      f = viz.frame();
    } catch (e) {
      console.error(e);
      return;
    }
    for (const m of viz.messages()) console.warn(`milkdrop: ${m}`);
    setVizWarp(viz.warp_source());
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
