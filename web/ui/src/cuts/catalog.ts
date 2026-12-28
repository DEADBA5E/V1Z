import type { Animation, Kit } from "./layer";

const files = import.meta.glob<{ default: Animation }>("../../cuts/*.js");
const kits = import.meta.glob<Kit>("../../cuts/kit/kit.js");
const thumbs = import.meta.glob<string>("../../cuts/thumbs/*.jpg", { eager: true, import: "default", query: "?url" });

const nameIn = (path: string) => path.slice(path.lastIndexOf("/") + 1).replace(/\.\w+$/, "");
const byName = new Map(Object.entries(files).map(([path, load]) => [nameIn(path), load]));
const pictures = new Map(Object.entries(thumbs).map(([path, url]) => [nameIn(path), url]));

export const CUT_NAMES: readonly string[] = [...byName.keys()].sort((a, b) => a.localeCompare(b, "en", { numeric: true }));

export const cutThumb = (name: string) => pictures.get(name) ?? "";

export const cutTitle = (name: string) => name.replace(/^(wol-r\d+-)?\d+-/, "").replaceAll("-", " ");

export async function loadCut(name: string): Promise<[Kit, Animation]> {
  const file = byName.get(name);
  if (!file) throw new Error("no such cut");
  const [kit, { default: anim }] = await Promise.all([Object.values(kits)[0]!(), file()]);
  return [kit, anim];
}
