import type { Cards } from "./cards";
import "./cards";
import { type Controller, DEFAULT_GRADE, EFFECTS } from "./controller";
import { Bound, child, el, icon, sheet } from "./dom";
import { ArtEffect, HudMode, LightsStatus, type State, type Telemetry } from "./gen/protocol";
import { EFFECT_LABELS, ICONS } from "./hud";
import type { PresetPicker } from "./picker";
import { clock, presetName } from "./track";
import "./wave";

export const MODES = [HudMode.Full, HudMode.Compact, HudMode.Hidden] as const;

const LOG_LINES = 40;

const LIGHTS: Record<LightsStatus, string> = { none: "Lights", blocked: "Allow lights", connected: "Lights", unplugged: "Lights unplugged" };

const faderCss = `
.fader { display: flex; align-items: center; gap: 0.6em; min-width: 0; }
.fader .label { color: var(--dim); white-space: nowrap; }
.fader .val { width: 2em; text-align: right; font-variant-numeric: tabular-nums; }
.fader.off { opacity: 0.35; }
.fader input { flex: 1; width: 2em; min-width: 0; height: 2.2em; margin: 0; background: transparent; appearance: none; -webkit-appearance: none; cursor: pointer; touch-action: none; }
.fader input::-webkit-slider-runnable-track { height: 0.5em; border-radius: 0.25em; background: linear-gradient(90deg, var(--accent) var(--pct, 50%), rgb(255 255 255 / 0.14) var(--pct, 50%)); }
.fader input::-moz-range-track { height: 0.5em; border-radius: 0.25em; background: rgb(255 255 255 / 0.14); }
.fader input::-moz-range-progress { height: 0.5em; border-radius: 0.25em; background: var(--accent); }
.fader input::-webkit-slider-thumb { -webkit-appearance: none; width: 1.3em; height: 1.3em; margin-top: -0.4em; border-radius: 50%; background: #fff; border: 0; }
.fader input::-moz-range-thumb { width: 1.3em; height: 1.3em; border-radius: 50%; background: #fff; border: 0; }
`;

const joinCss = sheet(`
img { display: block; width: 100%; border: 1px solid var(--line); border-radius: 6px; }
`);

export class Join extends Bound {
  static observedAttributes = ["qr", "hidden"];

  private img = el("img", { alt: "QR code of the remote" });

  constructor() {
    super(joinCss);
    this.root.append(this.img);
  }

  attributeChangedCallback() {
    this.paint();
  }

  protected paint() {
    const qr = this.getAttribute("qr") ?? "/api/qr.svg";
    if (!this.hidden && this.img.getAttribute("src") !== qr) this.img.src = qr;
  }
}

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

type Fader = ReturnType<typeof fader>;

function button(label: string, title: string, press: () => void) {
  const b = el("button", { type: "button", textContent: label, title });
  b.addEventListener("click", press);
  return b;
}

const iconButton = (path: string, title: string, press: () => void) => Object.assign(button("", title, press), { innerHTML: icon(path), ariaLabel: title });

const press = (b: HTMLElement, on: boolean) => b.setAttribute("aria-pressed", String(on));

function lookOf(send: Controller["send"]) {
  return {
    viz: fader("Presets", 0, (v) => send({ action: "viz.opacity", value: v })),
    art: fader("Art", 0, (v) => send({ action: "art.opacity", value: v })),
    warp: fader("Warp", 0, (v) => send({ action: "art.warp", value: v })),
  };
}

const cutFader = (send: Controller["send"]) => fader("Cuts", 0, (v) => send({ action: "cut.opacity", value: v }));

function paintLook(look: Record<"viz" | "art" | "warp", Fader>, s: Readonly<State>) {
  look.viz.set(s.viz_opacity);
  look.art.set(s.art_opacity);
  look.warp.set(s.art_warp);
  for (const f of [look.art, look.warp]) f.root.classList.toggle("off", !s.art);
}

