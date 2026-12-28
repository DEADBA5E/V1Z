import { afterEach, describe, expect, it, vi } from "vitest";
import { Feed, Link, linkUrl, Sse } from "./link";

const deck = (player: number, title?: string, more = {}) => ({ player, playing: true, master: false, sync: false, onAir: true, audible: 1, bpm: 0, trackBpm: 120, pitch: 0, trackId: player, ...(title ? { track: { title, artist: "A" } } : {}), ...more });
const sse = (event: string, data: unknown) => `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`;

describe("linkUrl", () => {
  it.each([
    ["localhost:8791", "http://localhost:8791"],
    ["studio.local:8791", "http://studio.local:8791"],
    ["https://feed.example/x", "https://feed.example"],
  ])("reads %s", (address, want) => expect(linkUrl(address)).toBe(want));
  it("refuses other schemes", () => expect(() => linkUrl("ftp://x")).toThrow("isn't a L1NK address"));
});

describe("Sse", () => {
  it("joins events split across chunks", () => {
    const parser = new Sse();
    const text = sse("snapshot", { focus: 1 }) + sse("gone", { player: 2 });
    expect([...text].flatMap((c) => parser.push(c))).toEqual([
      ["snapshot", '{"focus":1}'],
      ["gone", '{"player":2}'],
    ]);
  });
});

describe("Feed", () => {
  it("follows decks, focus and departures", () => {
    const feed = new Feed();
    feed.apply("snapshot", JSON.stringify({ name: "studio", focus: 0, decks: [deck(4, "Four"), deck(3)] }));
    expect(feed.decks.map((d) => [d.player, d.title])).toEqual([[3, ""], [4, "Four"]]);
    expect(feed.focused).toBeUndefined();
    feed.apply("deck", JSON.stringify({ focus: 3, player: 3, deck: deck(3, "Three") }));
    expect(feed.focused?.track?.title).toBe("Three");
    feed.apply("gone", JSON.stringify({ focus: 4, player: 3 }));
    expect(feed.decks.map((d) => d.player)).toEqual([4]);
  });
});

