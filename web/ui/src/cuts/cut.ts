import type { Color } from "./colors";
import type { Reading } from "./reading";

export interface Frame {
  time: number;
  beat: number;
  drop: number;
  bass: number;
  mid: number;
  treble: number;
  colors: readonly [Color, Color, Color];
  grade: number;
  reading: Reading;
}

export type Draw = (frame: Frame) => void | false;

export interface Cut {
  open(canvas: HTMLCanvasElement): Draw;
  detail?: number;
  fps?: number;
  strength?: number;
}