const stripCss = sheet(`
.strip { display: grid; gap: 0.6em; }
.controls { display: flex; align-items: center; gap: 1.2em; white-space: nowrap; }
.controls button { display: grid; place-items: center; }
.controls svg { width: 1.3em; height: 1.3em; fill: none; stroke: currentColor; stroke-width: 2; }
.buttons { display: flex; gap: 0.5em; }
.fader { flex: 1; }
.fps { min-width: 3.6em; text-align: right; font-variant-numeric: tabular-nums; }
${faderCss}
`);

export class Strip extends Bound {
  private art = button("Art", "Show artwork", () => this.send({ action: "art.enabled", value: !this.ctl?.state.art }));
  private autopilot = button("Autopilot", "Change the preset and the look on cue points", () => this.send({ action: "autopilot", value: !this.ctl?.state.autopilot }));
  private look = lookOf((a) => this.send(a));
  private cards = child<Cards>("v1z-cards");
  private cut = cutFader((a) => this.send(a));
  private fps = el("span", { className: "tag fps" });

  constructor() {
    super(stripCss);
    const { viz, art, warp } = this.look;
    this.root.append(
      el(
        "div",
        { className: "strip" },
        el(
          "div",
          { className: "controls" },
          el(
            "div",
            { className: "buttons" },
            this.art,
            this.autopilot,
            iconButton(ICONS.prev, "Previous preset", () => this.send({ action: "preset.prev" })),
            iconButton(ICONS.next, "Next preset", () => this.send({ action: "preset.next" })),
          ),
          viz.root,
          this.cut.root,
          art.root,
          warp.root,
          this.fps,
        ),
        this.cards,
        child("v1z-wave"),
      ),
    );
  }

  protected paint() {
    const s = this.ctl?.state;
    if (!s) return;
    press(this.art, s.art);
    press(this.autopilot, !!s.autopilot);
    this.autopilot.hidden = !s.link && !s.autopilot;
    if (s.id) this.cards.setAttribute("only", "looks");
    else this.cards.removeAttribute("only");
    paintLook(this.look, s);
    this.cut.root.hidden = !s.cuts;
    this.cut.set(s.cut_opacity);
  }

  protected frame(t: Telemetry) {
    this.fps.textContent = `${t.fps.toFixed(0)} fps`;
  }
}

const panelCss = sheet(`
.pane { display: flex; flex-direction: column; gap: 0.7em; height: 100%; padding: 0.8em; line-height: 1.3; }
.group { display: flex; flex-direction: column; gap: 0.7em; min-width: 0; }
v1z-wave { --v1z-wave: 4.8em; }
.row { gap: 0.4em; }
.row > button, .row > select { flex: 1 1 0; min-width: 0; height: 2.5em; padding: 0 0.3em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.row > select { padding: 0 0.6em; font-size: max(1em, var(--v1z-select, 0px)); height: 2.5rem; max-height: 2.5em; }
.row svg { width: 1.6em; height: 1.6em; fill: none; stroke: currentColor; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round; vertical-align: middle; }
.row > .wide { flex-grow: 1.8; }
.modes > button { flex-basis: auto; }
.faders .label { width: 3.8em; }
.colors > button { height: 2.1em; border-radius: 1em; }
.colors > button i { display: block; width: 1.3em; height: 1.3em; margin: auto; border-radius: 50%; background: conic-gradient(var(--swatch)); }
.foot { margin-top: auto; display: flex; flex-direction: column; gap: 0.5em; }
.status { display: flex; align-items: center; gap: 0.6em; color: var(--dim); font-size: 0.9em; white-space: nowrap; font-variant-numeric: tabular-nums; }
.status .host { flex: 1; overflow: hidden; text-overflow: ellipsis; }
.status button { height: 2em; }
.dot { width: 0.6em; height: 0.6em; border-radius: 50%; background: var(--error); flex: none; }
.dot.on { background: #5be08a; }
.log { flex: 1; min-height: 0; overflow: hidden; display: flex; flex-direction: column; justify-content: flex-end; font: 0.8em/1.4 var(--mono); }
.log div { flex: none; overflow-wrap: anywhere; }
.log time { color: var(--dim); }
.log .warn { color: var(--warn); }
.log .error { color: var(--error); }
${faderCss}
:host([shape=display]) .pane { border-left: 1px solid var(--line); background: var(--glass); }

:host([shape=remote]) {
  --v1z-select: 16px;
  --tall: 100vh;
  --edges: env(safe-area-inset-top, 0px) + env(safe-area-inset-bottom, 0px);
  height: var(--tall);
  max-width: 560px; margin: 0 auto;
  padding: env(safe-area-inset-top, 0px) env(safe-area-inset-right, 0px) env(safe-area-inset-bottom, 0px) env(safe-area-inset-left, 0px);
  font-size: min(18px, (var(--tall) - (var(--edges))) / 47, 100vw / 23);
}
@supports (height: 100dvh) { :host([shape=remote]) { --tall: 100dvh; } }
@media (orientation: landscape) and (max-height: 500px) {
  :host([shape=remote]) { max-width: none; font-size: min(18px, (var(--tall) - (var(--edges))) / 26, 100vw / 46); }
  :host([shape=remote]) .pane:not(.open) { display: grid; grid-template-columns: 1fr 1fr; grid-template-rows: 1fr auto; column-gap: 1.4em; }
  :host([shape=remote]) .adjust { grid-column: 2; grid-row: 1 / 3; }
  :host([shape=remote]) .foot { grid-column: 1; grid-row: 2; }
}
`);

