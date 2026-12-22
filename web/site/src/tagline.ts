const ART_FRAME = 0.88;
const MAX_WIDTH = 2048;

export const THEMES: Record<string, { glow: string; fill: string[] }> = {
  neon: { glow: "#3a0a4f", fill: ["#ff3d9a", "#8b5cff", "#3de0ff"] },
  sunset: { glow: "#4a0d1e", fill: ["#ff3d6e", "#ff8a3d", "#ffd23d"] },
  acid: { glow: "#002a3a", fill: ["#00b3ff", "#1affb2", "#c6ff1a"] },
};

export interface Tagline {
  name: string;
  png: () => Promise<Uint8Array>;
}

function draw(stage: HTMLElement, heading: HTMLElement, theme?: string): HTMLCanvasElement {
  const box = stage.getBoundingClientRect();
  const scale = Math.min(window.devicePixelRatio || 1, MAX_WIDTH / (box.width * ART_FRAME));
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(box.width * ART_FRAME * scale);
  canvas.height = Math.round(box.height * ART_FRAME * scale);
  const ctx = canvas.getContext("2d")!;
  ctx.scale(scale, scale);
  ctx.translate(-box.width * ((1 - ART_FRAME) / 2), -box.height * ((1 - ART_FRAME) / 2));
  const css = getComputedStyle(heading);
  ctx.font = `${css.fontWeight} ${css.fontSize} ${css.fontFamily}`;
  ctx.textBaseline = "alphabetic";
  const colors = theme ? THEMES[theme] : undefined;
  if (colors) {
    const h = heading.getBoundingClientRect();
    const fill = ctx.createLinearGradient(h.left - box.left, h.top - box.top, h.right - box.left, h.bottom - box.top);
    colors.fill.forEach((c, i) => fill.addColorStop(i / (colors.fill.length - 1), c));
    ctx.fillStyle = fill;
    ctx.shadowColor = colors.glow;
  } else {
    ctx.fillStyle = "#fff";
    ctx.shadowColor = "rgb(0 0 0 / 0.45)";
  }
  ctx.shadowBlur = 28 * scale;
  const metrics = ctx.measureText("VJ");
  const ascent = metrics.fontBoundingBoxAscent;
  const height = ascent + metrics.fontBoundingBoxDescent;
  const walker = document.createTreeWalker(heading, NodeFilter.SHOW_TEXT);
  const range = document.createRange();
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = node.textContent ?? "";
    for (const m of text.matchAll(/\S+/g)) {
      range.setStart(node, m.index);
      range.setEnd(node, m.index + m[0].length);
      const r = range.getBoundingClientRect();
      ctx.fillText(m[0], r.left - box.left, r.top - box.top + (r.height - height) / 2 + ascent);
    }
  }
  return canvas;
}

export async function tagline(stage: HTMLElement, heading: HTMLElement, theme?: string): Promise<Tagline> {
  await document.fonts.ready;
  const canvas = draw(stage, heading, theme);
  return {
    name: `tagline-${theme ?? "off"}-${canvas.width}x${canvas.height}`,
    png: async () => {
      const blob = await new Promise<Blob | null>((ok) => canvas.toBlob(ok, "image/png"));
      return new Uint8Array(await blob!.arrayBuffer());
    },
  };
}
