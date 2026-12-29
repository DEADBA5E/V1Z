import { type Action, ArtEffect, HudMode, type Level, LightsStatus, type LogLine, type Palette, type State, type Telemetry } from "./gen/protocol";

export type HudState = State;

export interface Controller {
  readonly state: Readonly<State>;
  readonly logs?: readonly LogLine[];
  readonly connected?: boolean;
  send(action: Action): void;
  subscribe(listener: () => void): () => void;
  telemetry?(listener: (t: Telemetry) => void): () => void;
}

export const DEFAULT_GRADE = 0.72;
export const MAX_LOGS = 500;

export const EFFECTS: readonly ArtEffect[] = Object.values(ArtEffect);

export function effectIndex(e: ArtEffect): number {
  return Math.max(0, EFFECTS.indexOf(e));
}

export const EMPTY: State = {
  mode: HudMode.Full,
  url: "",
  host: "",
  output: "",
  scene: "",
  engine: "",
  preset: "",
  presets: 0,
  auto_switch: false,
  switch_seconds: 0,
  switch_on_track: false,
  autopilot: false,
  audio: "",
  audio_source: "",
  audio_sources: [],
  art: false,
  art_image: "",
  art_images: 0,
  art_effect: ArtEffect.None,
  art_warp_source: "",
  viz_opacity: 1,
  art_opacity: 1,
  art_warp: 0,
  art_grade: 0,
  hud_opacity: 1,
  id: false,
  art_follow: false,
  art_palette: "",
  palettes: [],
  colors: [],
  web: false,
  web_layers: 0,
  cut: "",
  cut_opacity: 0,
  cuts: 0,
  link: "",
  decks: [],
  focus: 0,
  now: { player: 0, title: "", artist: "", album: "", key: "", bpm: 0, art: "" },
  waveform: { columns: "", cues: [], duration: 0 },
  playhead: { beat: 0, playing: false, position: 0, tempo: 1 },
  lights: LightsStatus.None,
  lights_on: false,
  lights_level: 0,
  lights_strobe: false,
};

export class Listeners<T extends unknown[] = []> {
  private set = new Set<(...args: T) => void>();

  add(f: (...args: T) => void) {
    this.set.add(f);
    return () => void this.set.delete(f);
  }

  emit(...args: T) {
    for (const f of this.set) f(...args);
  }
}

export class LocalController implements Controller {
  readonly connected = true;
  private changes = new Listeners();
  private frames = new Listeners<[Telemetry]>();
  private current: State;
  private lines: LogLine[] = [];
  private started = performance.now();

  constructor(
    initial: Partial<State>,
    private apply: (action: Action, controller: LocalController) => void,
  ) {
    this.current = { ...EMPTY, ...initial };
  }

  get state(): Readonly<State> {
    return this.current;
  }

  get logs(): readonly LogLine[] {
    return this.lines;
  }

  send(action: Action) {
    this.apply(action, this);
  }

  update(patch: Partial<State>) {
    this.current = { ...this.current, ...patch };
    this.changes.emit();
  }

  log(source: string, level: Level, text: string) {
    const line = { seq: (this.lines.at(-1)?.seq ?? -1) + 1, time: (performance.now() - this.started) / 1000, source, level, text };
    this.lines = [...this.lines.slice(-(MAX_LOGS - 1)), line];
    this.changes.emit();
  }

  publish(t: Telemetry) {
    this.frames.emit(t);
  }

  subscribe(listener: () => void) {
    return this.changes.add(listener);
  }

  telemetry(listener: (t: Telemetry) => void) {
    return this.frames.add(listener);
  }
}

export function overlay(base: Controller, local: () => Partial<State>): Controller & { refresh(): void } {
  const changes = new Listeners();
  base.subscribe(() => changes.emit());
  return {
    get state() {
      return { ...base.state, ...local() };
    },
    get logs() {
      return base.logs;
    },
    get connected() {
      return base.connected;
    },
    send: (a) => base.send(a),
    subscribe: (l) => changes.add(l),
    telemetry: base.telemetry && ((l) => base.telemetry!(l)),
    refresh: () => changes.emit(),
  };
}

export function reduce(state: HudState, action: Action): Partial<HudState> | undefined {
  const unit = (v: number) => Math.min(1, Math.max(0, v));
  switch (action.action) {
    case "viz.opacity":
      return { viz_opacity: unit(action.value) };
    case "cut.opacity":
      return { cut_opacity: unit(action.value) };
    case "art.opacity":
      return { art_opacity: unit(action.value) };
    case "art.warp":
      return { art_warp: unit(action.value) };
    case "art.grade":
      return { art_grade: unit(action.value) };
    case "art.palette":
      return !action.value || state.palettes.some((p) => p.name === action.value) ? { art_palette: action.value } : undefined;
    case "art.effect":
      return EFFECTS.includes(action.value) ? { art_effect: action.value } : undefined;
    case "web.enabled":
      return { web: action.value };
    case "art.enabled":
      return { art: action.value };
    case "art.follow":
      return { art_follow: action.value };
    case "preset.auto":
      return { auto_switch: action.value };
    case "hud.mode":
      return { mode: action.value };
    case "hud.qr":
      return { qr: action.value, id: state.id && !action.value };
    case "hud.id":
      return { id: action.value, qr: state.qr && !action.value };
    case "hud.opacity":
      return { hud_opacity: Math.min(1, Math.max(0.1, action.value)) };
    case "lights.enabled":
      return { lights_on: action.value };
    case "lights.level":
      return { lights_level: unit(action.value) };
    case "lights.strobe":
      return { lights_strobe: action.value };
    default:
      return undefined;
  }
}

export function parsePalettes(entries: readonly string[]): Palette[] {
  return entries.map((e) => {
    const [name, colors = ""] = e.split(":");
    return { name, colors: colors.split(",").filter(Boolean) };
  });
}
