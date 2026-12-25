import { Bound, child, el, meter, sheet } from "./dom";
import { HudMode, Level, type Telemetry } from "./gen/protocol";
import type { Logs } from "./logs";
import { bpm } from "./now";
import "./logs";
import "./now";
import "./stats";

export const MODES = [HudMode.Full, HudMode.Compact, HudMode.Hidden] as const;

const modesCss = sheet(`
.modes { display: flex; gap: 0.5em; }
button { flex: 1; text-transform: capitalize; }
:host([touch]) button { height: 44px; }
`);

export class Modes extends Bound {
  private buttons = MODES.map((m) => {
    const b = el("button", { type: "button", textContent: m });
    b.addEventListener("click", () => this.send({ action: "hud.mode", value: m }));
    return b;
  });

  constructor() {
    super(modesCss);
    this.root.append(el("div", { className: "modes", role: "group", ariaLabel: "HUD" }, ...this.buttons));
  }

  protected paint() {
    MODES.forEach((m, i) => this.buttons[i].setAttribute("aria-pressed", String(this.ctl?.state.mode === m)));
  }
}

const joinCss = sheet(`
:host { flex: none; }
.join {
  display: inline-flex; flex-direction: column; align-items: center; gap: 0.4vh; padding: 0.6vh;
  border-radius: 6px; border: 1px solid var(--line); background: rgb(10 12 20 / 0.6);
  font: 1.1vh/1.2 var(--mono);
}
img { width: 8vh; height: 8vh; border-radius: 3px; }
`);

export class Join extends Bound {
  static observedAttributes = ["qr"];

  private img = el("img", { alt: "" });
  private url = el("span");

  constructor() {
    super(joinCss);
    this.root.append(el("div", { className: "join" }, this.img, this.url));
  }

  attributeChangedCallback() {
    this.paint();
  }

  protected paint() {
    const qr = this.getAttribute("qr") ?? "/api/qr.svg";
    if (this.img.getAttribute("src") !== qr) this.img.src = qr;
    this.url.textContent = (this.ctl?.state.url ?? "").replace(/\/$/, "");
  }
}

const stripCss = sheet(`
.strip {
  display: flex; align-items: center; gap: 1.5vw; padding: 0.8vh 1.6vw; white-space: nowrap;
  border-top: 1px solid var(--line); background: var(--glass); font-size: 1.6vh;
}
b.brand { font-weight: 700; }
.meter { flex: none; width: 12vw; }
.name { max-width: 40vw; font-weight: 600; flex: none; }
.text { overflow: hidden; text-overflow: ellipsis; color: var(--dim); }
.text.warn { color: var(--warn); }
.text.error { color: var(--error); }
`);

export class Strip extends Bound {
  private name = el("span", { className: "name" });
  private artist = el("span", { className: "tag" });
  private tempo = el("span", { className: "tag" });
  private fps = meter("fps");
  private last = el("span", { className: "text" });

  constructor() {
    super(stripCss);
    this.root.append(el("div", { className: "strip" }, el("b", { className: "brand", textContent: "V1Z" }), this.name, this.tempo, this.fps.root, this.last));
  }

  protected paint() {
    const s = this.ctl?.state;
    if (!s) return;
    const playing = !!s.now.title;
    this.name.textContent = playing ? s.now.title : s.preset || s.scene;
    this.artist.textContent = playing && s.now.artist ? ` · ${s.now.artist}` : "";
    this.name.append(this.artist);
    this.tempo.hidden = !playing;
    this.tempo.textContent = `${bpm(s.now.bpm)} BPM`;
    const line = this.ctl?.logs?.at(-1);
    this.last.hidden = !line;
    this.last.textContent = line?.text ?? "";
    this.last.className = `text ${line && line.level !== Level.Info ? line.level : ""}`;
  }

  protected frame(t: Telemetry) {
    this.fps.set(t.fps / 60, t.fps.toFixed(0));
  }
}

const panelCss = sheet(`
:host { --v1z-cover: 5.2em; }
.panel { display: flex; flex-direction: column; gap: 0.6em; height: 100%; min-height: 0; }
header { display: flex; align-items: baseline; gap: 0.6em; }
h1 { margin: 0; font-size: 1.3em; letter-spacing: 0.14em; }
.dot { width: 0.55em; height: 0.55em; border-radius: 50%; background: var(--error); align-self: center; }
.dot.on { background: #5be08a; }
.engine { color: var(--dim); }
.host { margin-left: auto; color: var(--dim); }
.warp { border: 1px solid var(--line); border-radius: 4px; padding: 0.1em 0.4em; }
.warp.fallback { color: var(--warn); }
.faders { display: flex; flex-direction: column; gap: 0.4em; }
.fader { display: flex; align-items: center; gap: 0.8em; font-size: 1.25em; }
.fader .label { width: 7em; color: var(--dim); white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.fader .val { width: 2.4em; text-align: right; font-variant-numeric: tabular-nums; }
.fader input { flex: 1; min-width: 0; height: 2.6em; margin: 0; background: transparent; appearance: none; -webkit-appearance: none; cursor: pointer; touch-action: none; }
.fader input::-webkit-slider-runnable-track { height: 0.7em; border-radius: 0.35em; background: linear-gradient(90deg, var(--accent) var(--pct, 50%), rgb(255 255 255 / 0.14) var(--pct, 50%)); }
.fader input::-moz-range-track { height: 0.7em; border-radius: 0.35em; background: rgb(255 255 255 / 0.14); }
.fader input::-moz-range-progress { height: 0.7em; border-radius: 0.35em; background: var(--accent); }
.fader input::-webkit-slider-thumb { -webkit-appearance: none; width: 1.6em; height: 1.6em; margin-top: -0.45em; border-radius: 50%; background: #fff; border: 2px solid var(--accent); }
.fader input::-moz-range-thumb { width: 1.6em; height: 1.6em; border-radius: 50%; background: #fff; border: 2px solid var(--accent); }
v1z-logs { flex: none; }
v1z-logs[open] { flex: 1; }
footer { display: flex; align-items: flex-end; gap: 0.8em; }
v1z-modes { flex: 1; }

:host([shape=display]) .panel { padding: 1.6vh 1.2vw; border-left: 1px solid var(--line); background: var(--glass); font-size: 1.35vh; }
:host([shape=display]) footer { margin-top: auto; }

:host([shape=remote]) { --v1z-cover: 6.5em; font-size: 16px; }
:host([shape=remote]) .panel { height: auto; }
:host([shape=remote]) button { height: 44px; min-width: 44px; }
:host([shape=remote]) .named { flex-wrap: wrap; }
:host([shape=remote]) .named .name { order: -1; flex-basis: 100%; white-space: normal; display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; }
:host([shape=remote]) .named button { flex: 1; }
:host([shape=remote]) .fader input { height: 44px; }
`);

