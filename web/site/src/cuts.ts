import { buildLibrary } from "@v1z/ui/library";

export const CUTS = ["BZ", "Turing", "Loom", "Wave", "Sand", "Landscape", "E8", "Rings"] as const;

export const cutLibrary = () => buildLibrary([...CUTS], [], "/posters/cuts");
