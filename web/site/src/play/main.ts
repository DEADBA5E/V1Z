import "@fontsource-variable/inter";
import "./play.css";
import { CUT_NAMES, CutLayer, cutLibrary, cutTitle, DEFAULT_CUT_OPACITY, DEFAULT_GRADE, EMPTY, type Hud, HudMode, Level, type Library, LocalController, type PresetPicker, type State, folderOf, nameOf, reduce } from "@v1z/ui";
import { type Art, asPng, isImage, Playlist, thumbnail } from "./art";
import { AudioInput, CHOOSE_FILES, FILE_SOURCE, TAB_SOURCE } from "./audio";
import { type Bands, type Layer, parseLayers, Stack, type Stats } from "./layers";
import { DEFAULT_LINK, Link, linkUrl, type Playing } from "./link";
import { Renderer, supported } from "./renderer";
import { loadPlayable } from "../playable";
import { Remote } from "./remote";
import { Rings } from "./rings";

const IDLE_MS = 3000;
const LINK_KEY = "v1z-link";
const LINK_HELP_MS = 12_000;
const MODES = ["full", "compact", "hidden"] as const;
type Mode = (typeof MODES)[number];
const NOW_MS = 4000;
const DEAL_TRIES = 5;
const SWIPE_PX = 50;
const SWITCH_SECONDS = 30;
const TICK_MS = 1000;
const CUT_PIXELS = 1920;

const $ = <T extends HTMLElement = HTMLElement>(sel: string) => document.querySelector<T>(sel)!;
const play = $("[data-slot=play]");
const screen = $("[data-slot=screen]");
const statusLine = $("[data-slot=status]");
const now = $("[data-slot=now]");
const hud = $<Hud>("[data-slot=hud]");
const mini = $<Hud>("[data-slot=mini]");
const picker = $<PresetPicker>("[data-slot=picker]");
const cutPicker = $<PresetPicker>("[data-slot=cut-picker]");
const scope = document.querySelector("v1z-scope")!;
const playing = document.querySelector("v1z-now")!;
const wave = document.querySelector("v1z-wave")!;
const files = $<HTMLInputElement>("[data-slot=files]");
const images = $<HTMLInputElement>("[data-slot=images]");
const pair = $("[data-slot=pair]");
const join = document.querySelector("v1z-join")!;
const pairStatus = $("[data-slot=pair-status]");
const stacked = matchMedia("(max-width: 720px) and (orientation: portrait), (min-width: 900px)");

const setStatus = (s: string) => {
  statusLine.textContent = s;
  statusLine.hidden = !s;
};

const saved = {
  get link() {
    try {
      return localStorage.getItem(LINK_KEY) ?? "";
    } catch {
      return "";
    }
  },
  set link(address: string) {
    try {
      if (address) localStorage.setItem(LINK_KEY, address);
      else localStorage.removeItem(LINK_KEY);
    } catch (e) {
      console.warn(`link: ${e}`);
    }
  },
};

const activated = () => (navigator as Navigator & { userActivation?: { hasBeenActive: boolean } }).userActivation?.hasBeenActive ?? true;

const fromHash = () => {
  try {
    return decodeURIComponent(location.hash.slice(1));
  } catch {
    return "";
  }
};

function wake() {
  play.classList.remove("is-idle");
  clearTimeout(wake.timer);
  wake.timer = setTimeout(() => play.classList.add("is-idle"), IDLE_MS);
}
wake.timer = 0 as ReturnType<typeof setTimeout> | number;

function announce(preset: string) {
  $("[data-slot=now-folder]").textContent = folderOf(preset);
  $("[data-slot=now-name]").textContent = nameOf(preset);
  now.classList.add("is-shown");
  clearTimeout(announce.timer);
  announce.timer = setTimeout(() => now.classList.remove("is-shown"), NOW_MS);
}
announce.timer = 0 as ReturnType<typeof setTimeout> | number;

const mode = () => play.dataset.mode as Mode;
let modeChanged = (_: Mode) => {};

