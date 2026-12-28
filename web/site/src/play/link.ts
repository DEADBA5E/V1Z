import type { State } from "@v1z/ui";

type Deck = State["decks"][number];

export const DEFAULT_LINK = "http://localhost:8791";
const EVENTS = "/api/events";
const COVER_MS = 10_000;
const SILENCE_MS = 15_000;
const RETRY_MS = [1000, 30_000] as const;

export interface FeedDeck {
  player: number;
  model?: string;
  playing: boolean;
  master: boolean;
  sync: boolean;
  onAir: boolean;
  audible: number;
  bpm: number;
  trackBpm: number;
  pitch: number;
  beatInBar?: number;
  art?: string;
  track?: { title?: string; artist?: string; album?: string; key?: string; bpm?: number };
}

export function linkUrl(address: string): string {
  const url = new URL(address.includes("://") ? address : `http://${address}`);
  if (url.protocol !== "http:" && url.protocol !== "https:") throw new Error(`${address} isn't a L1NK address.`);
  return url.origin;
}

export class Sse {
  private buffer = "";
  private event = "";
  private data: string[] = [];

  push(chunk: string): [event: string, data: string][] {
    const lines = (this.buffer + chunk).split("\n");
    this.buffer = lines.pop()!;
    const out: [string, string][] = [];
    for (const raw of lines) {
      const line = raw.replace(/\r$/, "");
      if (!line) {
        if (this.data.length) out.push([this.event || "message", this.data.join("\n")]);
        this.event = "";
        this.data = [];
      } else if (line.startsWith("event:")) this.event = line.slice(6).trim();
      else if (line.startsWith("data:")) this.data.push(line.slice(5).replace(/^ /, ""));
    }
    return out;
  }
}

export class Feed {
  name = "";
  focus = 0;
  private players = new Map<number, FeedDeck>();

  apply(event: string, data: string) {
    if (!["snapshot", "deck", "focus", "gone"].includes(event)) return;
    const e = JSON.parse(data);
    this.focus = e.focus ?? 0;
    if (event === "snapshot") {
      this.name = e.name ?? "";
      this.players = new Map((e.decks ?? []).map((d: FeedDeck) => [d.player, d]));
    } else if (event === "deck" && e.deck) this.players.set(e.deck.player, e.deck);
    else if (event === "gone") this.players.delete(e.player);
  }

  get focused(): FeedDeck | undefined {
    return this.players.get(this.focus);
  }

  get decks(): Deck[] {
    return [...this.players.values()]
      .sort((a, b) => a.player - b.player)
      .map((d) => ({
        player: d.player,
        model: d.model ?? "",
        playing: d.playing,
        master: d.master,
        sync: d.sync,
        on_air: d.onAir,
        audible: d.audible,
        bpm: d.bpm,
        pitch: d.pitch,
        beat_in_bar: d.beatInBar ?? 0,
        title: d.track?.title ?? "",
        artist: d.track?.artist ?? "",
        album: d.track?.album ?? "",
        key: d.track?.key ?? "",
        art: d.art ?? "",
      }));
  }
}

export interface Playing {
  id: string;
  now: State["now"];
  cover?: Blob;
  settled: boolean;
}

export class Link {
  onChange?: () => void;
  onLost?: (base: string, connected: boolean) => void;
  private feed?: Feed;
  private base = "";
  private abort?: AbortController;
  private cover: { hash: string; image?: Blob; settled: boolean } = { hash: "", settled: true };

  get active() {
    return this.abort !== undefined;
  }

  get label() {
    if (!this.feed) return "";
    return [this.feed.name, new URL(this.base).host].filter(Boolean).join(" · ");
  }

  get state(): Pick<State, "link" | "decks" | "focus"> {
    return { link: this.label, decks: this.feed?.decks ?? [], focus: this.feed?.focus ?? 0 };
  }