export class Panel extends Bound {
  static observedAttributes = ["shape", "engine"];

  private cards = child<Cards>("v1z-cards", { stacked: "" });
  private presets = button("Presets", "Presets", () => this.pickerEl?.toggle());
  private cuts = button("Cuts", "Cuts", () => this.cutPickerEl?.toggle());
  private art = button("Art", "Show artwork", () => this.send({ action: "art.enabled", value: !this.ctl?.state.art }));
  private follow = button("Cover", "Show the cover of what's playing", () => this.send({ action: "art.follow", value: !this.ctl?.state.art_follow }));
  private nextArt = button("Next art", "Next artwork", () => this.send({ action: "art.next" }));
  private autopilot = button("Autopilot", "Change the preset and the look on cue points", () => this.send({ action: "autopilot", value: !this.ctl?.state.autopilot }));
  private auto = button("Auto", "Switch presets on their own", () => this.send({ action: "preset.auto", value: !this.ctl?.state.auto_switch }));
  private web = button("Web", "Web layers", () => this.send({ action: "web.enabled", value: !this.ctl?.state.web }));
  private look = lookOf((a) => this.send(a));
  private cut = cutFader((a) => this.send(a));
  private grade = fader("Color", 0, (v) => this.send({ action: "art.grade", value: v }));
  private opacity = fader("HUD", 0.1, (v) => this.send({ action: "hud.opacity", value: v }));
  private lights = button("Lights", "Turn the lights on or off", () => this.pressLights());
  private strobe = button("Strobe", "Flash the strobe", () => this.send({ action: "lights.strobe", value: !this.ctl?.state.lights_strobe }));
  private glow = fader("Lights", 0, (v) => this.send({ action: "lights.level", value: v }));
  private rig = el("div", { className: "row" }, this.lights, this.strobe);
  private colors = el("div", { className: "row colors", role: "group", ariaLabel: "Color" });
  private effect = el("select", { ariaLabel: "Effect", title: "Artwork effect" }, ...EFFECTS.map((fx) => el("option", { value: fx, textContent: fx === ArtEffect.None ? "No effect" : EFFECT_LABELS[fx] })));
  private source = el("select", { ariaLabel: "Audio source", title: "Audio source" });
  private modes = MODES.map((m) => button(m[0].toUpperCase() + m.slice(1), `${m} HUD`, () => this.send({ action: "hud.mode", value: m })));
  private qr = button("QR", "Show the QR code on the screen", () => this.send({ action: "hud.qr", value: !this.ctl?.state.qr }));
  private ids = button("ID", "Show the tracks that are playing on the screen", () => this.send({ action: "hud.id", value: !this.ctl?.state.id }));
  private dot = el("span", { className: "dot" });
  private host = el("span", { className: "host" });
  private fps = el("span");
  private more = button("Log", "Latest log messages", () => this.open(!this.pane.classList.contains("open")));
  private play: HTMLElement;
  private adjust: HTMLElement;
  private log = el("div", { className: "log", hidden: true });
  private pane: HTMLElement;
  private pickerEl?: PresetPicker;
  private cutPickerEl?: PresetPicker;
  private palettes = "";
  private sources = "";