function setMode(next: Mode) {
  if (next === mode()) return;
  play.dataset.mode = next;
  modeChanged(next);
  const full = next === "full";
  if (full && document.fullscreenElement) void document.exitFullscreen().catch(() => {});
  if (!full && !document.fullscreenElement && play.requestFullscreen) void play.requestFullscreen({ navigationUI: "hide" }).catch(() => {});
  wake();
}

const dials = ({ art, art_image, art_opacity, art_warp, auto_switch, autopilot, viz_opacity }: Readonly<State>) => JSON.stringify({ art: art && !!art_image, art_opacity, art_warp, auto_switch, autopilot, viz_opacity });

function layers(stack: Stack) {
  const optional = stack.layers.filter((l) => !l.source);
  const visible = () => optional.some((l) => stack.placement(l.id).visible);
  const set = (on: boolean) => {
    for (const l of optional) stack.set(l.id, { visible: on });
  };
  return { count: optional.length, set, visible };
}

declare global {
  interface Window {
    __play?: { adapter: string; feed: (bands: Partial<Bands>) => void; preset: () => string; ready: boolean; stack: Stack; stats: Stats };
  }
}

async function start() {
  const query = new URLSearchParams(location.search);
  document.documentElement.classList.toggle("is-embed", query.has("embed"));
  const unsupported = supported();
  if (unsupported) {
    setStatus(unsupported);
    return;
  }
  const specs = parseLayers(query.get("layers"), [{ id: "milkdrop" }, { blend: "screen", id: "rings", opacity: 0.8, visible: false }]);
  const library = specs.some((s) => s.id === "milkdrop") ? loadPlayable(query.has("all")) : undefined;
  const make: Record<string, () => Layer> = {
    milkdrop: () => new Renderer(library!, setStatus),
    rings: () => new Rings(),
  };
  const stack = new Stack(screen);
  const api = { adapter: "", feed: (bands: Partial<Bands>) => stack.feed(bands), preset: () => "", ready: false, stack, stats: stack.stats };
  window.__play = api;
  for (const spec of specs) {
    const create = make[spec.id];
    if (!create) {
      console.warn(`unknown layer ${spec.id}`);
      continue;
    }
    try {
      await stack.add(create(), spec);
    } catch (e) {
      if (spec.id === "milkdrop") throw e;
      console.warn(`layer ${spec.id}: ${e}`);
    }
  }
  stack.start();
  setStatus("");
  const renderer = stack.layers.find((l): l is Renderer => l instanceof Renderer);
  if (renderer && library) {
    api.preset = () => renderer.preset;
    const { lib, every } = await library;
    wire(lib, new Set(every), renderer, layers(stack), query);
  } else {
    hud.hidden = true;
    mini.hidden = true;
  }
  const info = (await navigator.gpu.requestAdapter())?.info;
  api.adapter = info ? [info.vendor, info.architecture, info.description].filter(Boolean).join(" ") : "";
  api.ready = true;
}

