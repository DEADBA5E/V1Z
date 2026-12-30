import { type Controller, CutLayer, cutLibrary, HudMode, loadLibrary, MODES, overlay, type Panel, type PresetPicker } from "@v1z/ui";
import { HubSocket, hubUrl, msgpack } from "./socket";
import { onAudio, startViz, type VizView } from "./viz";
import "./style.css";

const params = new URLSearchParams(location.search);
const view = params.get("view");
const viz = view === "viz" || location.pathname === "/viz";
const display = viz || view === "display";
const all = params.has("all");

const root = document.getElementById("root")!;
document.documentElement.classList.toggle("display", display);
document.documentElement.classList.toggle("viz", viz);

const conn = new HubSocket(hubUrl(), msgpack, viz ? { audio: onAudio } : { subscribe: display ? { rate: Number(params.get("rate")) || 60, points: 256 } : { rate: 30, points: 128 } });
const vizView: VizView = { status: "loading renderer", local: {}, changed: () => ctl.refresh() };
const ctl = overlay(conn, () => vizView.local);

const make = <K extends keyof HTMLElementTagNameMap>(tag: K, attrs: Record<string, string> = {}, controller: Controller = ctl) => {
  const e = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  (e as unknown as { controller: Controller }).controller = controller;
  return e;
};

const picker = document.createElement("v1z-picker");
const panel = make("v1z-panel", { shape: display ? "display" : "remote", ...(viz ? { engine: "MilkDrop 2.25c · WebGPU" } : {}) });
const strip = make("v1z-strip");
const code = make("v1z-join");
const ids = document.createElement("div");
ids.className = "ids";
ids.append(make("v1z-cards", { only: "tracks", stacked: "" }));
const layout = document.createElement("div");
layout.className = "hud";
layout.append(panel, ...(display ? [strip, code, ids] : []), picker);
root.append(layout);

loadLibrary(undefined, all).then(
  (lib) => {
    picker.library = lib;
    (panel as Panel).picker = picker as PresetPicker;
  },
  () => {},
);
const cutPicker = document.createElement("v1z-picker");
cutPicker.setAttribute("noun", "cuts");
cutPicker.library = cutLibrary();
layout.append(cutPicker);
(panel as Panel).cutPicker = cutPicker as PresetPicker;
for (const p of [picker, cutPicker]) {
  p.addEventListener("pick", () => {
    if (matchMedia("(max-width: 720px)").matches) p.close();
  });
}

const paint = () => {
  const mode = display ? conn.state.mode : HudMode.Full;
  layout.style.opacity = display ? String(conn.state.hud_opacity || 1) : "";
  layout.classList.toggle("coded", !!conn.state.qr);
  layout.classList.toggle("identified", conn.state.id);
  layout.classList.toggle("alone", mode !== HudMode.Compact);
  panel.hidden = mode !== HudMode.Full;
  strip.hidden = mode !== HudMode.Compact;
  code.hidden = !conn.state.qr;
  ids.hidden = !conn.state.id;
  if (mode !== HudMode.Full) for (const p of [picker, cutPicker]) if (p.isOpen) p.close();
};
ctl.subscribe(paint);
paint();

if (view === "display") {
  new CutLayer(conn, {
    fps: 30,
    place: (canvas) => root.prepend(canvas),
    report: (text) => void fetch("/api/log", { body: JSON.stringify({ level: "warn", source: "cuts", text }), headers: { "content-type": "application/json" }, method: "POST" }),
    size: (detail) => [960 * detail, 540 * detail],
  });
}

const fullscreen = () => (document.fullscreenElement ? document.exitFullscreen() : document.documentElement.requestFullscreen());

if (display) {
  const keys: Record<string, () => unknown> = {
    h: () => conn.send({ action: "hud.mode", value: MODES[(MODES.indexOf(conn.state.mode) + 1) % MODES.length] }),
    n: () => conn.send({ action: "preset.next" }),
    r: () => conn.send({ action: "preset.random" }),
    a: () => conn.send({ action: "art.next" }),
    q: () => conn.send({ action: "hud.qr", value: !conn.state.qr }),
    i: () => conn.send({ action: "hud.id", value: !conn.state.id }),
    ...(viz ? { f: fullscreen } : {}),
  };
  addEventListener("keydown", (e) => {
    const target = e.composedPath()[0];
    if (e.metaKey || e.ctrlKey || e.altKey || target instanceof HTMLInputElement || target instanceof HTMLSelectElement) return;
    void keys[e.key.toLowerCase()]?.();
  });
}

if (viz) {
  const canvas = document.createElement("canvas");
  canvas.className = "viz";
  const status = document.createElement("div");
  status.className = "viz-status";
  root.prepend(canvas, status);
  const showStatus = (text: string, bad = false) => {
    status.textContent = text;
    status.hidden = !text;
    status.classList.toggle("bad", bad);
  };
  const changed = vizView.changed;
  vizView.changed = () => {
    showStatus(vizView.status);
    changed();
  };
  showStatus(vizView.status);
  canvas.addEventListener("dblclick", () => void fullscreen());
  startViz(canvas, conn, vizView).catch((e) => showStatus(String(e?.message ?? e), true));
}
