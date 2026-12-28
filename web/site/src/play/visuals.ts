import { Bz, Liquid, Turing } from "./deadsh0w/liquid";
import { randomSeed } from "./deadsh0w/random";
import { E8, Landscape, Loom, Sand, Wave } from "./deadsh0w/sketches";
import { Strokes } from "./deadsh0w/strokes";
import type { Layer } from "./layers";
import { Rings } from "./rings";
import { SandPlate } from "./sayless/sandPlate";

export const visuals: Record<string, () => Layer> = {
  BZ: () => new Liquid(new Bz(randomSeed())),
  Turing: () => new Liquid(new Turing(randomSeed())),
  Loom: () => new Strokes(new Loom()),
  Wave: () => new Strokes(new Wave()),
  Sand: () => new Strokes(new Sand(randomSeed())),
  SandPlate: () => new Strokes(new SandPlate(randomSeed())),
  Landscape: () => new Strokes(new Landscape(randomSeed())),
  E8: () => new Strokes(new E8(randomSeed())),
  Rings: () => new Rings(),
};