  get playing(): Playing | undefined {
    const d = this.feed?.focused;
    const t = d?.track;
    if (!d || !t || !(t.title || t.artist)) return undefined;
    const { hash, image, settled } = this.cover;
    const current = hash === (d.art ?? "");
    return {
      id: `${t.artist ?? ""}\u001f${t.title ?? ""}`,
      now: { player: d.player, title: t.title ?? "", artist: t.artist ?? "", album: t.album ?? "", key: t.key ?? "", bpm: d.bpm || d.trackBpm || t.bpm || 0, art: "" },
      cover: current ? image : undefined,
      settled: current && settled,
    };
  }

  static async servedHere(origin = location.origin): Promise<boolean> {
    if (!origin.startsWith("http:")) return false;
    const r = await fetch(`${origin}/api/decks`).catch(() => undefined);
    return !!r?.ok && !!r.headers.get("content-type")?.includes("application/json");
  }

  start(address: string) {
    const base = linkUrl(address);
    this.stop();
    this.base = base;
    this.abort = new AbortController();
    void this.run(this.abort.signal);
  }

  stop() {
    this.abort?.abort();
    this.abort = undefined;
    this.clear();
  }

  private clear() {
    this.feed = undefined;
    this.cover = { hash: "", settled: true };
    this.onChange?.();
  }

  private async run(stopped: AbortSignal) {
    let retry: number = RETRY_MS[0];
    let quiet = false;
    while (!stopped.aborted) {
      await this.follow(stopped).catch((e) => stopped.aborted || console.warn(`link: ${this.base}: ${e}`));
      if (stopped.aborted) return;
      const connected = this.feed !== undefined;
      if (connected) {
        retry = RETRY_MS[0];
        quiet = false;
      }
      this.clear();
      if (!quiet) this.onLost?.(this.base, connected);
      quiet = true;
      await new Promise((done) => setTimeout(done, retry));
      retry = Math.min(retry * 2, RETRY_MS[1]);
    }
  }

  private async follow(stopped: AbortSignal) {
    const silent = new AbortController();
    let timer: ReturnType<typeof setTimeout> | undefined;
    const heard = () => {
      clearTimeout(timer);
      timer = setTimeout(() => silent.abort(new Error("went silent")), SILENCE_MS);
    };
    try {
      const r = await fetch(this.base + EVENTS, { cache: "no-store", signal: AbortSignal.any([stopped, silent.signal]) });
      if (!r.ok || !r.body) throw new Error(`${r.status}`);
      const reader = r.body.pipeThrough(new TextDecoderStream()).getReader();
      const sse = new Sse();
      const feed = new Feed();
      heard();
      for (;;) {
        const { done, value } = await reader.read();
        if (done || stopped.aborted) return;
        heard();
        const events = sse.push(value);
        if (!events.length) continue;
        for (const [event, data] of events) {
          try {
            feed.apply(event, data);
          } catch (e) {
            console.warn(`link: bad ${event}: ${e}`);
          }
        }
        this.feed = feed;
        this.fetchCover(stopped);
        this.onChange?.();
      }
    } finally {
      clearTimeout(timer);
      silent.abort();
    }
  }

  private fetchCover(stopped: AbortSignal) {
    const hash = this.feed?.focused?.art ?? "";
    if (hash === this.cover.hash) return;
    const cover: typeof this.cover = { hash, settled: !hash };
    this.cover = cover;
    if (!hash) return;
    void fetch(`${this.base}/art/${encodeURIComponent(hash)}`, { signal: AbortSignal.any([stopped, AbortSignal.timeout(COVER_MS)]) })
      .then(async (r) => {
        if (!r.ok) throw new Error(`${r.status}`);
        cover.image = await r.blob();
      })
      .catch((e) => stopped.aborted || console.warn(`link: cover ${hash}: ${e}`))
      .finally(() => {
        cover.settled = true;
        if (this.cover === cover && !stopped.aborted) this.onChange?.();
      });
  }
}
