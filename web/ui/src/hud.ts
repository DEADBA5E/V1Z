import { type Controller, DEFAULT_GRADE, EFFECTS } from "./controller";
import { cutTitle } from "./cuts/catalog";
import type { ArtEffect, State } from "./gen/protocol";
import { el, icon, sheet } from "./dom";
import { folderOf, nameOf } from "./library";
import type { PresetPicker } from "./picker";

export const SHAPES = ["card", "float", "dock", "remote", "mini"] as const;
export type Shape = (typeof SHAPES)[number];

export const ICONS = {
  prev: "M15 5 8 12l7 7",
  next: "m9 5 7 7-7 7",
  random: "M4 7h3c5 0 5 10 10 10h3M4 17h3c2 0 3-1.5 4-3.5M13 9.5c1-2 2-2.5 4-2.5h3M18 4l3 3-3 3M18 14l3 3-3 3",
  tune: "M4 7h10M18 7h2M4 17h4M12 17h8M14 4v6M8 14v6",
};

const FADERS = [
  { key: "viz_opacity", label: "Presets", action: "viz.opacity", of: "presets" },
  { key: "cut_opacity", label: "Cuts", action: "cut.opacity", of: "cuts" },
  { key: "art_opacity", label: "Art", action: "art.opacity", of: "art" },
  { key: "art_warp", label: "Warp", action: "art.warp", of: "art" },
] as const;

export const TEST_PULSE = "test pulse";
export const PULSE_SOURCE = "pulse";

export const EFFECT_LABELS: Record<ArtEffect, string> = { none: "None", vinyl: "Vinyl", vhs: "VHS", bounce: "Bounce", pixel: "Pixel", ascii: "ASCII" };

