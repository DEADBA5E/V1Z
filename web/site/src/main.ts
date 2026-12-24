import "@fontsource-variable/inter";
import "@fontsource-variable/unbounded";
import "./style.css";
import { ArtEffect, EFFECTS, effectIndex, type Hud, type HudState, LocalController, reduce } from "@v1z/ui";
import { type Cover, covers, png, url } from "./covers";
import { crowd } from "./crowd";
import { Groove } from "./groove";
import { palette } from "./palette";
import { LIBRARY, PRESETS } from "./presets";
import { type Levels, type Scene, Stage, supported } from "./stage";
import { pinning, steps } from "./steps";
import { THEMES, tagline } from "./tagline";

const BPM = 124;
const BEAT_MS = 60000 / BPM;
const BARS_PER_CHANGE = 4;
const SYNC_PRESETS = [PRESETS.luxxx, PRESETS.suksma, PRESETS.bitstorm, PRESETS.rovastar];
const HIT = 1.35;
const GRADE = 0.85;

const SCENES: Record<string, Scene> = {
  hero: { preset: PRESETS.palace, palette: "neon", look: { viz: 0.65, art: 1, warp: 0.1, grade: GRADE } },
  react: { preset: PRESETS.rovastar, look: { viz: 1 } },
  sync: { preset: SYNC_PRESETS[0], look: { viz: 1 } },
  artists: { preset: PRESETS.molten, cover: covers[0].name, look: { viz: 1, art: 0.95, warp: 1, grade: 0.85 } },
  control: { preset: PRESETS.squamous, cover: "ultraviolet", look: { viz: 1, art: 0.8, warp: 1, grade: 0.7 } },
  cta: { preset: PRESETS.suksma, look: { viz: 0.8 } },
};

const $ = <T extends HTMLElement = HTMLElement>(sel: string, root: ParentNode = document) => root.querySelector<T>(sel);
const $$ = <T extends HTMLElement = HTMLElement>(sel: string, root: ParentNode = document) => [...root.querySelectorAll<T>(sel)];

const coarse = matchMedia("(pointer: coarse)").matches;
const stage = new Stage(coarse ? [960, 540] : [1280, 720]);
const groove = new Groove();
const slots = $$("[data-scene]");
const ratios = new Map<HTMLElement, number>();
const urls = new Map<string, string>();
const palettes = new Map<string, string[]>();
const t0 = performance.now();
let step = -1;
let active: HTMLElement | undefined;
let lastChange = -1;
let theme = "neon";
let repaint = () => Promise.resolve();
const controllers = new Map<string, LocalController>();

const scene = () => active?.dataset.scene ?? "";
const presetName = (p: string) => p.replace(/\.milk$/, "");

function decorate() {
  for (const c of covers) {
    stage.cover(c.name, () => png(c));
    void url(c).then((u) => {
      urls.set(c.name, u);
      if (scene() === "artists" || !active) nowPlaying(covers.find((x) => x.name === SCENES.artists.cover)!);
    });
    void palette(c).then((colors) => {
      palettes.set(c.name, colors);
      if (SCENES.artists.cover === c.name) nowPlaying(c);
    });
  }
}

function nowPlaying(c: Cover) {
  const card = $("[data-slot=now-playing]");
  if (card) {
    const thumb = $<HTMLImageElement>("[data-slot=cover-thumb]", card);
    const u = urls.get(c.name);
    if (thumb && u) thumb.src = u;
    $("[data-slot=cover-title]", card)!.textContent = c.title;
    $("[data-slot=cover-artist]", card)!.textContent = c.artist;
  }
  const strip = $("[data-slot=palette]");
  const colors = palettes.get(c.name);
  if (strip && colors) strip.replaceChildren(...colors.map((col) => Object.assign(document.createElement("i"), { style: `background: ${col}` })));
}

function pick(): HTMLElement | undefined {
  let best: HTMLElement | undefined;
  let score = 0.15;
  for (const slot of slots) {
    const visual = slot.closest<HTMLElement>("[data-slot=steps-visual]");
    if (visual && pinning() && !visual.classList.contains("is-active")) continue;
    const r = ratios.get(slot) ?? 0;
    if (r > score) {
      best = slot;
      score = r;
    }
  }
  return best;
}

function retarget() {
  const slot = pick();
  if (!slot || slot === active) return;
  active = slot;
  stage.attach(slot);
  lastChange = -1;
  void stage.play(SCENES[scene()]);
  for (const s of slots) s.classList.toggle("is-current", s === slot);
  paintForms();
}

function hudState(name: string): Partial<HudState> {
  const s = SCENES[name];
  const look = { viz: 1, art: 0, warp: 0, grade: 0, effect: 0, ...s.look };
  return { art: true, art_effect: EFFECTS[look.effect] ?? ArtEffect.None, art_grade: look.grade, art_opacity: look.art, art_palette: s.palette ?? "", art_warp: look.warp, preset: presetName(s.preset), viz_opacity: look.viz };
}

function paintForms() {
  for (const [name, c] of controllers) c.update(hudState(name));
}

function update(name: string, look: Scene["look"], replay = false) {
  const s = SCENES[name];
  Object.assign(s.look, look);
  if (scene() !== name) return paintForms();
  if (replay) void stage.play(s);
  else {
    stage.set(look);
    stage.palette(s.palette ?? "");
  }
  paintForms();
}

