import type { CuePoint, Deck, Playhead, State } from "./gen/protocol";
import { cutTitle } from "./cuts/catalog";
import { CUTS, folderOf, LIBRARY, nameOf, thumbUrl } from "./library";

const COAST_MS = 1_000;

export function columnsOf(base64: string): Uint8Array {
  return Uint8Array.from(atob(base64), (c) => c.charCodeAt(0));
}

export function inkOn(color: string): string {
  const [r, g, b] = [1, 3, 5].map((i) => parseInt(color.slice(i, i + 2), 16));
  return 0.3 * r + 0.59 * g + 0.11 * b > 110 ? "#000" : "#fff";
}

export function positionAt(head: Readonly<Playhead>, elapsed: number): number {
  return head.position + (head.playing ? Math.min(Math.max(elapsed, 0), COAST_MS) * (head.tempo || 1) : 0);
}

export function nextCue(cues: readonly CuePoint[], head: Readonly<Playhead>): CuePoint | undefined {
  return cues.find((c) => (c.beat && head.beat ? c.beat > head.beat : c.time > head.position));
}

export const cueName = (c: Readonly<CuePoint>) => [c.hot, c.name].filter(Boolean).join(" · ") || "cue";

export function countdown(cues: readonly CuePoint[], head: Readonly<Playhead>): string {
  const cue = nextCue(cues, head);
  return cue?.beat && head.beat ? `−${cue.beat - head.beat}` : "";
}

export function clock(ms: number): string {
  const tenths = Math.floor(Math.max(ms, 0) / 100);
  return `${Math.floor(tenths / 600)}:${String(Math.floor(tenths / 10) % 60).padStart(2, "0")}.${tenths % 10}`;
}

export const coverUrl = (art: string) => (!art ? "" : /[:/]/.test(art) ? art : `/art/now/${art}`);

export interface Card {
  image: string;
  above: string;
  below: string;
}

export const presetName = (s: Readonly<State>) => s.preset.replace(/\.milk$/, "") || s.scene;

const trackCard = ({ art, artist, title }: Pick<Deck, "art" | "artist" | "title">): Card => ({ image: coverUrl(art), above: artist, below: title || "untitled" });

export function tracksOf({ decks, focus, now }: Readonly<State>): Card[] {
  const playing = decks.filter((d) => d.playing && (d.title || d.artist));
  const aired = playing.filter((d) => d.on_air);
  const heard = aired.length ? aired : playing.filter(() => !decks.some((d) => d.on_air));
  if (decks.length) return heard.sort((a, b) => Number(b.player === focus) - Number(a.player === focus)).map(trackCard);
  return now.title || now.artist ? [trackCard(now)] : [];
}

export function cardsOf(s: Readonly<State>, library = LIBRARY, cutLibrary = CUTS): Card[] {
  const tracks = s.now.title || s.now.artist ? [trackCard(s.now)] : [];
  return [...tracks, ...looksOf(s, library, cutLibrary)];
}

export function looksOf(s: Readonly<State>, library = LIBRARY, cutLibrary = CUTS): Card[] {
  const preset = presetName(s);
  const presets = preset ? [{ image: s.preset ? thumbUrl(preset, library) : "", above: folderOf(preset).replaceAll("/", " · ") || s.engine, below: nameOf(preset) }] : [];
  const cuts = s.cut && s.cut_opacity > 0 ? [{ image: thumbUrl(s.cut, cutLibrary), above: "Cut", below: cutTitle(s.cut) }] : [];
  return [...presets, ...cuts];
}