  constructor() {
    super(panelCss);
    const { viz, art, warp } = this.look;
    this.presets.className = "wide";
    this.cuts.className = "wide";
    this.autopilot.className = "wide";
    this.play = el(
      "div",
      { className: "group" },
      this.cards,
      child("v1z-wave"),
      el(
        "div",
        { className: "row" },
        iconButton(ICONS.prev, "Previous preset", () => this.send({ action: "preset.prev" })),
        this.presets,
        iconButton(ICONS.random, "Random preset", () => this.send({ action: "preset.random" })),
        iconButton(ICONS.next, "Next preset", () => this.send({ action: "preset.next" })),
        this.cuts,
      ),
      el("div", { className: "row" }, this.art, this.follow, this.nextArt, this.web, this.auto, this.autopilot),
    );
    this.adjust = el(
      "div",
      { className: "group adjust" },
      el("div", { className: "faders" }, viz.root, this.cut.root, art.root, warp.root, this.grade.root, this.opacity.root, this.glow.root),
      this.colors,
      el("div", { className: "row" }, this.effect, this.source),
      this.rig,
    );
    const foot = el("div", { className: "foot" }, el("div", { className: "row modes" }, ...this.modes, this.qr, this.ids), el("div", { className: "status" }, this.dot, this.host, this.fps, this.more));
    this.pane = el("aside", { className: "pane" }, this.play, this.adjust, this.log, foot);
    this.root.append(this.pane);
    this.effect.addEventListener("change", () => this.send({ action: "art.effect", value: this.effect.value as ArtEffect }));
    this.source.addEventListener("change", () => this.send({ action: "audio.source", value: this.source.value }));
  }

  set picker(p: PresetPicker) {
    this.pickerEl = p;
    p.addEventListener("pick", (e) => this.send({ action: "preset.load", value: (e as CustomEvent<string>).detail }));
    p.addEventListener("toggle", () => p.isOpen && this.cutPickerEl?.close());
    this.paint();
  }

  set cutPicker(p: PresetPicker) {
    this.cutPickerEl = p;
    p.addEventListener("pick", (e) => this.send({ action: "cut.load", value: (e as CustomEvent<string>).detail }));
    p.addEventListener("toggle", () => p.isOpen && this.pickerEl?.close());
    this.paint();
  }

  attributeChangedCallback() {
    this.paint();
  }

  private pressLights() {
    const s = this.ctl?.state;
    if (s?.lights === LightsStatus.Blocked) this.send({ action: "lights.access" });
    else this.send({ action: "lights.enabled", value: !s?.lights_on });
  }

  private paintLights(s: Readonly<State>) {
    const ready = s.lights === LightsStatus.Connected;
    this.rig.hidden = !s.lights || s.lights === LightsStatus.None;
    this.strobe.hidden = this.glow.root.hidden = !ready;
    this.lights.disabled = s.lights === LightsStatus.Unplugged;
    this.lights.textContent = LIGHTS[s.lights] ?? LIGHTS.none;
    press(this.lights, ready && s.lights_on);
    press(this.strobe, s.lights_strobe);
    this.glow.set(s.lights_level);
    this.glow.root.classList.toggle("off", !s.lights_on);
  }

  private open(on: boolean) {
    this.pane.classList.toggle("open", on);
    this.play.hidden = this.adjust.hidden = on;
    this.log.hidden = !on;
    press(this.more, on);
    this.paintLog();
  }