function forms() {
  for (const hud of $$<Hud>("[data-slot=hud]")) {
    const name = hud.dataset.for!;
    const c = new LocalController(hudState(name), (action, c) => {
      const s = SCENES[name];
      const step = (by: number) => {
        const i = LIBRARY.indexOf(s.preset);
        s.preset = LIBRARY[(i + by + LIBRARY.length) % LIBRARY.length];
        update(name, {}, true);
      };
      if (action.action === "preset.next") return step(1);
      if (action.action === "preset.prev") return step(-1);
      if (action.action === "preset.random") return step(1 + Math.floor(Math.random() * (LIBRARY.length - 1)));
      const patch = reduce(c.state, action);
      if (!patch) return;
      c.update(patch);
      if (action.action === "art.palette") {
        s.palette = action.value;
        if (action.value in THEMES) theme = action.value;
      }
      update(name, { viz: c.state.viz_opacity, art: c.state.art_opacity, warp: c.state.art_warp, grade: c.state.art_grade, effect: effectIndex(c.state.art_effect) });
      if (name === "hero" && (action.action === "art.palette" || action.action === "art.grade")) void repaint();
    });
    controllers.set(name, c);
    hud.controller = c;
  }
}

function clock(now: number) {
  const beat = Math.floor((now - t0) / BEAT_MS);
  const bar = Math.floor(beat / 4);
  const change = Math.floor(bar / BARS_PER_CHANGE);
  for (const [i, dot] of $$(".beats i").entries()) dot.classList.toggle("on", i === beat % 4);
  const label = $("[data-slot=clock]");
  if (label) label.textContent = `Phrase ${(change % 8) + 1} · Bar ${(bar % BARS_PER_CHANGE) + 1}`;
  if (lastChange === -1) lastChange = change;
  if (change === lastChange) return;
  lastChange = change;
  if (scene() === "sync") {
    SCENES.sync.preset = SYNC_PRESETS[change % SYNC_PRESETS.length];
    void stage.play(SCENES.sync);
  }
  if (scene() === "artists") {
    const next = covers[change % covers.length];
    SCENES.artists.cover = next.name;
    void stage.play(SCENES.artists);
    nowPlaying(next);
  }
}

function meters() {
  const bars = $$("[data-meter]");
  const hits = $$("[data-hit]");
  stage.onFrame = (l: Levels) => {
    for (const b of bars) b.style.setProperty("--level", Math.min(1, l[b.dataset.meter as "bass"] / 2.2).toFixed(3));
    for (const h of hits) h.classList.toggle("on", l[h.dataset.hit as "bass"] > HIT);
    clock(performance.now());
  };
}

function sound() {
  const buttons = $$<HTMLButtonElement>("[data-slot=sound]");
  const paint = () => {
    for (const b of buttons) b.setAttribute("aria-pressed", String(groove.playing));
  };
  for (const b of buttons) {
    b.addEventListener("click", async () => {
      if (groove.playing) groove.stop();
      else await groove.start();
      paint();
    });
  }
  $("[data-slot=tour]")?.addEventListener("click", async () => {
    if (!groove.playing) await groove.start();
    paint();
  });
  stage.audio = () => groove.window(stage.windowSize());
}

function headline() {
  const slot = $("[data-scene=hero]");
  const heading = $(".hero h1");
  if (!slot || !heading) return;
  let timer = 0;
  const paint = async () => {
    const on = (SCENES.hero.look.grade ?? 0) > 0 ? theme : undefined;
    const fill = on ? THEMES[on].fill : [];
    for (const [i, k] of ["a", "b", "c"].entries()) heading.style.setProperty(`--theme-${k}`, fill[i] ?? "#fff");
    const t = await tagline(slot, heading, on);
    stage.cover(t.name, t.png);
    SCENES.hero.cover = t.name;
    if (scene() === "hero") void stage.play(SCENES.hero);
  };
  repaint = paint;
  new ResizeObserver(() => {
    clearTimeout(timer);
    timer = window.setTimeout(paint, 250);
  }).observe(slot);
  return paint();
}

function fallback(reason: string) {
  document.documentElement.classList.add("no-gpu");
  const status = $("[data-slot=hud-status]");
  if (status) status.textContent = reason;
}

async function main() {
  decorate();
  const strip = $("[data-slot=crowd]");
  if (strip) crowd(strip);
  forms();
  paintForms();
  meters();
  sound();
  const root = $("[data-slot=steps]");
  if (root)
    steps(root, (i) => {
      step = i;
      retarget();
    });
  if (!supported()) {
    fallback(matchMedia("(prefers-reduced-motion: reduce)").matches ? "Showing stills, since you prefer reduced motion." : "This browser can't run WebGPU, so these are stills.");
    return;
  }
  const io = new IntersectionObserver(
    (entries) => {
      for (const e of entries) ratios.set(e.target as HTMLElement, e.isIntersecting ? e.intersectionRatio : 0);
      retarget();
    },
    { threshold: [0, 0.15, 0.3, 0.5, 0.7, 0.9, 1] },
  );
  for (const s of slots) io.observe(s);
  addEventListener("scroll", () => step >= 0 && retarget(), { passive: true });
  try {
    await headline();
    await stage.start();
    const palettes = stage.palettes();
    for (const p of palettes) THEMES[p.name] ??= { glow: p.colors[0], fill: p.colors.slice(1) };
    for (const c of controllers.values()) c.update({ palettes });
    active = undefined;
    retarget();
  } catch (e) {
    console.error(e);
    fallback("Couldn't start WebGPU here, so these are stills.");
  }
}

void main();
