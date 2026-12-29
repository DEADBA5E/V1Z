import { bright, type Color, type Colors, dim, luma, mix, parse } from "./colors";

const MOST_KNOWN = 4096;

export const rampOf = ([a, b]: Colors): Color[] => [[0, 0, 0], dim(bright(b), 0.6), bright(a), mix(bright(a), [1, 1, 1], 0.4)];

export function along(ramp: readonly Color[], level: number): Color {
  const at = Math.min(1, Math.max(0, level)) * (ramp.length - 1);
  const i = Math.min(ramp.length - 2, Math.floor(at));
  return mix(ramp[i], ramp[i + 1], at - i);
}

function readColor(probe: CanvasRenderingContext2D, css: string): [Color, number] {
  probe.fillStyle = css;
  const plain = probe.fillStyle;
  if (plain.startsWith("#")) return [parse(plain), 1];
  const [r, g, b, a = 1] = plain.match(/[\d.]+/g)!.map(Number);
  return [[r / 255, g / 255, b / 255], a];
}

export function tint(ctx: CanvasRenderingContext2D) {
  const known = new Map<string, string>();
  const probe = document.createElement("canvas").getContext("2d")!;
  let grade = 0;
  let painted = "";
  let ramp: Color[] = [];

  const recolor = (css: string) => {
    if (!grade) return css;
    let out = known.get(css);
    if (out) return out;
    const [own, alpha] = readColor(probe, css);
    const [r, g, b] = mix(own, along(ramp, luma(own)), grade).map((v) => Math.round(v * 255));
    out = `rgba(${r}, ${g}, ${b}, ${alpha})`;
    if (known.size >= MOST_KNOWN) known.clear();
    known.set(css, out);
    return out;
  };

  for (const style of ["fillStyle", "strokeStyle"] as const) {
    const { get, set } = Object.getOwnPropertyDescriptor(CanvasRenderingContext2D.prototype, style)!;
    Object.defineProperty(ctx, style, { get: () => get!.call(ctx), set: (v) => set!.call(ctx, typeof v === "string" ? recolor(v) : v) });
  }
  for (const make of ["createLinearGradient", "createRadialGradient"] as const) {
    const plain = ctx[make].bind(ctx) as (...at: number[]) => CanvasGradient;
    ctx[make] = (...at: number[]) => {
      const gradient = plain(...at);
      const stop = gradient.addColorStop.bind(gradient);
      gradient.addColorStop = (offset, css) => stop(offset, recolor(css));
      return gradient;
    };
  }

  return (colors: Colors, wanted: number) => {
    const key = [...colors, wanted].join();
    if (key === painted) return;
    [grade, painted, ramp] = [wanted, key, rampOf(colors)];
    known.clear();
  };
}