describe("Link", () => {
  afterEach(() => vi.unstubAllGlobals());

  const serve = (art: (init?: RequestInit) => Response | Promise<Response>) => {
    let push!: (s: string) => void;
    vi.stubGlobal("fetch", (url: string, init?: RequestInit) => {
      if (/\/(art|waveform)\//.test(url)) return Promise.resolve(art(init));
      const body = new ReadableStream<Uint8Array>({
        start(c) {
          push = (s) => c.enqueue(new TextEncoder().encode(s));
          init?.signal?.addEventListener("abort", () => c.error(new Error("aborted")));
        },
      });
      return Promise.resolve(new Response(body));
    });
    return (s: string) => push(s);
  };

  it("reports the focus deck and its cover, then forgets them when stopped", async () => {
    const push = serve(() => new Response("jpeg"));
    const link = new Link();
    link.start("localhost:8791");
    await vi.waitFor(() => push(sse("snapshot", { name: "studio", focus: 3, decks: [deck(3, "Three", { art: "abc" })] })));
    await vi.waitFor(() => expect(link.playing?.cover?.size).toBe(4));
    expect(link.playing).toMatchObject({ now: { player: 3, title: "Three", bpm: 120 }, settled: true });
    expect(link.state.link).toBe("studio · localhost:8791");
    link.stop();
    expect(link.playing).toBeUndefined();
    expect(link.state).toMatchObject({ link: "", decks: [], focus: 0, waveform: { duration: 0 }, playhead: { playing: false } });
  });

  it("shows the waveform and where the focus deck is in it", async () => {
    const push = serve(() => new Response(new Uint8Array([1, 127, 10])));
    const link = new Link();
    link.start("localhost:8791");
    const at = (beat: number) => deck(3, "Three", { beat, bpm: 120, position: beat * 500, trackBpm: 100, track: { title: "Three", duration: 200, waveform: "def", cues: [{ beat: 33, time: 16_000, hot: "A" }] } });
    await vi.waitFor(() => push(sse("snapshot", { focus: 3, decks: [at(32)] })));
    await vi.waitFor(() => expect(link.state.waveform.columns).toBe("AX8K"));
    const { waveform } = link.state;
    expect(waveform).toMatchObject({ duration: 200, cues: [{ beat: 33, time: 16_000, hot: "A", name: "" }] });
    push(sse("deck", { focus: 3, player: 3, deck: at(33) }));
    await vi.waitFor(() => expect(link.state.playhead).toEqual({ beat: 33, playing: true, position: 16_500, tempo: 1.2 }));
    expect(link.state.waveform).toBe(waveform);
    link.stop();
  });

  it("knows a track by its artist and title, whichever deck plays it", async () => {
    const push = serve(() => new Response(""));
    const link = new Link();
    link.start("localhost:8791");
    await vi.waitFor(() => push(sse("snapshot", { focus: 3, decks: [deck(3, "Same"), deck(4, "Same")] })));
    await vi.waitFor(() => expect(link.playing?.now.player).toBe(3));
    const { id } = link.playing!;
    push(sse("focus", { focus: 4 }));
    await vi.waitFor(() => expect(link.playing?.now.player).toBe(4));
    expect(link.playing?.id).toBe(id);
    link.stop();
  });

  it("settles without a cover it can't load", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const push = serve(() => new Response("", { status: 404 }));
    const link = new Link();
    link.start("localhost:8791");
    await vi.waitFor(() => push(sse("snapshot", { focus: 3, decks: [deck(3, "Three", { art: "abc" })] })));
    await vi.waitFor(() => expect(link.playing?.settled).toBe(true));
    expect(link.playing?.cover).toBeUndefined();
    link.stop();
  });

  it("settles when a cover takes too long", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const slow = new AbortController();
    const timeout = vi.spyOn(AbortSignal, "timeout").mockReturnValue(slow.signal);
    const push = serve((init) => new Promise((_, fail) => init!.signal!.addEventListener("abort", () => fail(new Error("timed out")))));
    const link = new Link();
    link.start("localhost:8791");
    await vi.waitFor(() => push(sse("snapshot", { focus: 3, decks: [deck(3, "Three", { art: "abc" })] })));
    await vi.waitFor(() => expect(link.playing?.settled).toBe(false));
    slow.abort();
    await vi.waitFor(() => expect(link.playing?.settled).toBe(true));
    link.stop();
    timeout.mockRestore();
  });

  it("stays connected through a bad event", async () => {
    vi.spyOn(console, "warn").mockImplementation(() => {});
    const push = serve(() => new Response(""));
    const link = new Link();
    link.onLost = vi.fn();
    link.start("localhost:8791");
    await vi.waitFor(() => push(sse("snapshot", { focus: 3, decks: [deck(3, "Three")] })));
    push("event: deck\ndata: {oops\n\n" + sse("deck", { focus: 3, player: 3, deck: deck(3, "Next") }));
    await vi.waitFor(() => expect(link.playing?.now.title).toBe("Next"));
    expect(link.onLost).not.toHaveBeenCalled();
    link.stop();
  });

  it.each([
    ["http://localhost:8791", true, 1],
    ["https://deadv1z.com", false, 0],
  ])("looks for a feed beside the page at %s", async (origin, served, requests) => {
    const fetched = vi.fn(() => Promise.resolve(Response.json({ decks: [] })));
    vi.stubGlobal("fetch", fetched);
    expect(await Link.servedHere(origin)).toBe(served);
    expect(fetched).toHaveBeenCalledTimes(requests);
  });

  it("says once that it can't connect", async () => {
    vi.useFakeTimers();
    vi.spyOn(console, "warn").mockImplementation(() => {});
    vi.stubGlobal("fetch", () => Promise.reject(new TypeError("refused")));
    const link = new Link();
    const lost = vi.fn();
    link.onLost = lost;
    link.start("localhost:8791");
    await vi.advanceTimersByTimeAsync(10_000);
    expect(lost.mock.calls).toEqual([["http://localhost:8791", false]]);
    link.stop();
    vi.useRealTimers();
  });
});
