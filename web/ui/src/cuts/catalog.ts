import type { Cut } from "./cut";
import { type Kit, synced, type SyncedFile } from "./synced";

const own = import.meta.glob<{ default: Cut }>("../../../../ui/cuts/*.ts");
const files = import.meta.glob<SyncedFile>("../../../../ui/cuts/*.js");
const kits = import.meta.glob<Kit>("../../../../ui/cuts/kit/kit.js");
const thumbs = import.meta.glob<string>("../../../../ui/cuts/thumbs/*.jpg", { eager: true, import: "default", query: "?url" });

const nameIn = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.\w+$/, "");
const byName = <T>(found: Record<string, T>) => Object.entries(found).map(([path, v]) => [nameIn(path), v] as const);

const loaders = new Map<string, () => Promise<Cut>>([
  ...byName(own).map(([name, load]) => [name, async () => (await load()).default] as const),
  ...byName(files).map(([name, load]) => [name, async () => synced(name, ...(await Promise.all([Object.values(kits)[0]!(), load()])))] as const),
]);
const loaded = new Map<string, Promise<Cut>>();
const pictures = new Map(byName(thumbs));

export const CUT_NAMES: readonly string[] = [...loaders.keys()].sort((a, b) => a.localeCompare(b, "en", { numeric: true }));

export const cutThumb = (name: string) => pictures.get(name) ?? "";

export const cutTitle = (name: string) => name.replace(/^(wol-r\d+-)?\d+-/, "").replaceAll("-", " ");

let packed: (name: string) => Promise<string | null> = async () => null;

export const usePacks = (find: typeof packed) => {
  packed = find;
};

const fromPack = (url: string, name: string) => async () => {
  const [kit, file] = await Promise.all([Object.values(kits)[0]!(), import(/* @vite-ignore */ url) as Promise<SyncedFile | { default: Cut }>]);
  return "open" in file.default ? file.default : synced(name, kit, file as SyncedFile);
};

export async function loadCut(name: string): Promise<Cut> {
  const url = await packed(name).catch(() => null);
  const load = url ? fromPack(url, name) : loaders.get(name);
  if (!load) throw new Error("no such cut");
  const key = url ?? name;
  let cut = loaded.get(key);
  if (!cut) {
    cut = load();
    loaded.set(key, cut);
    cut.catch(() => loaded.delete(key));
  }
  return cut;
}
