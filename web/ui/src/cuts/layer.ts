import type { Controller } from "../controller";
import { loadCut } from "./catalog";
import { BeatClock, hear, type Reading, readingOf, sourceOf, trackBpm } from "./reading";

const FADE_MS = 500;
const CATCH_UP_MS = 30;
const JUMP_SECONDS = 1;
const SLOW_MS = 45;
const WARM_FRAMES = 15;
const JUDGED_FRAMES = 60;
const FULL_FRAME = 0.5;
const FULL_FRAMES = new Set(["11-circular-well", "13-wave-packet", "20-gray-scott", "21-bz", "22-ink", "23-faraday", "25-crystallise", "wol-r5-9-pascal-pyramid"]);
const STYLE: Partial<CSSStyleDeclaration> = { height: "100%", inset: "0", opacity: "0", pointerEvents: "none", position: "absolute", transition: `opacity ${FADE_MS}ms`, width: "100%" };

export interface Animation {
  context?: string | string[];
}

interface View {
  canvas: HTMLCanvasElement;
  ctx: CanvasRenderingContext2D | WebGL2RenderingContext;
  is2d: boolean;
  kind: string;
}

type Member = Reading & { choices: unknown; from: number; lanes: unknown };
type Shape = ReturnType<typeof shapeOf>;

export interface Kit {
  choiceSet(anim: Animation): unknown;
  laneSet(anim: Animation): unknown;
  paint(view: View, anim: Animation, t: number, reading: Member, shape: Shape, budget?: number): boolean;
}

interface Cut {
  anim: Animation;
  frames: number;
  kit: Kit;
  member?: Member;
  name: string;
  shape: Shape;
  spent: number;
  t: number;
  view: View;
}

export interface Options {
  fps: number;
  place(canvas: HTMLCanvasElement): void;
  report(text: string): void;
  size(): [width: number, height: number];
}

function shapeOf([w, h]: [number, number]) {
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

function open(anim: Animation, { h, w }: Shape): View {
  const canvas = Object.assign(document.createElement("canvas"), { height: h, width: w });
  Object.assign(canvas.style, STYLE);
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

function close({ view: { canvas, ctx, is2d } }: Cut) {
  canvas.style.opacity = "0";
  setTimeout(() => {
    canvas.remove();
    if (!is2d) (ctx as WebGL2RenderingContext).getExtension("WEBGL_lose_context")?.loseContext();
  }, FADE_MS);
}

export class CutLayer {
  private clock = new BeatClock();
  private cut?: Cut;
  private drawn = 0;
  private reading?: Reading;
  private running = false;
  private source = "";
  private wanted = "";

  constructor(
    private ctl: Controller,
    private options: Options,
  ) {
    ctl.subscribe(() => this.update());
    ctl.telemetry?.((t) => this.reading && hear(this.reading, this.clock.t, t));
    this.update();
  }

  private update() {
    const { cut, cut_opacity } = this.ctl.state;
    const name = cut_opacity > 0 ? (cut ?? "") : "";
    if (name !== this.wanted) {
      this.wanted = name;
      this.show(name).catch((e) => this.fail(name, e));
    }
    this.fade();
  }

  private async show(name: string) {
    if (!name) return this.replace(undefined);
    const [kit, anim] = await loadCut(name);
    if (name !== this.wanted) return;
    const shape = shapeOf(this.options.size());
    this.replace({ anim, frames: 0, kit, name, shape, spent: 0, t: 0, view: open(anim, shape) });
    if (this.running) return;
    this.running = true;
    requestAnimationFrame(this.tick);
  }

  private tick = (now: number) => {
    if (!this.cut) {
      this.running = false;
      return;
    }
    requestAnimationFrame(this.tick);
    if (now - this.drawn < 1000 / this.options.fps - 4) return;
    this.drawn = now;
    this.draw(this.cut, now);
  };

  private replace(next: Cut | undefined) {
    if (this.cut) close(this.cut);
    this.cut = next;
    if (next) this.options.place(next.view.canvas);
  }

  private fade() {
    const { cut } = this;
    if (cut?.frames) cut.view.canvas.style.opacity = String(this.ctl.state.cut_opacity * (FULL_FRAMES.has(cut.name) ? FULL_FRAME : 1));
  }

  private fit(cut: Cut) {
    const [w, h] = this.options.size();
    if (w === cut.shape.w && h === cut.shape.h) return;
    cut.shape = shapeOf([w, h]);
    Object.assign(cut.view.canvas, { height: h, width: w });
  }

  private draw(cut: Cut, now: number) {
    const s = this.ctl.state;
    const { anim, kit } = cut;
    const source = sourceOf(s);
    if (source !== this.source || !this.reading) {
      this.source = source;
      this.reading = readingOf(s);
      cut.member = undefined;
    }
    const t = this.clock.at(s.playhead, trackBpm(s), now);
    const jumped = t < cut.t - 0.05 || t > cut.t + JUMP_SECONDS;
    if (!cut.member || jumped) cut.member = { ...this.reading, choices: kit.choiceSet(anim), from: t, lanes: kit.laneSet(anim) };
    cut.t = t;
    this.fit(cut);
    const began = performance.now();
    try {
      if (!kit.paint(cut.view, anim, t, cut.member, cut.shape, CATCH_UP_MS)) return;
    } catch (e) {
      return this.fail(cut.name, e);
    }
    this.judge(cut, performance.now() - began);
  }

  private judge(cut: Cut, ms: number) {
    if (!cut.frames++) this.fade();
    if (cut.frames <= WARM_FRAMES || cut.frames > WARM_FRAMES + JUDGED_FRAMES) return;
    cut.spent += ms;
    if (cut.frames < WARM_FRAMES + JUDGED_FRAMES) return;
    const mean = cut.spent / JUDGED_FRAMES;
    if (mean > SLOW_MS) this.fail(cut.name, `${mean.toFixed(0)} ms a frame`);
  }

  private fail(name: string, why: unknown) {
    this.options.report(`${name}: ${why instanceof Error ? why.message : String(why)}`);
    this.ctl.send({ action: "cut.skip", value: name });
    if (this.cut?.name === name) this.replace(undefined);
  }
}