  private paintLog() {
    if (this.log.hidden) return;
    const lines = (this.ctl?.logs ?? []).slice(-LOG_LINES);
    this.log.replaceChildren(...lines.map((l) => el("div", { className: l.level }, el("time", { textContent: `${clock(l.time * 1000).slice(0, -2)} ` }), l.text)));
  }

  protected paint() {
    const s = this.ctl?.state;
    if (!s) return;
    this.paintLog();
    this.presets.hidden = !this.pickerEl;
    if (this.pickerEl) {
      this.pickerEl.preset = presetName(s);
      if (this.pickerEl.library) this.cards.library = this.pickerEl.library.base;
    }
    this.cuts.hidden = this.cut.root.hidden = !this.cutPickerEl || !s.cuts;
    if (this.cutPickerEl) {
      this.cutPickerEl.preset = s.cut;
      if (this.cutPickerEl.library) this.cards.cuts = this.cutPickerEl.library.base;
      this.cut.set(s.cut_opacity);
    }
    const covers = !!(s.link || s.now.art);
    this.follow.hidden = !covers;
    this.nextArt.hidden = s.art_images <= 1 || (s.art_follow && !!s.now.art);
    this.web.hidden = s.web_layers <= 0;
    this.auto.hidden = s.switch_seconds <= 0;
    this.autopilot.hidden = !s.link && !s.autopilot;
    press(this.art, s.art);
    press(this.follow, s.art_follow);
    press(this.web, s.web);
    press(this.auto, s.auto_switch);
    press(this.autopilot, !!s.autopilot);
    paintLook(this.look, s);
    this.grade.set(s.art_grade);
    this.opacity.set(s.hud_opacity || 1);
    this.paintColors(s);
    this.effect.hidden = !s.art;
    this.effect.value = s.art_effect;
    this.paintSources(s);
    this.paintLights(s);
    MODES.forEach((m, i) => press(this.modes[i], s.mode === m));
    this.qr.hidden = this.ids.hidden = typeof s.qr !== "boolean";
    press(this.qr, !!s.qr);
    press(this.ids, s.id);
    this.dot.classList.toggle("on", this.ctl?.connected ?? true);
    this.host.textContent = s.host || (this.getAttribute("engine") ?? s.engine);
  }

  protected frame(t: Telemetry) {
    this.fps.textContent = `${t.fps.toFixed(0)} fps`;
  }

  private paintColors(s: Readonly<State>) {
    const key = s.palettes.map((p) => p.name).join();
    this.colors.hidden = !s.palettes.length;
    if (key !== this.palettes) {
      this.palettes = key;
      const pick = (name: string) => () => {
        this.send({ action: "art.palette", value: name });
        if (!this.ctl?.state.art_grade) this.send({ action: "art.grade", value: DEFAULT_GRADE });
      };
      const chips = s.palettes.map((p) => {
        const b = button("", p.name, pick(p.name));
        const dot = el("i");
        dot.style.setProperty("--swatch", [...p.colors.slice(1), p.colors[1]].join(", "));
        b.append(dot);
        return b;
      });
      this.colors.replaceChildren(button("Art", "Colors of the artwork", pick("")), ...chips);
    }
    const chosen = ["", ...s.palettes.map((p) => p.name)].indexOf(s.art_palette);
    [...this.colors.children].forEach((b, i) => press(b as HTMLElement, i === chosen && s.art_grade > 0));
  }

  private paintSources(s: Readonly<State>) {
    this.source.hidden = !s.audio_sources.length;
    const key = s.audio_sources.map((a) => `${a.id}=${a.name}`).join("|");
    if (key !== this.sources) {
      this.sources = key;
      this.source.replaceChildren(...s.audio_sources.map((a) => el("option", { value: a.id, textContent: a.name })));
    }
    this.source.value = s.audio_source;
  }
}

for (const [tag, ctor] of [
  ["v1z-join", Join],
  ["v1z-strip", Strip],
  ["v1z-panel", Panel],
] as const)
  if (!customElements.get(tag)) customElements.define(tag, ctor);

declare global {
  interface HTMLElementTagNameMap {
    "v1z-join": Join;
    "v1z-strip": Strip;
    "v1z-panel": Panel;
  }
}
