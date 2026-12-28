import { buildLibrary, CUTS } from "../library";
import { CUT_NAMES } from "./catalog";

export { Bag } from "./bag";
export { CUT_NAMES, cutTitle } from "./catalog";
export { CutLayer } from "./layer";

export const DEFAULT_CUT_OPACITY = 0.8;

export const cutLibrary = () => buildLibrary([...CUT_NAMES], [], CUTS);
