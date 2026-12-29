import { type Color, mix } from "./colors";
import type { Cut, Frame } from "./cut";
import { type Beat, pulse } from "./pulse";

const DESIGN_HEIGHT = 1080;

export interface Page extends Frame, Beat {
  ctx: CanvasRenderingContext2D;
  height: number;
  scale: number;
  width: number;
  ink(own: Color, cover: Color, alpha?: number): string;
}

export const sketch = (start: () => (page: Page) => void): Cut => ({
  open(canvas) {
    const ctx = canvas.getContext("2d");
    if (!ctx) throw new Error("no 2D canvas");
    const [beat, draw] = [pulse(), start()];
    return (frame) => {
      const { height, width } = canvas;
      const ink: Page["ink"] = (own, cover, alpha = 1) => `rgb(${mix(own, cover, frame.grade).map((v) => Math.round(v * 255)).join(" ")} / ${alpha})`;
      ctx.clearRect(0, 0, width, height);
      draw({ ...frame, ...beat(frame), ctx, height, ink, scale: Math.max(1, Math.min(width, height) / DESIGN_HEIGHT), width });
    };
  },
});
