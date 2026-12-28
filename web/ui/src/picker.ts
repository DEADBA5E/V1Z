import { type Folder, folderOf, type Library, nameOf, search, thumbUrl } from "./library";
import { el, sheet } from "./dom";

const SEARCH_LIMIT = 300;

const css = sheet(`
:host {
  position: fixed;
  z-index: 20;
  top: 0;
  right: 0;
  bottom: 0;
  width: min(26rem, 100vw);
  display: flex;
  flex-direction: column;
  box-sizing: border-box;
  padding: calc(0.75rem + env(safe-area-inset-top, 0px)) calc(0.75rem + env(safe-area-inset-right, 0px)) env(safe-area-inset-bottom, 0px) 0.75rem;
  border-left: 1px solid var(--v1z-line, rgb(255 255 255 / 0.12));
  background: rgb(8 9 14);
  contain: layout paint;
  will-change: translate;
  color: var(--v1z-fg, #eef1f7);
  font: 400 15px/1.4 var(--v1z-font, "Inter Variable", "Inter", ui-sans-serif, system-ui, sans-serif);
  translate: 100% 0;
  visibility: hidden;
  transition: translate 0.35s var(--v1z-ease, cubic-bezier(0.2, 0.7, 0.2, 1)), visibility 0s linear 0.35s;
}
:host([open]) {
  translate: 0 0;
  visibility: visible;
  transition: translate 0.35s var(--v1z-ease, cubic-bezier(0.2, 0.7, 0.2, 1));
}
@media (max-width: 720px) {
  :host {
    top: auto;
    left: 0;
    width: auto;
    height: min(78dvh, 44rem);
    padding: 0.75rem calc(0.75rem + env(safe-area-inset-right, 0px)) env(safe-area-inset-bottom, 0px) calc(0.75rem + env(safe-area-inset-left, 0px));
    border-left: 0;
    border-top: 1px solid var(--v1z-line, rgb(255 255 255 / 0.12));
    border-radius: 1.25rem 1.25rem 0 0;
    translate: 0 100%;
  }
}
@media (prefers-reduced-motion: reduce) {
  :host, :host([open]) { transition: none; }
}
* { box-sizing: border-box; }
button, input { font: inherit; color: inherit; }
button { cursor: pointer; }
svg { width: 22px; height: 22px; fill: none; stroke: currentColor; stroke-width: 1.8; stroke-linecap: round; stroke-linejoin: round; }
header { display: flex; gap: 0.5rem; align-items: center; }
input {
  flex: 1; min-width: 0; height: 2.6rem; padding: 0 0.9rem;
  border: 1px solid var(--v1z-line, rgb(255 255 255 / 0.12)); border-radius: 0.75rem;
  background: rgb(255 255 255 / 0.06); font-size: 16px; outline: none;
}
input:focus { border-color: var(--v1z-accent, #3de0ff); }
header button { display: grid; place-items: center; width: 2.6rem; height: 2.6rem; padding: 0; border: 0; border-radius: 0.75rem; background: transparent; }
nav { display: flex; flex-wrap: wrap; align-items: center; gap: 0.2rem 0.4rem; padding: 0.75rem 0.25rem 0.5rem; font-size: 0.85rem; color: var(--v1z-dim, #9aa3b8); }
nav button { padding: 0; border: 0; background: none; color: var(--v1z-accent, #3de0ff); }
nav [aria-current] { color: var(--v1z-fg, #eef1f7); font-weight: 600; }
nav i { font-style: normal; opacity: 0.5; }
.body { flex: 1; overflow-y: auto; overscroll-behavior: contain; -webkit-overflow-scrolling: touch; padding-bottom: 1rem; scrollbar-width: thin; }
ul { list-style: none; margin: 0; padding: 0; }
.folders { display: grid; gap: 2px; }
.folders button { display: flex; width: 100%; justify-content: space-between; align-items: baseline; padding: 0.65rem 0.75rem; border: 0; border-radius: 0.6rem; background: rgb(255 255 255 / 0.04); text-align: left; }
.folders button:hover { background: rgb(255 255 255 / 0.09); }
.folders button.has-current span::after { content: " •"; color: var(--v1z-accent, #3de0ff); }
.folders small { color: var(--v1z-dim, #9aa3b8); font-variant-numeric: tabular-nums; }
.note { margin: 0.5rem 0.25rem; color: var(--v1z-dim, #9aa3b8); font-size: 0.85rem; }
.note:empty { display: none; }
.grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(6.5rem, 1fr)); gap: 0.6rem; margin-top: 0.75rem; }
@media (max-width: 720px) { .grid { grid-template-columns: repeat(auto-fill, minmax(5.5rem, 1fr)); } }
.tile { display: grid; gap: 0.3rem; width: 100%; padding: 0; border: 0; background: none; text-align: left; }
.grid li { content-visibility: auto; contain-intrinsic-size: auto 9rem; }
.tile img { display: block; width: 100%; height: auto; aspect-ratio: 1; border-radius: 0.6rem; background: rgb(255 255 255 / 0.06); outline: 2px solid transparent; outline-offset: 2px; transition: outline-color 0.2s; }
.tile img.is-missing { visibility: hidden; }
.tile:hover img, .tile:focus-visible img { outline-color: var(--v1z-line, rgb(255 255 255 / 0.12)); }
.tile:focus-visible { outline: none; }
.tile[aria-current] img { outline-color: var(--v1z-accent, #3de0ff); }
.tile.is-broken { opacity: 0.4; }
.name { min-height: 2.6em; display: -webkit-box; -webkit-box-orient: vertical; -webkit-line-clamp: 2; overflow: hidden; font-size: 0.75rem; line-height: 1.3; overflow-wrap: anywhere; }
.tile small { font-size: 0.68rem; color: var(--v1z-dim, #9aa3b8); overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
`);

