import { maskEdge } from "../../ui/cuts/harness/transition.js";
import type { Layer } from "./layer";

function masked(ctx: CanvasRenderingContext2D, { kind, p }: NonNullable<Layer["mask"]>) {
  const { height: h, width: w } = ctx.canvas;
  const [from, to] = maskEdge(p);
  const gradient = kind === "wipe" ? ctx.createLinearGradient(0, 0, w, 0) : ctx.createRadialGradient(w / 2, h / 2, 0, w / 2, h / 2, Math.hypot(w, h) / 2);
  const stops = to <= 0 ? [[0, "transparent"]] : from >= 1 ? [[0, "#000"]] : [[from, "#000"], [to, "transparent"]];
  for (const [at, color] of stops as [number, string][]) gradient.addColorStop(at, color);
  ctx.globalAlpha = 1;
  ctx.globalCompositeOperation = "destination-in";
  ctx.fillStyle = gradient;
  ctx.fillRect(0, 0, w, h);
  ctx.globalCompositeOperation = "source-over";
}

function context(width: number, height: number, options?: CanvasRenderingContext2DSettings) {
  return Object.assign(document.createElement("canvas"), { height, width }).getContext("2d", options)!;
}

// For a system that cannot draw this page into the show (iOS): lay the cuts
// over each other here and send the finished frame to the app, one at a time.
export function sender(width: number, height: number, key: string) {
  const out = context(width, height, { willReadFrequently: true });
  const scratch = context(width, height);
  const message = new Uint8Array(4 + width * height * 4);
  new DataView(message.buffer).setUint16(0, width, true);
  new DataView(message.buffer).setUint16(2, height, true);
  let ready = false;
  let latest: Layer[] | undefined;
  let socket: WebSocket;

  const send = (layers: Layer[]) => {
    latest = undefined;
    ready = false;
    out.clearRect(0, 0, width, height);
    for (const { alpha, canvas, mask } of layers) {
      if (!canvas) {
        out.globalAlpha = alpha;
        out.fillStyle = "#fff";
        out.fillRect(0, 0, width, height);
        continue;
      }
      let source = canvas;
      if (mask) {
        scratch.clearRect(0, 0, width, height);
        scratch.drawImage(canvas, 0, 0, width, height);
        masked(scratch, mask);
        source = scratch.canvas;
      }
      out.globalAlpha = alpha;
      out.drawImage(source, 0, 0, width, height);
    }
    message.set(out.getImageData(0, 0, width, height).data, 4);
    socket.send(message);
  };

  const open = () => {
    socket = new WebSocket(`ws://${location.host}/display/frames?key=${key}`);
    socket.onopen = () => {
      ready = true;
      if (latest) send(latest);
    };
    socket.onmessage = () => {
      ready = true;
      if (latest?.length === 0) send(latest);
    };
    socket.onclose = () => {
      ready = false;
      setTimeout(open, 500);
    };
  };
  open();

  return (layers: Layer[]) => {
    if (ready) send(layers);
    else latest = layers;
  };
}
