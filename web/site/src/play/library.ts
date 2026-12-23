import { encodePath } from "../viz";

export interface Folder {
  path: string;
  name: string;
  parent?: Folder;
  folders: Folder[];
  presets: string[];
  count: number;
}

export interface Library {
  root: Folder;
  presets: string[];
  textures: string[];
  folders: Map<string, Folder>;
  leaves: Folder[];
}

export const presetUrl = (p: string) => `/library/presets/${encodePath(p)}.milk`;
export const thumbUrl = (p: string) => `/library/thumbs/${encodePath(p)}.jpg`;
export const textureUrl = (t: string) => `/library/textures/${encodeURIComponent(t)}`;
export const folderOf = (p: string) => p.slice(0, Math.max(0, p.lastIndexOf("/")));
export const nameOf = (p: string) => p.slice(p.lastIndexOf("/") + 1);

export async function loadLibrary(): Promise<Library> {
  let r: Response | undefined;
  for (let attempt = 0; attempt < 20; attempt++) {
    r = await fetch("/library/index.json");
    if (r.status !== 503) break;
    await new Promise((done) => setTimeout(done, 3000));
  }
  if (!r?.ok) throw new Error(`preset library: ${r?.status ?? "no response"}`);
  const index: { presets: string[]; textures: string[] } = await r.json();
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
  for (const p of index.presets) {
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
  return { root, presets: index.presets, textures: index.textures, folders, leaves };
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