export class PresetPicker extends HTMLElement {
  static observedAttributes = ["noun"];

  private lib?: Library;
  private folder?: Folder;
  private current = "";
  private broken = new Set<string>();
  private shown = "";
  private scrolledTo = "";
  private input = el("input", { type: "search", autocomplete: "off", spellcheck: false, enterKeyHint: "search" });
  private crumbs = el("nav", { ariaLabel: "Folders" });
  private folders = el("ul", { className: "folders" });
  private closer = el("button", { type: "button", innerHTML: `<svg viewBox="0 0 24 24" aria-hidden="true"><path d="M6 6l12 12M18 6 6 18"/></svg>` });
  private note = el("p", { className: "note" });
  private grid = el("ul", { className: "grid" });
  private body = el("div", { className: "body" }, this.folders, this.note, this.grid);

  constructor() {
    super();
    const root = this.attachShadow({ mode: "open" });
    root.adoptedStyleSheets = [css];
    this.closer.addEventListener("click", () => this.close());
    this.label();
    root.append(el("header", {}, this.input, this.closer), this.crumbs, this.body);
    this.input.addEventListener("input", () => this.render());
    this.input.addEventListener("keydown", (e) => {
      if (e.key === "Enter") this.grid.querySelector<HTMLButtonElement>("button")?.click();
      if (e.key === "Escape") this.close();
    });
    root.addEventListener("click", (e) => {
      const target = (e.target as HTMLElement).closest<HTMLElement>("[data-folder], [data-preset]");
      if (!target || !this.lib) return;
      if (target.dataset.folder !== undefined) {
        this.input.value = "";
        this.show(this.lib.folders.get(target.dataset.folder)!);
      } else if (target.dataset.preset) {
        this.dispatchEvent(new CustomEvent("pick", { detail: target.dataset.preset, bubbles: true, composed: true }));
      }
    });
  }

  connectedCallback() {
    this.setAttribute("role", "dialog");
    this.label();
    this.setAttribute("aria-label", this.noun[0].toUpperCase() + this.noun.slice(1));
    this.inert = !this.isOpen;
  }

  attributeChangedCallback() {
    this.label();
  }

  private get noun() {
    return this.getAttribute("noun") || "presets";
  }

  private label() {
    this.input.placeholder = this.lib ? `Search ${this.lib.presets.length.toLocaleString()} ${this.noun}` : `Search ${this.noun}`;
    this.closer.ariaLabel = `Close ${this.noun}`;
  }

  set library(lib: Library | undefined) {
    this.lib = lib;
    this.folder = lib?.root;
    this.shown = "";
    this.label();
    if (this.isOpen) this.render();
  }

  get library() {
    return this.lib;
  }

  get isOpen() {
    return this.hasAttribute("open");
  }

