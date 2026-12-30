import { buildLibrary, type Library, loadLibrary, without } from "@v1z/ui";

export interface Playable {
  lib: Library;
  every: string[];
  skipped: string[];
}

export async function loadPlayable(all: boolean): Promise<Playable> {
  const none = { native: [] as string[], skipped: [] as string[] };
  const [presets, scenes] = await Promise.all([loadLibrary(), fetch(`${import.meta.env.BASE_URL}milkdrop/scenes.json`).then((r) => (r.ok ? (r.json() as Promise<typeof none>) : none)).catch(() => none)]);
  const skipped = all ? [] : scenes.skipped;
  const full = buildLibrary([...presets.presets, ...scenes.native], presets.textures, presets.base);
  return { lib: without(full, skipped), every: full.presets, skipped };
}
