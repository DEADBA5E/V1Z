import { type Folder, type Library, folderOf, nameOf, search, thumbUrl } from "./library";

const SEARCH_LIMIT = 300;

const $ = <T extends HTMLElement = HTMLElement>(sel: string, root: ParentNode) => root.querySelector<T>(sel)!;

function el<K extends keyof HTMLElementTagNameMap>(tag: K, props: Partial<HTMLElementTagNameMap[K]> = {}, ...children: (Node | string)[]) {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...children);
  return e;
}

export class Picker {
  onPick?: (preset: string) => void;
  onClose?: () => void;

  private search: HTMLInputElement;
  private crumbs: HTMLElement;
  private body: HTMLElement;
  private folders: HTMLElement;
  private note: HTMLElement;
  private grid: HTMLElement;
  private folder: Folder;
  private current = "";
  private broken = new Set<string>();

  constructor(
    private root: HTMLElement,
    private lib: Library,
  ) {
    this.search = $<HTMLInputElement>("[data-slot=search]", root);
    this.crumbs = $("[data-slot=crumbs]", root);
    this.body = $("[data-slot=body]", root);
    this.folders = $("[data-slot=folders]", root);
    this.note = $("[data-slot=note]", root);
    this.grid = $("[data-slot=grid]", root);
    this.folder = lib.root;
    this.search.placeholder = `Search ${lib.presets.length.toLocaleString()} presets`;
    this.search.addEventListener("input", () => this.render());
    this.search.addEventListener("keydown", (e) => {
      if (e.key === "Enter") this.grid.querySelector<HTMLButtonElement>("button")?.click();
    });
    $("[data-action=close]", root).addEventListener("click", () => this.close());
    root.addEventListener("click", (e) => {
      const target = (e.target as HTMLElement).closest<HTMLElement>("[data-folder], [data-preset]");
      if (!target) return;
      if (target.dataset.folder !== undefined) {
        this.search.value = "";
        this.show(lib.folders.get(target.dataset.folder)!);
      } else if (target.dataset.preset) {
        this.onPick?.(target.dataset.preset);
      }
    });
  }

  get isOpen() {
    return this.root.classList.contains("is-open");
  }

  open(focusSearch = false) {
    if (!this.isOpen) {
      this.root.classList.add("is-open");
      this.root.inert = false;
      if (!this.search.value && this.current) this.folder = this.lib.folders.get(folderOf(this.current)) ?? this.lib.root;
      this.render();
      this.reveal();
    }
    if (focusSearch) this.search.focus();
  }

  close() {
    if (!this.isOpen) return;
    this.root.classList.remove("is-open");
    this.root.inert = true;
    this.search.blur();
    this.onClose?.();
  }

  toggle() {
    if (this.isOpen) this.close();
    else this.open();
  }

  setCurrent(preset: string) {
    this.current = preset;
    for (const b of this.grid.querySelectorAll<HTMLElement>("[data-preset]")) b.toggleAttribute("aria-current", b.dataset.preset === preset);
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

  private render() {
    const query = this.search.value.trim();
    if (query) {
      const { results, total } = search(this.lib, query, SEARCH_LIMIT);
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
        const crumb = last ? el("span", { ariaCurrent: "page" }, f.name) : el("button", { type: "button" }, f.name);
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
    this.grid.replaceChildren(
      ...presets.map((p) => {
        const img = el("img", { src: thumbUrl(p), alt: "", loading: "lazy", decoding: "async", width: 150, height: 150 });
        img.addEventListener("error", () => img.classList.add("is-missing"), { once: true });
        const label = el("span", { className: "tile-name" }, nameOf(p));
        const b = el("button", { type: "button", className: "tile", title: p }, img, label);
        if (withFolder) b.append(el("small", {}, folderOf(p)));
        b.dataset.preset = p;
        b.toggleAttribute("aria-current", p === this.current);
        if (this.broken.has(p)) b.classList.add("is-broken");
        return el("li", {}, b);
      }),
    );
  }

  private reveal() {
    this.grid.querySelector<HTMLElement>("[aria-current]")?.scrollIntoView({ block: "center" });
  }
}
