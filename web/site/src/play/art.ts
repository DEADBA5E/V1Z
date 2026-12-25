import { covers, png } from "../covers";

export interface Art {
  name: string;
  label: string;
  bytes(): Promise<Uint8Array>;
}

const IMAGE = /\.(png|jpe?g|webp|gif|bmp)$/i;

export const isImage = (f: File) => f.type.startsWith("image/") || IMAGE.test(f.name);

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
    const fresh = files.filter(isImage).map((f) => ({ name: `image:${f.name}:${f.size}:${f.lastModified}`, label: f.name.replace(/\.[^.]+$/, ""), bytes: async () => new Uint8Array(await f.arrayBuffer()) }));
    const known = new Set(this.items.map((i) => i.name));
    const added = fresh.filter((f) => !known.has(f.name));
    if (!added.length) return 0;
    this.items.push(...added);
    this.at = this.items.length - added.length;
    return added.length;
  }
}