  open(focusSearch = false) {
    if (!this.isOpen) {
      this.setAttribute("open", "");
      this.inert = false;
      if (this.lib && !this.input.value && this.current) this.folder = this.lib.folders.get(folderOf(this.current)) ?? this.lib.root;
      const stale = this.view() !== this.shown;
      if (stale) this.render();
      if (stale || this.scrolledTo !== this.current) {
        this.scrolledTo = this.current;
        this.grid.querySelector<HTMLElement>("[aria-current]")?.scrollIntoView({ block: "center" });
      }
      this.dispatchEvent(new Event("toggle"));
    }
    if (focusSearch) this.input.focus();
  }

  close() {
    if (!this.isOpen) return;
    this.removeAttribute("open");
    this.inert = true;
    this.input.blur();
    this.dispatchEvent(new Event("toggle"));
    this.dispatchEvent(new Event("close"));
  }

  toggle() {
    if (this.isOpen) this.close();
    else this.open();
  }

  set preset(preset: string) {
    this.current = preset;
    for (const b of this.grid.querySelectorAll<HTMLElement>("[data-preset]")) b.toggleAttribute("aria-current", b.dataset.preset === preset);
  }

  get preset() {
    return this.current;
  }

  markBroken(preset: string) {
    this.broken.add(preset);
    this.grid.querySelector(`[data-preset="${CSS.escape(preset)}"]`)?.classList.add("is-broken");
  }

  private show(folder: Folder) {
    this.folder = folder;
    this.render();
    this.body.scrollTop = 0;
  }

  private view() {
    return `${this.lib?.presets.length}|${this.folder?.path}|${this.input.value.trim()}`;
  }

  private render() {
    const lib = this.lib;
    if (!lib || !this.folder) {
      this.note.textContent = `Loading ${this.noun}…`;
      return;
    }
    this.shown = this.view();
    const query = this.input.value.trim();
    if (query) {
      const { results, total } = search(lib, query, SEARCH_LIMIT);
      this.crumbs.replaceChildren(el("span", {}, `${total.toLocaleString()} ${total === 1 ? "match" : "matches"}`));
      this.folders.replaceChildren();
      this.note.textContent = total > results.length ? `Showing the first ${results.length}. Keep typing to narrow it down.` : total ? "" : "Nothing matches.";
      this.tiles(results, true);
      return;
    }
    const trail: Folder[] = [];
    for (let f: Folder | undefined = this.folder; f; f = f.parent) trail.unshift(f);
    this.crumbs.replaceChildren(
      ...trail.flatMap((f, i) => {
        const last = i === trail.length - 1;
        const name = f.parent ? f.name : `All ${this.noun}`;
        const crumb = last ? el("span", { ariaCurrent: "page" }, name) : el("button", { type: "button" }, name);
        if (!last) crumb.dataset.folder = f.path;
        return i ? [el("i", { ariaHidden: "true" }, "›"), crumb] : [crumb];
      }),
    );
    this.folders.replaceChildren(
      ...this.folder.folders.map((f) => {
        const b = el("button", { type: "button" }, el("span", {}, f.name), el("small", {}, f.count.toLocaleString()));
        b.dataset.folder = f.path;
        if (this.current.startsWith(`${f.path}/`)) b.classList.add("has-current");
        return el("li", {}, b);
      }),
    );
    this.note.textContent = "";
    this.tiles(this.folder.presets, false);
  }

  private tiles(presets: string[], withFolder: boolean) {
    const base = this.lib!.base;
    this.grid.replaceChildren(
      ...presets.map((p) => {
        const img = el("img", { src: thumbUrl(p, base), alt: "", loading: "lazy", decoding: "async", width: 150, height: 150 });
        img.addEventListener("error", () => img.classList.add("is-missing"), { once: true });
        const b = el("button", { type: "button", className: "tile", title: p }, img, el("span", { className: "name" }, nameOf(p)));
        if (withFolder) b.append(el("small", {}, folderOf(p)));
        b.dataset.preset = p;
        b.toggleAttribute("aria-current", p === this.current);
        if (this.broken.has(p)) b.classList.add("is-broken");
        return el("li", {}, b);
      }),
    );
  }
}

if (!customElements.get("v1z-picker")) customElements.define("v1z-picker", PresetPicker);

declare global {
  interface HTMLElementTagNameMap {
    "v1z-picker": PresetPicker;
  }
}
