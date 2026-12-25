import { type Library, loadLibrary, trustedLibrary } from "@v1z/ui";

export async function loadPlayable(all: boolean): Promise<{ lib: Library; every: Set<string> }> {
  const [full, trusted] = await Promise.all([
    loadLibrary(),
    all ? [] : fetch(`${import.meta.env.BASE_URL}milkdrop/trusted.json`).then((r) => (r.ok ? (r.json() as Promise<unknown>) : [])).then((t) => (Array.isArray(t) ? (t as string[]) : []), () => []),
  ]);
  return { lib: trustedLibrary(full, trusted), every: new Set(full.presets) };
}
