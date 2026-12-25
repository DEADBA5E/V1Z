import { covers, png } from "../covers";

export interface Art {
  name: string;
  label: string;
  bytes(): Promise<Uint8Array>;
  passing?: boolean;
}

const IMAGE = /\.(png|jpe?g|webp|gif|bmp|avif)$/i;
const MAX_SIDE = 1024;
const THUMB_SIDE = 160;

export const isImage = (f: File) => f.type.startsWith("image/") || IMAGE.test(f.name);

export async function asPng(image: Blob): Promise<Uint8Array> {
  const bitmap = await createImageBitmap(image).catch(() => {
    throw new Error("That image couldn't be opened.");
  });
  const k = Math.min(1, MAX_SIDE / Math.max(bitmap.width, bitmap.height));
  const canvas = new OffscreenCanvas(Math.max(1, Math.round(bitmap.width * k)), Math.max(1, Math.round(bitmap.height * k)));
  canvas.getContext("2d")!.drawImage(bitmap, 0, 0, canvas.width, canvas.height);
  bitmap.close();
  return new Uint8Array(await (await canvas.convertToBlob({ type: "image/png" })).arrayBuffer());
}

export async function thumbnail(image: Blob, side = THUMB_SIDE): Promise<string> {
  const bitmap = await createImageBitmap(image).catch(() => undefined);
  if (!bitmap) return "";
  const crop = Math.min(bitmap.width, bitmap.height);
  const canvas = new OffscreenCanvas(side, side);
  const ctx = canvas.getContext("2d")!;
  ctx.imageSmoothingQuality = "high";
  ctx.drawImage(bitmap, (bitmap.width - crop) / 2, (bitmap.height - crop) / 2, crop, crop, 0, 0, side, side);
  bitmap.close();
  const bytes = new Uint8Array(await (await canvas.convertToBlob({ type: "image/jpeg", quality: 0.8 })).arrayBuffer());
  let binary = "";
  for (const b of bytes) binary += String.fromCharCode(b);
  return `data:image/jpeg;base64,${btoa(binary)}`;
}

export function fingerprint(b: Uint8Array): string {
  let h = 0x811c9dc5;
  const step = Math.max(1, Math.floor(b.length / 4096));
  for (let i = 0; i < b.length; i += step) h = Math.imul(h ^ b[i], 0x01000193);
  return `${b.length.toString(36)}-${(h >>> 0).toString(36)}`;
}

export class Playlist {
  items: Art[] = covers.map((c) => ({ name: `cover:${c.name}`, label: `${c.title} · ${c.artist}`, bytes: () => png(c) }));
  private at = 0;

  get current(): Art {
    return this.items[this.at];
  }

  next(by = 1): Art {
    this.at = (this.at + by + this.items.length) % this.items.length;
    return this.current;
  }

  add(files: File[]): number {
    const fresh = files.filter(isImage).map((f) => ({ name: `image:${f.name}:${f.size}:${f.lastModified}`, label: f.name.replace(/\.[^.]+$/, ""), bytes: () => asPng(f) }));
    const known = new Set(this.items.map((i) => i.name));
    const added = fresh.filter((f) => !known.has(f.name));
    if (!added.length) return 0;
    this.items.push(...added);
    this.at = this.items.length - added.length;
    return added.length;
  }
}