function fader(label: string, min: number, send: (v: number) => void) {
  const input = el("input", { type: "range", min: String(min), max: "1", step: "0.01", ariaLabel: label });
  const val = el("span", { className: "val" });
  let dragging = false;
  let pending: number | undefined;
  let raf = 0;
  const show = (v: number) => {
    input.style.setProperty("--pct", `${((v - min) / (1 - min)) * 100}%`);
    val.textContent = String(Math.round(v * 100));
  };
  input.addEventListener("input", () => {
    dragging = true;
    pending = Number(input.value);
    show(pending);
    raf ||= requestAnimationFrame(() => {
      raf = 0;
      if (pending !== undefined) send(pending);
    });
  });
  input.addEventListener("change", () => (dragging = false));
  return {
    root: el("label", { className: "fader" }, el("span", { className: "label", textContent: label }), input, val),
    set(v: number) {
      if (dragging) return;
      input.value = String(v);
      show(v);
    },
  };
}

export class Panel extends Bound {
  static observedAttributes = ["shape", "engine"];

  private dot = el("span", { className: "dot" });
  private engine = el("span", { className: "engine" });
  private host = el("span", { className: "host" });
  private artOn = el("button", { type: "button" });
  private follow = el("button", { type: "button", textContent: "Follow", title: "Show the cover of what the DJ is playing" });
  private artName = el("span", { className: "name" });
  private warp = el("span", { className: "tag warp", title: "What drives the artwork warp" });
  private grade = fader("Grade", 0, (v) => this.send({ action: "art.grade", value: v }));
  private opacity = fader("HUD opacity", 0.1, (v) => this.send({ action: "hud.opacity", value: v }));
  private logs = child<Logs>("v1z-logs");
  private join = child("v1z-join");

  constructor() {
    super(panelCss);
    const next = el("button", { type: "button", textContent: "Art", title: "Next artwork" });
    next.addEventListener("click", () => this.send({ action: "art.next" }));
    this.artOn.addEventListener("click", () => this.send({ action: "art.enabled", value: !this.ctl?.state.art }));
    this.follow.addEventListener("click", () => this.send({ action: "art.follow", value: !this.ctl?.state.art_follow }));
    this.root.append(
      el(
        "aside",
        { className: "panel" },
        el("header", {}, el("h1", { textContent: "V1Z" }), this.dot, this.engine, this.host),
        child("v1z-now"),
        child("v1z-stats"),
        child("v1z-scope"),
        el("div", { className: "row named" }, next, this.artOn, this.follow, this.artName, this.warp),
        el("div", { className: "faders" }, this.grade.root, this.opacity.root),
        this.logs,
        el("footer", {}, child("v1z-modes"), this.join),
      ),
    );
  }

  attributeChangedCallback() {
    const display = this.getAttribute("shape") === "display";
    this.root.querySelector("v1z-stats")?.toggleAttribute("wide", display);
    this.logs.setAttribute("remember", display ? "display" : "remote");
    this.logs.toggleAttribute("touch", !display);
    this.root.querySelector("v1z-modes")?.toggleAttribute("touch", !display);
    this.paint();
  }

  protected paint() {
    const s = this.ctl?.state;
    if (!s) return;
    const display = this.getAttribute("shape") === "display";
    this.dot.classList.toggle("on", this.ctl?.connected ?? true);
    this.engine.textContent = this.getAttribute("engine") ?? s.engine;
    this.host.textContent = s.host;
    this.host.hidden = !display;
    this.join.hidden = !display;
    this.artOn.textContent = s.art ? "On" : "Off";
    this.artOn.setAttribute("aria-pressed", String(s.art));
    this.follow.hidden = !s.link;
    this.follow.setAttribute("aria-pressed", String(s.art_follow));
    this.artName.textContent = s.art_image || "no artwork";
    this.artName.title = s.art_image;
    this.warp.hidden = !s.art_warp_source;
    this.warp.textContent = `warp: ${s.art_warp_source}`;
    this.warp.classList.toggle("fallback", s.art_warp_source === "fallback");
    this.grade.set(s.art_grade);
    this.opacity.set(s.hud_opacity);
  }
}

for (const [tag, ctor] of [
  ["v1z-modes", Modes],
  ["v1z-join", Join],
  ["v1z-strip", Strip],
  ["v1z-panel", Panel],
] as const)
  if (!customElements.get(tag)) customElements.define(tag, ctor);

declare global {
  interface HTMLElementTagNameMap {
    "v1z-modes": Modes;
    "v1z-join": Join;
    "v1z-strip": Strip;
    "v1z-panel": Panel;
  }
}
