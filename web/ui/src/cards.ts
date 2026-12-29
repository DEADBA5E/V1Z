import { Bound, el, sheet } from "./dom";
import { CUTS, LIBRARY } from "./library";
import { type Card, cardsOf, looksOf, tracksOf } from "./track";

const css = sheet(`
.cards { display: grid; grid-template-columns: repeat(var(--columns), minmax(0, 1fr)); gap: 0.5em 1em; }
.crowded { font-size: 0.75em; }
.card { display: flex; align-items: center; gap: 0.7em; min-width: 0; }
.image { flex: none; width: 3em; height: 3em; border-radius: 0.3em; background: rgb(255 255 255 / 0.08) center / cover; }
.text { flex: 1; min-width: 0; line-height: 1.35; }
.text > * { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
.above { color: var(--dim); }
.below { font-weight: 600; }
`);

function slot() {
  const image = el("div", { className: "image" });
  const above = el("div", { className: "above" });
  const below = el("div", { className: "below" });
  return {
    root: el("div", { className: "card" }, image, el("div", { className: "text" }, above, below)),
    set(c: Card) {
      image.style.backgroundImage = c.image ? `url(${JSON.stringify(c.image)})` : "";
      above.textContent = above.title = c.above;
      below.textContent = below.title = c.below;
    },
  };
}

export class Cards extends Bound {
  static observedAttributes = ["only", "stacked"];

  private grid = el("div", { className: "cards" });
  private slots: ReturnType<typeof slot>[] = [];
  private base = LIBRARY;
  private cutBase = CUTS;

  constructor() {
    super(css);
    this.root.append(this.grid);
  }

  set library(base: string) {
    this.base = base;
    this.paint();
  }

  set cuts(base: string) {
    this.cutBase = base;
    this.paint();
  }

  attributeChangedCallback() {
    this.paint();
  }

  protected paint() {
    if (!this.ctl) return;
    const { state } = this.ctl;
    const only = this.getAttribute("only");
    this.show(only === "tracks" ? tracksOf(state) : (only === "looks" ? looksOf : cardsOf)(state, this.base, this.cutBase));
  }

  show(cards: Card[]) {
    if (cards.length !== this.slots.length) {
      this.slots = cards.map(slot);
      this.grid.replaceChildren(...this.slots.map((s) => s.root));
    }
    cards.forEach((c, i) => this.slots[i].set(c));
    this.hidden = !cards.length;
    const stacked = this.hasAttribute("stacked");
    const crowded = stacked && cards.length > 2;
    this.grid.classList.toggle("crowded", crowded);
    this.grid.style.setProperty("--columns", String(crowded ? 2 : stacked ? 1 : cards.length || 1));
  }
}

if (!customElements.get("v1z-cards")) customElements.define("v1z-cards", Cards);

declare global {
  interface HTMLElementTagNameMap {
    "v1z-cards": Cards;
  }
}
