import { type Action, ArtEffect, type Palette, type State } from "./gen/protocol";

export type HudState = Pick<State, "art" | "art_effect" | "art_grade" | "art_opacity" | "art_palette" | "art_warp" | "palettes" | "preset" | "viz_opacity" | "web" | "web_layers">;

export interface Controller {
  readonly state: Readonly<HudState>;
  send(action: Action): void;
  subscribe(listener: () => void): () => void;
}

export const DEFAULT_GRADE = 0.72;

export const EFFECTS: readonly ArtEffect[] = Object.values(ArtEffect);

export function effectIndex(e: ArtEffect): number {
  return Math.max(0, EFFECTS.indexOf(e));
}

export const EMPTY: HudState = {
  art: false,
  art_effect: ArtEffect.None,
  art_grade: 0,
  art_opacity: 1,
  art_palette: "",
  art_warp: 0,
  palettes: [],
  preset: "",
  viz_opacity: 1,
  web: false,
  web_layers: 0,
};

export class LocalController implements Controller {
  private listeners = new Set<() => void>();
  private current: HudState;

  constructor(
    initial: Partial<HudState>,
    private apply: (action: Action, controller: LocalController) => void,
  ) {
    this.current = { ...EMPTY, ...initial };
  }

  get state(): Readonly<HudState> {
    return this.current;
  }

  send(action: Action) {
    this.apply(action, this);
  }

  update(patch: Partial<HudState>) {
    this.current = { ...this.current, ...patch };
    for (const l of this.listeners) l();
  }

  subscribe(listener: () => void) {
    this.listeners.add(listener);
    return () => void this.listeners.delete(listener);
  }
}

export function reduce(state: HudState, action: Action): Partial<HudState> | undefined {
  const unit = (v: number) => Math.min(1, Math.max(0, v));
  switch (action.action) {
    case "viz.opacity":
      return { viz_opacity: unit(action.value) };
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
