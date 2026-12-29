import type { Controller } from "../controller";
import { loadCut } from "./catalog";
import { ColorFade } from "./colors";
import type { Cut, Draw } from "./cut";
import { BeatClock, hear, momentAt, type Reading, readingOf, sourceOf, trackBpm } from "./reading";

const FADE_MS = 500;
const SLOW_MS = 45;
const WARM_FRAMES = 15;
const JUDGED_FRAMES = 60;
const STYLE: Partial<CSSStyleDeclaration> = { height: "100%", inset: "0", opacity: "0", pointerEvents: "none", position: "absolute", transition: `opacity ${FADE_MS}ms`, width: "100%" };

interface Showing {
  canvas: HTMLCanvasElement;
  cut: Cut;
  draw: Draw;
  frames: number;
  name: string;
  spent: number;
}

export interface Options {
  fps: number;
  place(canvas: HTMLCanvasElement): void;
  report(text: string): void;
  size(detail: number): [width: number, height: number];
}

function close({ canvas }: Showing) {
  canvas.style.opacity = "0";
  setTimeout(() => {
    canvas.remove();
    canvas.getContext("webgl2")?.getExtension("WEBGL_lose_context")?.loseContext();
  }, FADE_MS);
}

export class CutLayer {
  private clock = new BeatClock();
  private colors = new ColorFade();
  private drawn = 0;
  private reading?: Reading;
  private running = false;
  private showing?: Showing;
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
    const cut = await loadCut(name);
    if (name !== this.wanted) return;
    const canvas = document.createElement("canvas");
    Object.assign(canvas.style, STYLE);
    this.fit(canvas, cut);
    this.replace({ canvas, cut, draw: cut.open(canvas), frames: 0, name, spent: 0 });
    if (this.running) return;
    this.running = true;
    requestAnimationFrame(this.tick);
  }

  private tick = (now: number) => {
    if (!this.showing) {
      this.running = false;
      return;
    }
    requestAnimationFrame(this.tick);
    if (now - this.drawn < 1000 / (this.showing.cut.fps ?? this.options.fps) - 4) return;
    this.drawn = now;
    this.draw(this.showing, now);
  };

  private replace(next: Showing | undefined) {
    if (this.showing) close(this.showing);
    this.showing = next;
    if (next) this.options.place(next.canvas);
  }

  private fade() {
    const { showing } = this;
    if (showing?.frames) showing.canvas.style.opacity = String(Math.min(1, this.ctl.state.cut_opacity * (showing.cut.strength ?? 1)));
  }

  private fit(canvas: HTMLCanvasElement, { detail = 1 }: Cut) {
    const [width, height] = this.options.size(detail);
    if (width !== canvas.width || height !== canvas.height) Object.assign(canvas, { height, width });
  }

  private draw(showing: Showing, now: number) {
    const s = this.ctl.state;
    const source = sourceOf(s);
    if (source !== this.source || !this.reading) {
      this.source = source;
      this.reading = readingOf(s);
    }
    const time = this.clock.at(s.playhead, trackBpm(s), now);
    this.fit(showing.canvas, showing.cut);
    const began = performance.now();
    try {
      const frame = { ...momentAt(this.reading, time), colors: this.colors.at(s.colors ?? [], now), grade: s.art_grade, reading: this.reading, time };
      if (showing.draw(frame) === false) return;
    } catch (e) {
      return this.fail(showing.name, e);
    }
    this.judge(showing, performance.now() - began);
  }

  private judge(showing: Showing, ms: number) {
    if (!showing.frames++) this.fade();
    if (showing.frames <= WARM_FRAMES || showing.frames > WARM_FRAMES + JUDGED_FRAMES) return;
    showing.spent += ms;
    if (showing.frames < WARM_FRAMES + JUDGED_FRAMES) return;
    const mean = showing.spent / JUDGED_FRAMES;
    if (mean > SLOW_MS) this.fail(showing.name, `${mean.toFixed(0)} ms a frame`);
  }

  private fail(name: string, why: unknown) {
    this.options.report(`${name}: ${why instanceof Error ? why.message : String(why)}`);
    this.ctl.send({ action: "cut.skip", value: name });
    if (this.showing?.name === name) this.replace(undefined);
  }
}
