// The cut layer with transitions, for the droid's display page. It draws the
// same single cut V1Z's layer does (fit, strength, the slow-cut report, the
// cut text from globalThis.CUT_TEXT, the palette colour through V1Z's
// ColorFade), and on a cut change it keeps BOTH the outgoing and the incoming
// cut drawing for the whole length of a transition, then drops the outgoing
// canvas and GL context the moment the transition ends.
//
// It imports V1Z's cut runtime (catalog/loadCut, reading/BeatClock and
// momentAt, the controller state, the ColorFade) and the shared transition
// math in transition.js.

import type { Controller } from "@v1z/ui";
import type { Cut, Draw, Frame } from "@v1z/ui";
import type { State } from "@v1z/ui/gen/protocol";
import { loadCut } from "@v1z/ui/cuts/catalog";
import { ColorFade } from "@v1z/ui/cuts/colors";
import { BeatClock, hear, momentAt, readingOf, sourceOf, trackBpm, type Reading } from "@v1z/ui/cuts/reading";
import {
  FALLBACK_BPM,
  LENGTHS,
  TRANSITIONS,
  flashAlpha,
  incomingLive,
  incomingMask,
  incomingOpacity,
  lengthBeats,
  outgoingAlpha,
  outgoingLive,
} from "../../ui/cuts/harness/transition.js";

const SLOW_MS = 45;
const WARM_FRAMES = 15;
const JUDGED_FRAMES = 60;
const STYLE: Partial<CSSStyleDeclaration> = {
  height: "100%", inset: "0", opacity: "0", pointerEvents: "none",
  position: "absolute", width: "100%",
};

interface Showing {
  canvas: HTMLCanvasElement;
  cut: Cut;
  draw: Draw;
  frames: number;
  name: string;
  placed: boolean;
  spent: number;
}

interface Transition {
  kind: string;
  length: string;
  t0: number;
  wall0: number;
}

// What the page shows, bottom to top: a cut's canvas, or the white burst.
export interface Layer {
  alpha: number;
  canvas?: HTMLCanvasElement;
  mask?: { kind: string; p: number };
}

export interface Options {
  fps: number;
  drawn?(layers: Layer[]): void;
  place(el: HTMLElement): void;
  report(text: string): void;
  size(detail: number): [width: number, height: number];
}

function close({ canvas }: Showing) {
  canvas.remove();
  canvas.getContext("webgl2")?.getExtension("WEBGL_lose_context")?.loseContext();
}