const css = sheet(`
:host {
  --fg: var(--v1z-fg, #eef1f7);
  --dim: var(--v1z-dim, #9aa3b8);
  --line: var(--v1z-line, rgb(255 255 255 / 0.12));
  --glass: var(--v1z-glass, rgb(12 14 21 / 0.72));
  --accent: var(--v1z-accent, #3de0ff);
  --ease: var(--v1z-ease, cubic-bezier(0.2, 0.7, 0.2, 1));
  display: block;
  color: var(--fg);
  font-family: var(--v1z-font, inherit);
  font-size: var(--v1z-size, 15px);
  line-height: 1.4;
  -webkit-tap-highlight-color: transparent;
}
:host([hidden]) { display: none; }
* { box-sizing: border-box; }
button, input { font: inherit; color: inherit; }
button { cursor: pointer; }
svg { width: 22px; height: 22px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
[hidden] { display: none !important; }

.hud { display: flex; flex-direction: column; gap: 0.9em; }
.glass {
  border: 1px solid var(--line);
  background: var(--glass);
  backdrop-filter: blur(18px) saturate(1.4);
  -webkit-backdrop-filter: blur(18px) saturate(1.4);
}
.head { display: flex; flex-wrap: wrap; align-items: center; gap: 0.6em; min-width: 0; }
.now { flex: 1 1 100%; }
.head ::slotted(*) { flex: none; }
.now { display: grid; min-width: 0; gap: 0.1em; }
.now small { color: var(--dim); font-size: 0.78em; letter-spacing: 0.04em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.now small:empty { display: none; }
.now b { font-weight: 600; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

.transport { display: flex; gap: 0.25em; padding: 0.3em; border-radius: 999px; }
.transport button, .transport ::slotted(button) {
  display: grid; place-items: center; min-width: 2.75em; height: 2.75em; padding: 0;
  border: 0; border-radius: 999px; background: transparent;
}
.transport .label { padding: 0 1.1em; font-weight: 600; }
.browsers { display: contents; }
.transport button:hover, .transport button:focus-visible, .transport button[aria-expanded="true"] { background: rgb(255 255 255 / 0.1); outline: none; }

.tune { display: grid; gap: 0.7em; }
.fader { display: grid; grid-template-columns: 3.2em 1fr 2.4em; align-items: center; gap: 0.6em; }
.fader span { color: var(--dim); font-size: 0.85em; }
.fader output { color: var(--dim); font-size: 0.8em; text-align: right; font-variant-numeric: tabular-nums; }
input[type=range] {
  width: 100%; height: 1.75em; margin: 0; background: transparent; appearance: none; -webkit-appearance: none; touch-action: none; cursor: pointer;
}
input[type=range]::-webkit-slider-runnable-track { height: 0.35em; border-radius: 1em; background: linear-gradient(90deg, var(--accent) var(--pct, 50%), rgb(255 255 255 / 0.14) var(--pct, 50%)); }
input[type=range]::-moz-range-track { height: 0.35em; border-radius: 1em; background: rgb(255 255 255 / 0.14); }
input[type=range]::-moz-range-progress { height: 0.35em; border-radius: 1em; background: var(--accent); }
input[type=range]::-webkit-slider-thumb { -webkit-appearance: none; width: 1.1em; height: 1.1em; margin-top: -0.375em; border-radius: 50%; background: #fff; border: 0; box-shadow: 0 1px 6px rgb(0 0 0 / 0.4); }
input[type=range]::-moz-range-thumb { width: 1.1em; height: 1.1em; border-radius: 50%; background: #fff; border: 0; }

.palettes { display: grid; grid-template-columns: 3.2em 1fr; align-items: start; gap: 0.6em; }
.palettes > span { color: var(--dim); font-size: 0.85em; line-height: 2.6em; }
.chips { display: flex; flex-wrap: wrap; gap: 0.4em; }
.palettes button {
  display: grid; place-items: center; min-width: 2.25em; height: 2.25em; padding: 0 0.6em;
  border: 1px solid var(--line); border-radius: 999px; background: rgb(255 255 255 / 0.04); font-size: 0.8em; font-weight: 600;
}
.palettes button i { display: block; width: 1.2em; height: 1.2em; border-radius: 50%; background: conic-gradient(var(--swatch)); }
.palettes button.swatch { padding: 0; width: 2.25em; }
.palettes button[aria-checked="true"], .palettes button[aria-pressed="true"] { border-color: var(--accent); box-shadow: 0 0 0 1px var(--accent); }
.palettes select {
  min-width: 0; max-width: 100%; height: 2.25em; padding: 0 2em 0 0.9em; border: 1px solid var(--line); border-radius: 999px;
  background: rgb(255 255 255 / 0.04) url("data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='%239aa3b8' stroke-width='2'%3E%3Cpath d='m6 9 6 6 6-6'/%3E%3C/svg%3E") no-repeat right 0.6em center / 1em;
  font: inherit; font-size: 0.8em; font-weight: 600; color: inherit; appearance: none; -webkit-appearance: none; cursor: pointer; text-overflow: ellipsis;
}
.palettes select option { color: #000; }
.palettes .live { align-self: center; color: var(--dim); font-size: 0.75em; }
.palettes ::slotted(button) {
  display: grid; place-items: center; min-width: 2.25em; height: 2.25em; padding: 0 0.6em;
  border: 1px solid var(--line); border-radius: 999px; background: rgb(255 255 255 / 0.04); font-size: 0.8em; font-weight: 600;
}
.art-name { flex-basis: 100%; color: var(--dim); font-size: 0.75em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }

:host([shape=card]) .hud { width: 100%; padding: 1em; border-radius: 1.25em; gap: 0.75em; border: 1px solid var(--line); background: var(--glass); backdrop-filter: blur(var(--v1z-blur, 18px)) saturate(1.4); -webkit-backdrop-filter: blur(var(--v1z-blur, 18px)) saturate(1.4); }
:host([shape=card]) .transport { padding: 0; justify-content: space-between; }
:host([shape=card]) .transport, :host([shape=card]) .tune { border: 0; background: none; backdrop-filter: none; -webkit-backdrop-filter: none; }

:host([shape=float]) .hud { flex-direction: row; align-items: center; gap: 0.5em; position: relative; }
:host([shape=float]) .head { display: none; }
:host([shape=float]) .tune {
  position: absolute; bottom: calc(100% + 0.6em); right: 0; width: min(24.5em, calc(100vw - 2em));
  padding: 1em; border-radius: 1.25em;
  opacity: 0; translate: 0 0.5em; pointer-events: none; visibility: hidden;
  transition: opacity 0.25s var(--ease), translate 0.25s var(--ease), visibility 0s linear 0.25s;
}
:host([shape=float][tuning]) .tune { opacity: 1; translate: 0 0; pointer-events: auto; visibility: visible; transition: opacity 0.25s var(--ease), translate 0.25s var(--ease); }

:host([shape=dock]) .hud, :host([shape=remote]) .hud { gap: 1em; }
:host([shape=dock]) .transport, :host([shape=remote]) .transport { justify-content: space-between; border-radius: 1.25em; }
:host([shape=dock]) .transport button, :host([shape=remote]) .transport button, :host([shape=dock]) .transport ::slotted(button), :host([shape=remote]) .transport ::slotted(button) { flex: 1; min-width: 0; height: 3.25em; }
:host([shape=dock]) .transport .label, :host([shape=remote]) .transport .label { flex: none; padding: 0 0.5em; }
:host([shape=dock]) .transport.both, :host([shape=remote]) .transport.both { flex-wrap: wrap; }
:host([shape=dock]) .both .browsers, :host([shape=remote]) .both .browsers { display: flex; flex: 1 0 100%; gap: 0.4em; order: -1; }
:host([shape=dock]) .transport.both .label, :host([shape=remote]) .transport.both .label { flex: 1; height: 2.75em; border-radius: 1em; background: rgb(255 255 255 / 0.06); }
:host([shape=dock]) .transport.both .label:is(:hover, :focus-visible, [aria-expanded="true"]), :host([shape=remote]) .transport.both .label:is(:hover, :focus-visible, [aria-expanded="true"]) { background: rgb(255 255 255 / 0.16); }
:host([shape=dock]) .now b, :host([shape=remote]) .now b {
  font-size: 1.15em; line-height: 1.3; height: 2.6em;
  display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; white-space: normal; overflow-wrap: anywhere;
}
:host([shape=dock]) .tune-toggle, :host([shape=remote]) .tune-toggle, :host([shape=card]) .tune-toggle, :host([shape=mini]) .tune-toggle { display: none; }
:host([shape=remote]) .hud { padding: 1em; border-radius: 1.5em; border: 1px solid var(--line); background: var(--glass); backdrop-filter: blur(18px) saturate(1.4); -webkit-backdrop-filter: blur(18px) saturate(1.4); }
:host([shape=dock]) .tune, :host([shape=remote]) .tune { padding: 1em; border-radius: 1.25em; }
:host([shape=remote]) .tune { background: rgb(255 255 255 / 0.04); }

:host([shape=mini]) .head, :host([shape=mini]) .tune, :host([shape=mini]) [data-only=full] { display: none; }

@media (prefers-reduced-motion: reduce) { .tune { transition: none !important; } }
`);