function wire(lib: Library, known: Set<string>, renderer: Renderer, web: ReturnType<typeof layers>, query: URLSearchParams) {
  const leafIndex = new Map(lib.leaves.map((f, i) => [f.path, i]));
  picker.library = lib;
  cutPicker.library = cutLibrary();
  const switchSeconds = Number(query.get("switch")) || SWITCH_SECONDS;
  const rules = renderer.rules(CUT_NAMES, switchSeconds);
  const audio = new AudioInput();
  const link = new Link(rules);
  const playlist = new Playlist();
  let cover: { image?: Blob; url: string; thumb: string } = { url: "", thumb: "" };
  let wanted = "";
  const opened = fromHash();

  const fail = (e: unknown) => {
    const message = e instanceof DOMException && e.name === "NotAllowedError" ? "Audio access was blocked. Allow it in the browser's site settings to use this source." : e instanceof Error ? e.message : String(e);
    controller.log("audio", Level.Warn, message);
    setStatus(message);
    setTimeout(() => setStatus(""), NOW_MS);
    controller.update({});
  };
  const chooseAudio = (id: string) => {
    if (id === CHOOSE_FILES || (id === FILE_SOURCE && !audio.hasFiles)) return files.click();
    audio.select(id).catch(fail);
  };

  const controller = new LocalController(
    {
      art: playlist.items.length > 0,
      art_follow: true,
      art_grade: DEFAULT_GRADE,
      art_image: playlist.current.label,
      art_images: playlist.items.length,
      art_warp: 0.8,
      audio: audio.label,
      audio_source: audio.source,
      audio_sources: audio.sources,
      auto_switch: true,
      engine: "MilkDrop 2.25c · WebGPU",
      mode: mode() as HudMode,
      output: renderer.output,
      palettes: renderer.palettes(),
      presets: lib.presets.length,
      switch_seconds: switchSeconds,
      cut_opacity: DEFAULT_CUT_OPACITY,
      cuts: CUT_NAMES.length,
      web: web.visible(),
      web_layers: web.count,
    },
    (action, c) => {
      const run: Record<string, () => unknown> = {
        "preset.prev": () => step(-1),
        "preset.next": () => step(1),
        "preset.random": random,
        "preset.load": () => {
          void go(action.value as string);
          if (matchMedia("(max-width: 720px)").matches) picker.close();
        },
        "preset.auto": () => {
          rules.set_auto_switch(action.value as boolean);
          rules.switched();
          c.update({ auto_switch: action.value as boolean });
        },
        autopilot: () => {
          const on = action.value as boolean;
          const { auto_switch } = c.state;
          c.update({ ...JSON.parse(rules.set_autopilot(on, dials(c.state))), art: c.state.art });
          renderer.look(c.state);
          if (on) nextCut();
          else c.update({ cut: "" });
          if (c.state.auto_switch !== auto_switch) c.send({ action: "preset.auto", value: c.state.auto_switch });
        },
        "cut.load": () => {
          const cut = action.value as string;
          if (cut && !rules.pick_cut(cut)) return;
          c.update({ cut, cut_opacity: c.state.cut_opacity || DEFAULT_CUT_OPACITY });
          if (cut) announce(`Cuts/${cutTitle(cut)}`);
          if (matchMedia("(max-width: 720px)").matches) cutPicker.close();
        },
        "cut.skip": () => {
          rules.retire_cut(action.value as string);
          if (c.state.cut === action.value) c.update({ cut: "" });
        },
        "audio.source": () => chooseAudio(action.value as string),
        "hud.mode": () => MODES.includes(action.value as Mode) && setMode(action.value as Mode),
        "art.next": () => {
          playlist.next();
          c.update({ art_follow: false });
          showArt();
        },
      };
      if (run[action.action]) return void run[action.action]();
      const patch = reduce(c.state, action);
      if (!patch) return;
      c.update(patch);
      renderer.look(c.state);
      if (action.action === "art.palette") recolor();
      web.set(c.state.web);
      hud.style.opacity = c.state.hud_opacity > 0 && c.state.hud_opacity < 1 ? String(c.state.hud_opacity) : "";
      if (action.action === "art.enabled" || action.action === "art.follow") showArt();
    },
  );

  let tagged: { data?: Uint8Array; image?: Blob } = {};
  const filePlaying = (): Playing | undefined => {
    const t = audio.track;
    if (!t) return undefined;
    if (tagged.data !== t.picture?.data) tagged = t.picture ? { data: t.picture.data, image: new Blob([t.picture.data as BlobPart], { type: t.picture.mime }) } : {};
    return { id: t.file, now: { ...EMPTY.now, title: t.title, artist: t.artist, album: t.album }, cover: tagged.image, settled: t.tagged };
  };
  const track = () => link.playing ?? filePlaying();
  const trackArt = (t = track()): Art | undefined => {
    const image = t?.cover;
    if (!image) return undefined;
    return { name: `track:${t.id}:${image.size}`, passing: true, label: [t.now.title, t.now.artist].filter(Boolean).join(" · "), bytes: () => asPng(image) };
  };
  const recolor = () => controller.update({ colors: renderer.accents() });
  const showArt = () => {
    if (controller.state.art_follow && track()?.settled === false) return;
    const art = (controller.state.art_follow && trackArt()) || playlist.current;
    if (art.label !== controller.state.art_image) controller.update({ art_image: art.label });
    if (!controller.state.art) return;
    wanted = art.name;
    (art.passing ? renderer.present(art.name, art.bytes) : renderer.show(art.name, art.bytes)).then(recolor).catch((e) => {
      if (wanted !== art.name) return;
      if (art === playlist.current) return fail(e);
      console.warn(`art: ${art.label}: ${e}`);
      controller.update({ art_image: playlist.current.label });
      renderer.show(playlist.current.name, playlist.current.bytes).then(recolor).catch(fail);
    });
  };
  const addImages = (picked: File[]) => {
    const added = playlist.add(picked);
    if (!added) return;
    controller.update({ art: true, art_follow: false, art_images: playlist.items.length });
    renderer.look(controller.state);
    showArt();
  };
  const nowPlaying = () => {
    const t = track();
    if (cover.image !== t?.cover) {
      URL.revokeObjectURL(cover.url);
      cover = { image: t?.cover, url: t?.cover ? URL.createObjectURL(t.cover) : "", thumb: "" };
      const shown = cover;
      if (shown.image)
        void thumbnail(shown.image).then((thumb) => {
          shown.thumb = thumb;
          if (cover === shown) controller.update({});
        });
    }
    return t ? { ...t.now, art: cover.url } : EMPTY.now;
  };
  let trackShown = "";
  link.onChange = () => {
    controller.update({ ...link.state, now: nowPlaying() });
    const t = track();
    const next = t ? `${t.id} ${t.settled}` : "";
    if (next === trackShown) return;
    trackShown = next;
    if (t && known.has(opened)) rules.joined(t.id);
    showArt();
  };
  link.onCue = (cue) => {
    if (!controller.state.autopilot) return;
    controller.log("autopilot", Level.Info, `cue ${cue}`);
    controller.update({ ...JSON.parse(rules.mix(dials(controller.state))), art: controller.state.art });
    renderer.look(controller.state);
    if (controller.state.auto_switch) void random();
  };
  link.onLost = (base, connected) => {
    const { host } = new URL(base);
    const message = connected ? `Lost L1NK at ${host}. Reconnecting…` : `Can't reach L1NK at ${host}. Start it with "l1nk serve -watch :8791", and allow local network access if the browser asks.`;
    controller.log("link", Level.Warn, message);
    setStatus(message);
    setTimeout(() => statusLine.textContent === message && setStatus(""), LINK_HELP_MS);
  };
  const linkButton = $("[data-action=link]");
  const follow = (address: string) => {
    if (address) link.start(address);
    else link.stop();
    linkButton.setAttribute("aria-pressed", String(link.active));
  };
  const toggleLink = () => {
    const address = link.active ? "" : home || DEFAULT_LINK;
    saved.link = home ? "" : address;
    follow(address);
  };
  let home = "";
  const findLink = async () => {
    const asked = query.get("link");
    if (asked) {
      home = linkUrl(asked);
      return follow(home);
    }
    if (await Link.servedHere()) home = location.origin;
    if (!link.active && (home || saved.link)) follow(home || saved.link);
  };
  modeChanged = (m) => controller.update({ mode: m as HudMode });
  const remote = new Remote(controller, (s) => ({ ...s, now: { ...s.now, art: cover.thumb }, audio_sources: s.audio_sources.filter((a) => a.id === s.audio_source || (activated() && a.id !== CHOOSE_FILES && a.id !== TAB_SOURCE && (a.id !== FILE_SOURCE || audio.hasFiles))) }));
  for (const type of ["click", "keydown"]) addEventListener(type, () => setTimeout(() => controller.update({})), { once: true });
  const paintPair = () => {
    join.hidden = !remote.qr;
    if (remote.qr) join.setAttribute("qr", remote.qr);
    const n = remote.remotes;
    pairStatus.textContent = !remote.qr ? "Opening a room…" : n ? `${n} phone${n > 1 ? "s" : ""} connected.` : "Scan with your phone's camera to control this screen.";
  };
  remote.onChange = paintPair;
  if (Remote.saved) remote.start();
  const togglePair = (open = pair.hidden) => {
    pair.hidden = !open;
    if (open) {
      remote.start();
      paintPair();
    }
  };
  join.controller = controller;
  hud.controller = controller;
  mini.controller = controller;
  scope.controller = controller;
  playing.controller = controller;
  wave.controller = controller;
  renderer.audio = (n) => audio.window(n);
  renderer.onFrame = (t) => controller.publish(t);
  new CutLayer(controller, {
    fps: 60,
    place: (canvas) => screen.append(canvas),
    report: (text) => controller.log("cuts", Level.Warn, text),
    size: (detail) => {
      const scale = Math.min(devicePixelRatio || 1, (CUT_PIXELS * detail) / Math.max(screen.clientWidth, screen.clientHeight, 1));
      return [Math.max(1, Math.round(screen.clientWidth * scale)), Math.max(1, Math.round(screen.clientHeight * scale))];
    },
  });
  audio.onChange = () => {
    controller.update({ audio: audio.label, audio_source: audio.source, audio_sources: audio.sources, now: nowPlaying() });
    showArt();
  };
  images.addEventListener("change", () => {
    const picked = [...(images.files ?? [])];
    images.value = "";
    addImages(picked);
  });
  files.addEventListener("change", () => {
    const picked = [...(files.files ?? [])];
    files.value = "";
    if (picked.length) audio.play(picked).catch(fail);
    else controller.update({});
  });
  files.addEventListener("cancel", () => controller.update({}));
  audio.onError = fail;
  addEventListener("dragover", (e) => {
    if (e.dataTransfer?.types.includes("Files")) e.preventDefault();
  });
  addEventListener("drop", (e) => {
    const dropped = [...(e.dataTransfer?.files ?? [])];
    if (!dropped.length) return;
    e.preventDefault();
    addImages(dropped.filter(isImage));
    const sounds = dropped.filter((f) => !isImage(f));
    if (sounds.length) audio.play(sounds).catch(fail);
  });
  setInterval(() => {
    const before = rules.on_track();
    if (rules.switch_due(track()?.id)) {
      rules.switched();
      void random();
    }
    if (rules.on_track() !== before) controller.update({ switch_on_track: rules.on_track() });
  }, TICK_MS);
  const shape = () => (hud.shape = stacked.matches ? "dock" : "float");
  stacked.addEventListener("change", shape);
  shape();

  const go = async (preset: string) => {
    if (!known.has(preset) || !(await renderer.load(preset))) return false;
    rules.switched();
    controller.update({ preset });
    if (controller.state.autopilot) nextCut();
    announce(preset);
    history.replaceState(null, "", `#${preset.split("/").map(encodeURIComponent).join("/")}`);
    return true;
  };
  const nextCut = () => {
    const cut = rules.deal_cut(controller.state.cut);
    if (cut) controller.update({ cut });
  };
  const random = async () => {
    for (let tries = 0; tries < DEAL_TRIES; tries++) {
      const scene = renderer.deal();
      if (!scene || (await go(scene))) return;
    }
  };
  const step = (by: number) => {
    const current = renderer.preset;
    if (!current) return random();
    const folder = lib.folders.get(folderOf(current));
    if (!folder?.presets.includes(current)) return random();
    const i = folder.presets.indexOf(current);
    return go(folder.presets[(i + by + folder.presets.length) % folder.presets.length]);
  };
  const jump = (by: number) => {
    const at = leafIndex.get(folderOf(renderer.preset)) ?? -1;
    const next = lib.leaves[(at + by + lib.leaves.length) % lib.leaves.length];
    return go(next.presets[0]);
  };
  const fullscreen = () => setMode(mode() === "full" ? "compact" : "full");
  const cycle = () => setMode(MODES[(MODES.indexOf(mode()) + 1) % MODES.length]);
  addEventListener("fullscreenchange", () => {
    if (!document.fullscreenElement && mode() !== "full") setMode("full");
  });

  renderer.changing = () => controller.state.auto_switch || controller.state.autopilot;
  renderer.onOver = () => void random();
  renderer.onSize = (output) => controller.update({ output });
  renderer.onError = (preset, message, compile) => {
    console.warn(`${preset}: ${message}`);
    if (compile) picker.markBroken(preset);
    setStatus(compile ? `This preset didn't compile: ${nameOf(preset)}` : `Couldn't load ${nameOf(preset)}. Try again in a moment.`);
    setTimeout(() => setStatus(""), NOW_MS);
  };

  const actions: Record<string, () => unknown> = {
    images: () => images.click(),
    link: toggleLink,
    remote: () => togglePair(),
    compact: () => setMode("compact"),
    full: () => setMode("full"),
  };
  pair.addEventListener("click", (e) => {
    if ((e.target as HTMLElement).closest("[data-action=pair-close]")) togglePair(false);
  });
  for (const slot of ["hud", "mini"]) {
    $(`[data-slot=${slot}]`).addEventListener("click", (e) => {
      const action = (e.target as HTMLElement).closest<HTMLElement>("[data-action]")?.dataset.action;
      if (action) void actions[action]?.();
    });
  }

  addEventListener("keydown", (e) => {
    if (e.metaKey || e.ctrlKey || e.altKey) return;
    const target = e.composedPath()[0];
    const typing = target instanceof HTMLInputElement || target instanceof HTMLSelectElement;
    if (e.key === "Escape") {
      if (!pair.hidden) togglePair(false);
      else if (picker.isOpen) picker.close();
      else cutPicker.close();
      return;
    }
    if (typing) return;
    const keys: Record<string, () => unknown> = {
      ArrowLeft: () => step(-1),
      ArrowRight: () => step(1),
      ArrowUp: () => jump(-1),
      ArrowDown: () => jump(1),
      " ": random,
      p: () => picker.toggle(),
      c: () => cutPicker.toggle(),
      v: () => controller.send({ action: "cut.load", value: rules.deal_cut(controller.state.cut) ?? "" }),
      f: fullscreen,
      h: cycle,
      l: () => controller.send({ action: "web.enabled", value: !controller.state.web }),
      a: () => controller.send({ action: "preset.auto", value: !controller.state.auto_switch }),
      n: () => audio.next(1),
      d: toggleLink,
      r: () => togglePair(),
      "/": () => picker.open(true),
    };
    const run = keys[e.key];
    if (!run) return;
    e.preventDefault();
    void run();
  });

  let down: { idle: boolean; x: number; y: number; id: number } | undefined;
  screen.addEventListener("pointerdown", (e) => {
    down = { idle: play.classList.contains("is-idle"), x: e.clientX, y: e.clientY, id: e.pointerId };
  });
  screen.addEventListener("pointerup", (e) => {
    if (!down || down.id !== e.pointerId) return;
    const dx = e.clientX - down.x;
    const dy = e.clientY - down.y;
    const idle = down.idle;
    down = undefined;
    if (Math.abs(dx) > SWIPE_PX && Math.abs(dx) > Math.abs(dy)) void step(dx < 0 ? 1 : -1);
    else if (-dy > SWIPE_PX) picker.open();
    else if (picker.isOpen) picker.close();
    else if (cutPicker.isOpen) cutPicker.close();
    else if (mode() === "hidden") setMode("compact");
    else if (e.pointerType !== "mouse") {
      wake();
      if (!idle) play.classList.add("is-idle");
    }
  });
  screen.addEventListener("dblclick", fullscreen);
  for (const type of ["pointermove", "keydown"]) addEventListener(type, wake, { passive: true });
  addEventListener("hashchange", () => void go(fromHash()));
  wake();

  findLink().catch(fail);
  renderer.look(controller.state);
  recolor();
  showArt();
  void (known.has(opened) ? go(opened) : random());
}


start().catch((e) => {
  console.error(e);
  setStatus(`Couldn't start the visuals: ${e instanceof Error ? e.message : e}`);
});