export class CutLayer {
  private clock = new BeatClock();
  private colors = new ColorFade();
  private current?: Showing;
  private leaving?: Showing;
  private transition?: Transition;
  private flash?: HTMLElement;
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
      void this.beginChange(name);
    }
    this.apply();
  }

  private async beginChange(name: string) {
    // The outgoing keeps drawing while the transition's settings arrive.
    const tr = await this.readTransition();
    if (name !== this.wanted) return;
    const now = performance.now();
    // A change that lands while the last one is still crossing: the cut that
    // was already leaving is dropped here, or its canvas would stay on the
    // page for good, frozen on its last frame.
    if (this.leaving) close(this.leaving);
    this.leaving = this.current;
    this.current = undefined;
    this.transition = {
      kind: tr.kind,
      length: tr.length,
      t0: this.clock.at(this.ctl.state.playhead, trackBpm(this.ctl.state), now),
      wall0: now,
    };
    if (tr.kind === "flash") this.flashOn();
    if (name) this.show(name).catch((e) => this.fail(name, e));
    if (this.running) return;
    this.running = true;
    requestAnimationFrame(this.tick);
  }

  private async readTransition(): Promise<{ kind: string; length: string }> {
    try {
      const r = await fetch("/api/cut-transition");
      const j = await r.json();
      if (TRANSITIONS.includes(j.transition) && LENGTHS.includes(j.length)) {
        return { kind: j.transition, length: j.length };
      }
    } catch (_) {}
    return { kind: "fade", length: "1 bar" };
  }

  private async show(name: string) {
    if (!name) return;
    const cut = await loadCut(name);
    if (name !== this.wanted) return;
    const canvas = document.createElement("canvas");
    Object.assign(canvas.style, STYLE);
    this.fit(canvas, cut);
    const showing: Showing = {
      canvas, cut, draw: cut.open(canvas), frames: 0, name, placed: false, spent: 0,
    };
    if (this.current) close(this.current);
    this.current = showing;
    // every transition but the hard cut places the incoming at once
    if (this.transition?.kind !== "cut") this.place(showing);
    if (this.running) return;
    this.running = true;
    requestAnimationFrame(this.tick);
  }

  private place(showing: Showing) {
    if (showing.placed) return;
    showing.placed = true;
    this.options.place(showing.canvas);
    // the white burst stays on top of the incoming cut
    if (this.flash) this.options.place(this.flash);
  }

  private flashOn() {
    if (this.flash) return;
    const el = document.createElement("div");
    Object.assign(el.style, {
      background: "#fff", inset: "0", opacity: "1", pointerEvents: "none", position: "absolute",
    });
    this.flash = el;
    this.options.place(el);
  }

  private flashOff() {
    if (this.flash) {
      this.flash.remove();
      this.flash = undefined;
    }
  }

  private tick = (now: number) => {
    if (!this.current && !this.leaving && !this.transition) {
      this.running = false;
      this.options.drawn?.([]);
      return;
    }
    requestAnimationFrame(this.tick);
    if (now - this.drawn < 1000 / this.options.fps - 4) return;
    this.drawn = now;
    this.step(now);
  };

  private step(now: number) {
    const s = this.ctl.state;
    const time = this.clock.at(s.playhead, trackBpm(s), now);
    const colors = this.colors.at(s.colors ?? [], now);
    let p: number | undefined;
    if (this.transition) {
      const tr = this.transition;
      p = this.progress(tr, s, now, time);
      if (this.current && !this.current.placed && incomingLive(tr.kind, p)) this.place(this.current);
      if (this.leaving && !outgoingLive(tr.kind, p)) {
        close(this.leaving);
        this.leaving = undefined;
      }
      if (p >= 1) {
        // the crossing is over: nothing of the outgoing cut outlives it
        if (this.leaving) {
          close(this.leaving);
          this.leaving = undefined;
        }
        this.transition = undefined;
        this.flashOff();
      }
    } else if (this.current && !this.current.placed) {
      this.place(this.current);
    }
    if (this.leaving) this.drawCut(this.leaving, now, time, colors);
    if (this.current) this.drawCut(this.current, now, time, colors);
    this.apply(p);
    this.options.drawn?.(this.layers(p ?? 1));
  }

  private layers(p: number): Layer[] {
    const strength = Math.min(1, this.ctl.state.cut_opacity);
    const kind = this.transition?.kind ?? "";
    const layer = (s: Showing, alpha: number): Layer => ({ alpha: strength * (s.cut.strength ?? 1) * alpha, canvas: s.canvas });
    const out: Layer[] = [];
    if (this.leaving) out.push(layer(this.leaving, this.transition ? outgoingAlpha(kind, p) : 0));
    if (this.current?.placed) {
      const mask = incomingMask(kind, p) ? { kind, p } : undefined;
      out.push({ ...layer(this.current, this.transition ? incomingOpacity(kind, p) : 1), mask });
    }
    if (this.flash) out.push({ alpha: flashAlpha(kind, p) });
    return out;
  }

  private progress(tr: Transition, s: State, now: number, time: number): number {
    const bpm = trackBpm(s);
    const len = 60 / bpm;
    const beats = lengthBeats(tr.length);
    if (tr.kind === "cut") {
      if (!s.playhead.beat) return 1; // no beat: the hard cut is at once
      const step = len * beats;
      const cutAt = (Math.floor(tr.t0 / step) + 1) * step;
      return clamp((time - tr.t0) / Math.max(1e-6, cutAt - tr.t0), 0, 1);
    }
    if (s.playhead.beat) {
      return clamp((time - tr.t0) / (len * beats), 0, 1);
    }
    // no beat: the length on the wall clock
    const dur = (60 / FALLBACK_BPM) * beats;
    return clamp((now - tr.wall0) / dur, 0, 1);
  }

  private drawCut(showing: Showing, now: number, time: number, colors: Frame["colors"]) {
    const s = this.ctl.state;
    const source = sourceOf(s);
    if (source !== this.source || !this.reading) {
      this.source = source;
      this.reading = readingOf(s);
    }
    this.fit(showing.canvas, showing.cut);
    const began = performance.now();
    try {
      const frame: Frame = {
        ...momentAt(this.reading, time),
        colors,
        grade: s.art_grade,
        reading: this.reading,
        time,
      };
      if (showing.draw(frame) === false) return;
    } catch (e) {
      return this.fail(showing.name, e);
    }
    this.judge(showing, performance.now() - began);
  }

  private judge(showing: Showing, ms: number) {
    showing.frames++;
    if (showing.frames <= WARM_FRAMES || showing.frames > WARM_FRAMES + JUDGED_FRAMES) return;
    showing.spent += ms;
    if (showing.frames < WARM_FRAMES + JUDGED_FRAMES) return;
    const mean = showing.spent / JUDGED_FRAMES;
    if (mean > SLOW_MS) this.fail(showing.name, `${mean.toFixed(0)} ms a frame`);
  }

  private fit(canvas: HTMLCanvasElement, { detail = 1 }: Cut) {
    const [width, height] = this.options.size(detail);
    if (width !== canvas.width || height !== canvas.height) {
      Object.assign(canvas, { height, width });
    }
  }

  private apply(p?: number) {
    const strength = Math.min(1, this.ctl.state.cut_opacity);
    const factor = (showing: Showing) => strength * (showing.cut.strength ?? 1);
    if (this.leaving) {
      const o = this.transition ? outgoingAlpha(this.transition.kind, p ?? 0) : 0;
      this.leaving.canvas.style.opacity = String(factor(this.leaving) * o);
      this.leaving.canvas.style.maskImage = "none";
      this.leaving.canvas.style.webkitMaskImage = "none";
    }
    if (this.current) {
      const kind = this.transition?.kind ?? "fade";
      const o = this.transition ? incomingOpacity(kind, p ?? 0) : 1;
      this.current.canvas.style.opacity = String(factor(this.current) * o);
      const mask = this.transition ? incomingMask(kind, p ?? 0) : "";
      this.current.canvas.style.maskImage = mask || "none";
      this.current.canvas.style.webkitMaskImage = mask || "none";
    }
    if (this.flash) {
      this.flash.style.opacity = String(this.transition ? flashAlpha(this.transition.kind, p ?? 0) : 0);
    }
  }

  private fail(name: string, why: unknown) {
    this.options.report(`${name}: ${why instanceof Error ? why.message : String(why)}`);
    this.ctl.send({ action: "cut.skip", value: name });
    if (this.current?.name === name) {
      close(this.current);
      this.current = undefined;
      this.wanted = "";
    }
    if (this.leaving?.name === name) {
      close(this.leaving);
      this.leaving = undefined;
    }
    this.apply();
  }
}

function clamp(v: number, lo: number, hi: number) {
  return v < lo ? lo : v > hi ? hi : v;
}
