import type { Cut, Draw } from "./cut";
import type { Reading } from "./reading";
import { type Hues, repaint, type Theme } from "./theme";
import { tint } from "./tint";

const CATCH_UP_MS = 30;
const JUMP_SECONDS = 1;
const FULL_FRAMES = new Set(["11-circular-well", "13-wave-packet", "20-gray-scott", "21-bz", "22-ink", "23-faraday", "25-crystallise", "wol-r5-9-pascal-pyramid"]);

interface Animation {
  context?: string | string[];
}

export interface SyncedFile {
  default: Animation;
  hues?: Hues;
  themes?: Theme[];
}

interface View {
  canvas: HTMLCanvasElement;
  ctx: CanvasRenderingContext2D | WebGL2RenderingContext;
  is2d: boolean;
  kind: string;
}

type Member = Reading & { choices: unknown; from: number; lanes: unknown };

export interface Kit {
  choiceSet(anim: Animation): unknown;
  laneSet(anim: Animation): unknown;
  paint(view: View, anim: Animation, t: number, reading: Member, shape: ReturnType<typeof shapeOf>, budget?: number): boolean;
}

function shapeOf({ height: h, width: w }: HTMLCanvasElement) {
  const frame = { h, w, x: 0, y: 0 };
  return { guides: [], h, keep: false, name: "screen", portrait: h > w * 1.5, safe: frame, subject: frame, w };
}

function seeThrough2d(ctx: CanvasRenderingContext2D) {
  const fillRect = ctx.fillRect.bind(ctx);
  ctx.fillRect = (x, y, w, h) => {
    const { height, width } = ctx.canvas;
    const backdrop = x <= 0 && y <= 0 && x + w >= width && y + h >= height && ctx.globalAlpha === 1 && typeof ctx.fillStyle === "string";
    if (!backdrop) fillRect(x, y, w, h);
  };
}

function seeThroughGl(gl: WebGL2RenderingContext) {
  const { ONE, ONE_MINUS_SRC_ALPHA } = gl;
  const [blend, clear] = [gl.blendFuncSeparate.bind(gl), gl.clearColor.bind(gl)];
  gl.blendFuncSeparate = (src, dst) => blend(src, dst, ONE, ONE_MINUS_SRC_ALPHA);
  gl.clearColor = () => clear(0, 0, 0, 0);
}

function viewOf(canvas: HTMLCanvasElement, anim: Animation): View {
  for (const kind of [anim.context ?? "2d"].flat()) {
    if (kind === "2d") {
      const ctx = canvas.getContext("2d");
      if (!ctx) continue;
      seeThrough2d(ctx);
      return { canvas, ctx, is2d: true, kind };
    }
    const ctx = canvas.getContext(kind, { alpha: true, antialias: false }) as WebGL2RenderingContext | null;
    if (!ctx) continue;
    seeThroughGl(ctx);
    return { canvas, ctx, is2d: false, kind };
  }
  throw new Error("no canvas context");
}

export function synced(name: string, kit: Kit, { default: anim, hues = {}, themes }: SyncedFile): Cut {
  const themed = themes && repaint(themes, hues);
  const open = (canvas: HTMLCanvasElement): Draw => {
    const view = viewOf(canvas, anim);
    const recolor = themed ?? tint(view.ctx as CanvasRenderingContext2D);
    let last = 0;
    let member: Member | undefined;
    let source: Reading | undefined;
    return ({ colors, grade, reading, time }) => {
      recolor(colors, grade);
      const jumped = time < last - 0.05 || time > last + JUMP_SECONDS;
      if (!member || jumped || reading !== source) member = { ...reading, choices: kit.choiceSet(anim), from: time, lanes: kit.laneSet(anim) };
      [last, source] = [time, reading];
      if (!kit.paint(view, anim, time, member, shapeOf(canvas), CATCH_UP_MS)) return false;
    };
  };
  return { open, strength: FULL_FRAMES.has(name) ? 0.5 : 1 };
}