export class Hud extends HTMLElement {
  static observedAttributes = ["shape", "picker", "cut-picker", "hide"];

  private ctl?: Controller;
  private off?: () => void;
  private pickerEl?: PresetPicker | null;
  private cutPickerEl?: PresetPicker | null;
  private lastGrade = DEFAULT_GRADE;
  private dragging?: HTMLInputElement;
  private folder = el("small");
  private name = el("b", {}, "—");
  private cutName = el("small");
  private head = el("header", { className: "head" }, el("slot", { name: "title" }), el("div", { className: "now" }, this.folder, this.name, this.cutName));
  private presets = el("button", { type: "button", className: "label", textContent: "Presets", title: "Presets (P)" });
  private cuts = el("button", { type: "button", className: "label", textContent: "Cuts", title: "Cuts (C)" });
  private browsers = el("div", { className: "browsers" }, this.presets, this.cuts);
  private tuneToggle = el("button", { type: "button", className: "tune-toggle", ariaLabel: "Look", title: "Look", innerHTML: icon(ICONS.tune) });
  private transport = el("nav", { className: "transport glass", ariaLabel: "Presets" });
  private faders = FADERS.map((f) => {
    const input = el("input", { type: "range", min: "0", max: "1", step: "0.01", ariaLabel: f.label });
    const out = el("output");
    const row = el("label", { className: "fader" }, el("span", {}, f.label), input, out);
    return { ...f, input, out, row };
  });
  private palettes = el("div", { className: "palettes", role: "radiogroup", ariaLabel: "Color" });
  private effects = el(
    "div",
    { className: "palettes", role: "radiogroup", ariaLabel: "Effect" },
    el("span", {}, "Effect"),
    el(
      "div",
      { className: "chips" },
      ...EFFECTS.map((fx) => {
        const b = el("button", { type: "button", role: "radio", textContent: EFFECT_LABELS[fx] });
        b.dataset.effect = fx;
        return b;
      }),
    ),
  );
  private artOn = el("button", { type: "button", title: "Show artwork" });
  private artNext = el("button", { type: "button", textContent: "Next", title: "Next artwork" });
  private follow = el("button", { type: "button", textContent: "Follow", title: "Show the cover of what's playing" });
  private artName = el("span", { className: "art-name" });
  private artwork = el(
    "div",
    { className: "palettes", role: "group", ariaLabel: "Artwork" },
    el("span", {}, "Artwork"),
    el("div", { className: "chips" }, this.artOn, this.artNext, this.follow, el("slot", { name: "art" }), this.artName),
  );
  private auto = el("button", { type: "button", title: "Switch presets on their own" });
  private autopilot = el("button", { type: "button", textContent: "Autopilot", title: "Change the preset and the look on the master deck's cue points" });
  private switching = el("div", { className: "palettes", role: "group", ariaLabel: "Switch" }, el("span", {}, "Switch"), el("div", { className: "chips" }, this.auto, this.autopilot));
  private source = el("select", { ariaLabel: "Audio source" });
  private live = el("span", { className: "live" });
  private audio = el("div", { className: "palettes" }, el("span", {}, "Audio"), el("div", { className: "chips" }, this.source, this.live));
  private sourcesKey = "";
  private web = el("button", { type: "button", title: "Web layers (L)" });
  private layers = el("div", { className: "palettes", role: "group", ariaLabel: "Layers" }, el("span", {}, "Layers"), el("div", { className: "chips" }, this.web));
  private tune = el("div", { className: "tune glass" }, this.artwork, ...this.faders.map((f) => f.row), this.palettes, this.effects, this.switching, this.audio, this.layers, el("slot", { name: "tune" }));
  private hud = el("div", { className: "hud" }, this.head, this.transport, this.tune);
  private paletteKey = "";

