import { Bound, el, sheet } from "./dom";
import type { Deck, State } from "./gen/protocol";

export const coverUrl = (art: string) => (!art ? "" : /[:/]/.test(art) ? art : `/art/now/${art}`);
export const bpm = (v: number) => (v > 0 ? v.toFixed(1) : "—");

const css = sheet(`
.playing { display: flex; flex-direction: column; gap: 0.4em; }
.now { display: grid; grid-template-columns: auto minmax(0, 1fr) auto; align-items: center; gap: 0.8em; }
.cover { width: var(--v1z-cover, 5.2em); height: var(--v1z-cover, 5.2em); border-radius: 6px; object-fit: cover; border: 1px solid var(--line); background: rgb(255 255 255 / 0.06); }
.cover.blank { display: grid; place-items: center; color: var(--dim); font-size: 1.6em; width: calc(var(--v1z-cover, 5.2em) / 1.6); height: calc(var(--v1z-cover, 5.2em) / 1.6); }
.meta { display: flex; flex-direction: column; gap: 0.15em; min-width: 0; }
.meta > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.title { font-size: 1.3em; font-weight: 600; }
.album { color: var(--dim); font-size: 0.9em; }
.tempo { display: flex; flex-direction: column; align-items: flex-end; }
.tempo b { font-size: 1.8em; font-weight: 600; font-variant-numeric: tabular-nums; line-height: 1; }
.decks { display: flex; flex-direction: column; gap: 0.25em; }
.deck { display: flex; flex-direction: row; align-items: center; gap: 0.6em; color: var(--dim); font-size: 0.92em; }
.deck.playing { color: var(--fg); }
.num { width: 1.5em; height: 1.5em; display: grid; place-items: center; border-radius: 4px; border: 1px solid var(--line); flex: none; }
.deck.air .num { border-color: var(--accent); color: var(--accent); }
.flags { display: flex; gap: 0.3em; flex: none; font: 0.75em/1 var(--mono); }
.flags i { font-style: normal; padding: 0.15em 0.3em; border-radius: 3px; background: rgb(255 255 255 / 0.06); color: rgb(255 255 255 / 0.25); }
.flags i.on { background: rgb(61 224 255 / 0.18); color: var(--fg); }
.deck .name { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.bpm { font-variant-numeric: tabular-nums; flex: none; }
`);

export class NowPlaying extends Bound {
  private img = el("img", { className: "cover", alt: "" });
  private blank = el("div", { className: "cover blank" });
  private heading = el("span", { className: "title" });
  private artist = el("span", { className: "artist" });
  private album = el("span", { className: "album" });
  private tempo = el("b");
  private detail = el("span", { className: "tag" });
  private now = el("div", { className: "now" }, this.img, this.blank, el("div", { className: "meta" }, this.heading, this.artist, this.album), el("div", { className: "tempo" }, this.tempo, this.detail));
  private idle = el("span", { className: "tag" });
  private decks = el("div", { className: "decks" });

  constructor() {
    super(css);
    this.root.append(el("section", { className: "playing" }, this.now, this.idle, this.decks));
  }

  protected paint() {
    const s = this.ctl?.state;
    this.hidden = !s || (!s.link && !s.now.title && !s.now.artist);
    if (!s || this.hidden) return;
    const n = s.now;
    const on = !!(n.title || n.artist);
    this.now.hidden = !on;
    this.idle.hidden = on;
    this.idle.textContent = `${s.decks.length ? "no track on air" : "no decks"}${s.link ? ` · ${s.link}` : ""}`;
    const src = coverUrl(n.art);
    this.img.hidden = !src;
    this.blank.hidden = !!src;
    if (src && this.img.getAttribute("src") !== src) this.img.src = src;
    this.blank.textContent = n.player ? String(n.player) : "";
    this.heading.textContent = n.title || "untitled";
    this.heading.title = n.title;
    this.artist.textContent = n.artist;
    this.artist.title = n.artist;
    this.album.textContent = n.album;
    this.album.hidden = !n.album;
    this.tempo.parentElement!.hidden = !s.link && !n.bpm;
    this.tempo.textContent = bpm(n.bpm);
    this.detail.textContent = ["BPM", n.key, n.player ? `deck ${n.player}` : ""].filter(Boolean).join(" · ");
    this.paintDecks(s);
  }

  private paintDecks(s: Readonly<State>) {
    const others = s.decks.filter((d) => d.player !== s.focus);
    this.decks.hidden = !others.length;
    this.decks.replaceChildren(...others.map(deck));
  }
}

function deck(d: Deck) {
  const flag = (on: boolean, title: string, text: string) => el("i", { className: on ? "on" : "", title, textContent: text });
  const name = el("span", { className: "name", title: `${d.title} — ${d.artist}`, textContent: d.title || "—" });
  if (d.artist) name.append(el("span", { className: "tag", textContent: ` · ${d.artist}` }));
  return el(
    "div",
    { className: ["deck", d.playing ? "playing" : "", d.on_air ? "air" : ""].filter(Boolean).join(" ") },
    el("span", { className: "num", textContent: String(d.player) }),
    el("span", { className: "flags" }, flag(d.playing, "playing", "▶"), flag(d.on_air, "on air", "AIR"), flag(d.master, "tempo master", "M")),
    name,
    el("span", { className: "bpm", textContent: bpm(d.bpm) }),
  );
}

if (!customElements.get("v1z-now")) customElements.define("v1z-now", NowPlaying);

declare global {
  interface HTMLElementTagNameMap {
    "v1z-now": NowPlaying;
  }
}
