import { cutThumb } from "./cuts/catalog";

export interface Folder {
  path: string;
  name: string;
  parent?: Folder;
  folders: Folder[];
  presets: string[];
  count: number;
}

export interface Library {
  base: string;
  root: Folder;
  presets: string[];
  textures: string[];
  folders: Map<string, Folder>;
  leaves: Folder[];
}

export const CUTS = "/cuts";
export const LIBRARY = "/library";

export const encodePath = (p: string) => p.split("/").map(encodeURIComponent).join("/");
export const presetUrl = (p: string, base = LIBRARY) => `${base}/presets/${encodePath(p)}.milk`;
export const isNative = (p: string) => p.startsWith("native/");
export const thumbUrl = (p: string, base = LIBRARY) => {
  if (base === CUTS) return cutThumb(p);
  return isNative(p) ? `/native/thumbs/${encodePath(nameOf(p))}.jpg` : `${base}/thumbs/${encodePath(p)}.jpg`;
};
export const textureUrl = (t: string, base = LIBRARY) => `${base}/textures/${encodeURIComponent(t)}`;
export const folderOf = (p: string) => p.slice(0, Math.max(0, p.lastIndexOf("/")));
export const nameOf = (p: string) => p.slice(p.lastIndexOf("/") + 1);

export function buildLibrary(presets: string[], textures: string[] = [], base = LIBRARY): Library {
  const root: Folder = { path: "", name: "All presets", folders: [], presets: [], count: 0 };
  const folders = new Map([["", root]]);
  const folder = (path: string): Folder => {
    let f = folders.get(path);
    if (f) return f;
    const parent = folder(folderOf(path));
    f = { path, name: nameOf(path), parent, folders: [], presets: [], count: 0 };
    parent.folders.push(f);
    folders.set(path, f);
    return f;
  };
  for (const p of presets) {
    const f = folder(folderOf(p));
    f.presets.push(p);
    for (let up: Folder | undefined = f; up; up = up.parent) up.count++;
  }
  const leaves: Folder[] = [];
  const walk = (f: Folder) => {
    if (f.presets.length) leaves.push(f);
    f.folders.forEach(walk);
  };
  walk(root);
  return { base, root, presets, textures, folders, leaves };
}

export function neighbor(list: readonly string[], current: string, by: number): string | undefined {
  const at = list.indexOf(current);
  if (at < 0) return list.at(by > 0 ? 0 : -1);
  return list[(((at + by) % list.length) + list.length) % list.length];
}

export function without(lib: Library, skipped: string[]): Library {
  const skip = new Set(skipped);
  const presets = lib.presets.filter((p) => !skip.has(p));
  return presets.length ? buildLibrary(presets, lib.textures, lib.base) : lib;
}

export async function loadLibrary(base = LIBRARY, all = false): Promise<Library> {
  let r: Response | undefined;
  for (let attempt = 0; attempt < 20; attempt++) {
    r = await fetch(`${base}/index.json${all ? "?all" : ""}`);
    if (r.status !== 503) break;
    await new Promise((done) => setTimeout(done, 3000));
  }
  if (!r?.ok) throw new Error(`preset library: ${r?.status ?? "no response"}`);
  const index: { presets: string[]; textures: string[] } = await r.json();
  return buildLibrary(index.presets, index.textures, base);
}

export function search(lib: Library, query: string, limit: number): { results: string[]; total: number } {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const results: string[] = [];
  let total = 0;
  for (const p of lib.presets) {
    const hay = p.toLowerCase();
    if (!words.every((w) => hay.includes(w))) continue;
    if (results.length < limit) results.push(p);
    total++;
  }
  return { results, total };
}
