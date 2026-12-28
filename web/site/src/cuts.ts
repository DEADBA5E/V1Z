import { buildLibrary } from "@v1z/ui/library";

export const CUTS = [
  "BZ",
  "Turing",
  "Loom",
  "Wave",
  "Sand",
  "SandPlate",
  "Landscape",
  "E8",
  "BurnBorders",
  "Seismograph",
  "Orrery",
  "Desk",
  "Bands3D",
  "LevelOfDetail",
  "ChaosSine",
  "Marbling",
  "Faraday",
  "Strip",
  "Rings",
] as const;

export const cutLibrary = () => buildLibrary([...CUTS], [], "/posters/cuts");