  constructor() {
    super();
    const root = this.attachShadow({ mode: "open" });
    root.adoptedStyleSheets = [css];
    const button = (key: keyof typeof ICONS, label: string, title: string, only = "") => {
      const b = el("button", { type: "button", ariaLabel: label, title, innerHTML: icon(ICONS[key]) });
      if (only) b.dataset.only = only;
      return b;
    };
    const prev = button("prev", "Previous preset", "Previous (←)");
    const random = button("random", "Random preset", "Random (Space)", "full");
    const next = button("next", "Next preset", "Next (→)");
    this.browsers.dataset.only = "full";
    this.transport.append(prev, this.browsers, random, next, el("slot", { name: "actions" }), this.tuneToggle);
    root.append(this.hud, el("slot"));
    prev.addEventListener("click", () => this.ctl?.send({ action: "preset.prev" }));
    next.addEventListener("click", () => this.ctl?.send({ action: "preset.next" }));
    random.addEventListener("click", () => this.ctl?.send({ action: "preset.random" }));
    this.presets.addEventListener("click", () => this.picker?.toggle());
    this.tuneToggle.addEventListener("click", () => this.toggleAttribute("tuning"));
    for (const f of this.faders) {
      f.input.addEventListener("pointerdown", () => (this.dragging = f.input));
      f.input.addEventListener("change", () => (this.dragging = undefined));
      f.input.addEventListener("input", () => {
        const v = Number(f.input.value);
        this.fill(f.input, f.out, v);
        this.ctl?.send({ action: f.action, value: v });
      });
    }
    this.palettes.addEventListener("click", (e) => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-palette]");
      if (b) this.choose(b.dataset.palette!);
    });
    this.effects.addEventListener("click", (e) => {
      const b = (e.target as HTMLElement).closest<HTMLButtonElement>("[data-effect]");
      if (b) this.ctl?.send({ action: "art.effect", value: b.dataset.effect as ArtEffect });
    });
    this.web.addEventListener("click", () => this.ctl?.send({ action: "web.enabled", value: !this.ctl.state.web }));
    this.cuts.addEventListener("click", () => this.cutPickerEl?.toggle());
    this.artOn.addEventListener("click", () => this.ctl?.send({ action: "art.enabled", value: !this.ctl.state.art }));
    this.artNext.addEventListener("click", () => this.ctl?.send({ action: "art.next" }));
    this.follow.addEventListener("click", () => this.ctl?.send({ action: "art.follow", value: !this.ctl.state.art_follow }));
    this.auto.addEventListener("click", () => this.ctl?.send({ action: "preset.auto", value: !this.ctl.state.auto_switch }));
    this.autopilot.addEventListener("click", () => this.ctl?.send({ action: "autopilot", value: !this.ctl.state.autopilot }));
    this.source.addEventListener("change", () => this.ctl?.send({ action: "audio.source", value: this.source.value }));
    this.addEventListener("keydown", (e) => {
      if (e.key === "Escape") this.removeAttribute("tuning");
    });
  }

  connectedCallback() {
    if (!this.hasAttribute("shape")) this.setAttribute("shape", "card");
    this.bindPicker();
    this.bindCutPicker();
    this.paint();
  }

  disconnectedCallback() {
    this.bindPicker(true);
    this.bindCutPicker(true);
  }

  attributeChangedCallback(name: string) {
    if (name === "picker") this.bindPicker();
    if (name === "cut-picker") this.bindCutPicker();
    if (name === "shape" && this.shape !== "float") this.removeAttribute("tuning");
    if (name === "hide") this.paint();
  }

  get shape(): Shape {
    const s = this.getAttribute("shape") as Shape;
    return SHAPES.includes(s) ? s : "card";
  }

  set shape(s: Shape) {
    this.setAttribute("shape", s);
  }

  set controller(c: Controller | undefined) {
    this.off?.();
    this.ctl = c;
    this.off = c?.subscribe(() => this.paint());
    this.paint();
  }

  get controller() {
    return this.ctl;
  }

  get picker(): PresetPicker | null | undefined {
    return this.pickerEl;
  }

  set picker(p: PresetPicker | null | undefined) {
    this.bindPicker(true);
    this.pickerEl = p;
    this.bindPicker();
  }

  private onPick = (e: Event) => this.ctl?.send({ action: "preset.load", value: (e as CustomEvent<string>).detail });
  private onToggle = () => {
    this.presets.setAttribute("aria-expanded", String(!!this.pickerEl?.isOpen));
    if (this.pickerEl?.isOpen) this.cutPickerEl?.close();
  };
  private onCutPick = (e: Event) => this.ctl?.send({ action: "cut.load", value: (e as CustomEvent<string>).detail });
  private onCutToggle = () => {
    this.cuts.setAttribute("aria-expanded", String(!!this.cutPickerEl?.isOpen));
    if (this.cutPickerEl?.isOpen) this.pickerEl?.close();
  };

  private bindCutPicker(unbind = false) {
    this.cutPickerEl?.removeEventListener("pick", this.onCutPick);
    this.cutPickerEl?.removeEventListener("toggle", this.onCutToggle);
    if (unbind) return;
    this.cutPickerEl = document.getElementById(this.getAttribute("cut-picker") ?? "") as PresetPicker | null;
    this.cutPickerEl?.addEventListener("pick", this.onCutPick);
    this.cutPickerEl?.addEventListener("toggle", this.onCutToggle);
    this.paint();
  }

  private bindPicker(unbind = false) {
    const id = this.getAttribute("picker");
    if (id && !unbind) this.pickerEl = document.getElementById(id) as PresetPicker | null;
    const p = this.pickerEl;
    if (!p) return this.paint();
    p.removeEventListener("pick", this.onPick);
    p.removeEventListener("toggle", this.onToggle);
    if (unbind) return;
    p.addEventListener("pick", this.onPick);
    p.addEventListener("toggle", this.onToggle);
    this.paint();
  }

  private hides(part: string) {
    return (this.getAttribute("hide") ?? "").split(/\s+/).includes(part);
  }

  private choose(name: string) {
    const s = this.ctl?.state;
    if (!s) return;
    if (name === "off") {
      if (s.art_grade > 0) this.lastGrade = s.art_grade;
      this.ctl!.send({ action: "art.grade", value: 0 });
      return;
    }
    const palette = name === "art" ? "" : name;
    if (palette !== s.art_palette) this.ctl!.send({ action: "art.palette", value: palette });
    if (s.art_grade <= 0.001) this.ctl!.send({ action: "art.grade", value: this.lastGrade });
  }

  private fill(input: HTMLInputElement, out: HTMLOutputElement, v: number) {
    input.style.setProperty("--pct", `${Math.round(v * 100)}%`);
    out.value = `${Math.round(v * 100)}`;
  }

  private paint() {
    const s = this.ctl?.state;
    this.presets.hidden = !this.pickerEl;
    this.cuts.hidden = !this.cutPickerEl;
    this.transport.classList.toggle("both", !!this.pickerEl && !!this.cutPickerEl);
    this.head.hidden = this.hides("now");
    this.transport.hidden = this.hides("transport");
    this.tune.hidden = this.hides("tune");
    this.tuneToggle.hidden = this.hides("tune");
    if (!s) return;
    const preset = s.preset.replace(/\.milk$/, "");
    this.folder.textContent = folderOf(preset);
    this.name.textContent = nameOf(preset) || "—";
    this.name.title = preset;
    if (this.pickerEl) this.pickerEl.preset = preset;
    this.cutName.textContent = s.cut && s.cut_opacity > 0 ? `Cut · ${cutTitle(s.cut)}` : "";
    if (this.cutPickerEl) this.cutPickerEl.preset = s.cut;
    for (const f of this.faders) {
      f.row.hidden = (f.of === "art" && !s.art) || (f.of === "cuts" && !this.cutPickerEl);
      const v = s[f.key];
      if (f.input !== this.dragging) {
        f.input.value = String(v);
        this.fill(f.input, f.out, v);
      }
    }
    if (s.art_grade > 0.001) this.lastGrade = s.art_grade;
    this.paintPalettes(s);
    this.effects.hidden = this.hides("effects") || !s.art;
    for (const b of this.effects.querySelectorAll<HTMLButtonElement>("[data-effect]")) b.setAttribute("aria-checked", String(b.dataset.effect === s.art_effect));
    this.paintArtwork(s);
    this.paintSwitch(s);
    this.paintAudio(s);
    this.layers.hidden = this.hides("layers") || s.web_layers <= 0;
    this.web.textContent = s.web_layers > 1 ? `Web · ${s.web_layers}` : "Web";
    this.web.setAttribute("aria-pressed", String(s.web));
  }

  private paintArtwork(s: Readonly<State>) {
    const covers = !!(s.link || s.now.art);
    this.artwork.hidden = this.hides("artwork") || (s.art_images <= 0 && !covers);
    this.artOn.textContent = s.art ? "On" : "Off";
    this.artOn.setAttribute("aria-pressed", String(s.art));
    this.artNext.hidden = s.art_images <= 1;
    this.follow.hidden = !covers;
    this.follow.setAttribute("aria-pressed", String(s.art_follow));
    this.artName.textContent = s.art_image;
    this.artName.title = s.art_image;
    this.artName.hidden = !s.art || !s.art_image;
  }

  private paintSwitch(s: Readonly<State>) {
    this.switching.hidden = this.hides("switch") || s.switch_seconds <= 0;
    this.auto.textContent = !s.auto_switch ? "Auto" : s.switch_on_track ? "Auto · each track" : `Auto · ${Math.round(s.switch_seconds)}s`;
    this.auto.setAttribute("aria-pressed", String(s.auto_switch));
    this.autopilot.hidden = !s.link && !s.autopilot;
    this.autopilot.setAttribute("aria-pressed", String(!!s.autopilot));
  }

  private paintAudio(s: Readonly<State>) {
    this.audio.hidden = this.hides("audio") || !s.audio_sources.length;
    const key = s.audio_sources.map((a) => `${a.id}=${a.name}`).join("|");
    if (key !== this.sourcesKey) {
      this.sourcesKey = key;
      this.source.replaceChildren(...s.audio_sources.map((a) => el("option", { value: a.id, textContent: a.name })));
    }
    if (this.source.value !== s.audio_source) this.source.value = s.audio_source;
    this.live.textContent = s.audio === TEST_PULSE && s.audio_source !== PULSE_SOURCE ? "no signal" : "";
  }

  private paintPalettes(s: Readonly<State>) {
    this.palettes.hidden = this.hides("palettes") || (!s.palettes.length && !s.art);
    const key = `${s.art}|${s.palettes.map((p) => p.name).join(",")}`;
    if (key !== this.paletteKey) {
      this.paletteKey = key;
      const chip = (name: string, label: string, colors?: string[]) => {
        const b = el("button", { type: "button", role: "radio", title: label, ariaLabel: label });
        b.dataset.palette = name;
        if (colors) {
          b.className = "swatch";
          const i = el("i");
          i.style.setProperty("--swatch", [...colors.slice(1), colors[1]].join(", "));
          b.append(i);
        } else b.textContent = label;
        return b;
      };
      this.palettes.replaceChildren(
        el("span", {}, "Color"),
        el("div", { className: "chips" }, chip("off", "Off"), ...(s.art ? [chip("art", "Art")] : []), ...s.palettes.map((p) => chip(p.name, p.name[0].toUpperCase() + p.name.slice(1), p.colors))),
      );
    }
    const on = s.art_grade <= 0.001 ? "off" : s.art_palette || "art";
    for (const b of this.palettes.querySelectorAll<HTMLButtonElement>("[data-palette]")) b.setAttribute("aria-checked", String(b.dataset.palette === on));
  }
}

if (!customElements.get("v1z-hud")) customElements.define("v1z-hud", Hud);

declare global {
  interface HTMLElementTagNameMap {
    "v1z-hud": Hud;
  }
}
