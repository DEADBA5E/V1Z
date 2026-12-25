export interface Picture {
  mime: string;
  data: Uint8Array;
}

export interface Tags {
  title?: string;
  artist?: string;
  album?: string;
  picture?: Picture;
}

const latin1 = new TextDecoder("latin1");
const utf8 = new TextDecoder("utf-8");
const ascii = (b: Uint8Array, at: number, n: number) => latin1.decode(b.subarray(at, at + n));
const u32 = (b: Uint8Array, at: number) => ((b[at] << 24) | (b[at + 1] << 16) | (b[at + 2] << 8) | b[at + 3]) >>> 0;
const u24 = (b: Uint8Array, at: number) => (b[at] << 16) | (b[at + 1] << 8) | b[at + 2];
const le32 = (b: Uint8Array, at: number) => (b[at] | (b[at + 1] << 8) | (b[at + 2] << 16) | (b[at + 3] << 24)) >>> 0;
const synchsafe = (b: Uint8Array, at: number) => ((b[at] & 0x7f) << 21) | ((b[at + 1] & 0x7f) << 14) | ((b[at + 2] & 0x7f) << 7) | (b[at + 3] & 0x7f);
const clean = (s: string) => s.replace(/\0+$/, "").trim() || undefined;

export function readTags(b: Uint8Array): Tags {
  if (ascii(b, 0, 3) === "ID3") return id3(b);
  if (ascii(b, 0, 4) === "fLaC") return flac(b);
  if (ascii(b, 4, 4) === "ftyp") return mp4(b);
  return {};
}

export function resync(b: Uint8Array): Uint8Array {
  const out = new Uint8Array(b.length);
  let n = 0;
  for (let i = 0; i < b.length; i++) {
    out[n++] = b[i];
    if (b[i] === 0xff && b[i + 1] === 0) i++;
  }
  return out.subarray(0, n);
}

function id3(tag: Uint8Array): Tags {
  const version = tag[3];
  if (version < 3) return {};
  const declared = 10 + synchsafe(tag, 6);
  const whole = tag[5] & 0x80 && version === 3;
  const b = whole ? new Uint8Array([...tag.subarray(0, 10), ...resync(tag.subarray(10, declared))]) : tag;
  const end = Math.min(b.length, whole ? b.length : declared);
  const tags: Tags = {};
  let at = 10;
  if (b[5] & 0x40) at += version === 4 ? synchsafe(b, at) : 4 + u32(b, at);
  while (at + 10 <= end) {
    const id = ascii(b, at, 4);
    const size = version === 4 ? synchsafe(b, at + 4) : u32(b, at + 4);
    if (!/^[A-Z0-9]{4}$/.test(id) || size <= 0) break;
    const complete = at + 10 + size <= end;
    let body = b.subarray(at + 10, Math.min(end, at + 10 + size));
    const format = b[at + 9];
    if (version === 4 && format & 0x01) body = body.subarray(4);
    if (version === 4 && (format & 0x02 || tag[5] & 0x80)) body = resync(body);
    if (id === "TIT2") tags.title = clean(text(body.subarray(1), body[0]));
    else if (id === "TPE1") tags.artist = clean(text(body.subarray(1), body[0]));
    else if (id === "TALB") tags.album = clean(text(body.subarray(1), body[0]));
    else if (id === "APIC" && !tags.picture && complete) tags.picture = apic(body);
    at += 10 + size;
  }
  return tags;
}

function text(b: Uint8Array, encoding: number): string {
  if (encoding === 0) return latin1.decode(b);
  if (encoding === 3) return utf8.decode(b);
  if (encoding === 2) return new TextDecoder("utf-16be").decode(b);
  const be = b[0] === 0xfe && b[1] === 0xff;
  return new TextDecoder(be ? "utf-16be" : "utf-16le").decode(b[0] === 0xff || be ? b.subarray(2) : b);
}

function terminator(b: Uint8Array, at: number, wide: boolean): number {
  for (let i = at; i < b.length; i += wide ? 2 : 1) if (b[i] === 0 && (!wide || b[i + 1] === 0)) return i;
  return b.length;
}

function apic(b: Uint8Array): Picture | undefined {
  const encoding = b[0];
  const mimeEnd = terminator(b, 1, false);
  const mime = ascii(b, 1, mimeEnd - 1) || "image/jpeg";
  const wide = encoding === 1 || encoding === 2;
  const descEnd = terminator(b, mimeEnd + 2, wide);
  const data = b.subarray(descEnd + (wide ? 2 : 1));
  return data.length ? { mime: mime.includes("/") ? mime : `image/${mime.toLowerCase()}`, data } : undefined;
}

function flac(b: Uint8Array): Tags {
  const tags: Tags = {};
  let at = 4;
  while (at + 4 <= b.length) {
    const last = b[at] & 0x80;
    const type = b[at] & 0x7f;
    const size = u24(b, at + 1);
    if (at + 4 + size > b.length) break;
    const body = b.subarray(at + 4, at + 4 + size);
    if (type === 4) Object.assign(tags, vorbis(body));
    if (type === 6 && !tags.picture) tags.picture = flacPicture(body);
    if (last) break;
    at += 4 + size;
  }
  return tags;
}

function vorbis(b: Uint8Array): Tags {
  const tags: Tags = {};
  let at = 4 + le32(b, 0);
  const count = le32(b, at);
  at += 4;
  for (let i = 0; i < count && at + 4 <= b.length; i++) {
    const n = le32(b, at);
    const entry = utf8.decode(b.subarray(at + 4, at + 4 + n));
    at += 4 + n;
    const eq = entry.indexOf("=");
    const key = entry.slice(0, eq).toUpperCase();
    const value = clean(entry.slice(eq + 1));
    if (key === "TITLE") tags.title ??= value;
    else if (key === "ARTIST") tags.artist ??= value;
    else if (key === "ALBUM") tags.album ??= value;
  }
  return tags;
}

function flacPicture(b: Uint8Array): Picture | undefined {
  let at = 4;
  const mimeLen = u32(b, at);
  const mime = ascii(b, at + 4, mimeLen);
  at += 4 + mimeLen;
  at += 4 + u32(b, at) + 16;
  const n = u32(b, at);
  if (!n || at + 4 + n > b.length) return undefined;
  return { mime, data: b.subarray(at + 4, at + 4 + n) };
}

function atoms(b: Uint8Array, start: number, end: number, visit: (type: string, body: number, next: number) => void) {
  let at = start;
  while (at + 8 <= end) {
    let size = u32(b, at);
    let header = 8;
    if (size === 1) {
      size = u32(b, at + 8) * 2 ** 32 + u32(b, at + 12);
      header = 16;
    } else if (size === 0) size = end - at;
    if (size < header) return;
    visit(ascii(b, at + 4, 4), at + header, Math.min(end, at + size));
    at += size;
  }
}

function mp4(b: Uint8Array): Tags {
  const tags: Tags = {};
  const walk = (start: number, end: number, path: string) =>
    atoms(b, start, end, (type, body, next) => {
      const here = `${path}/${type}`;
      if (here === "/moov" || here === "/moov/udta" || here === "/moov/udta/meta/ilst") return walk(body, next, here);
      if (here === "/moov/udta/meta") return walk(body + 4, next, here);
      if (path !== "/moov/udta/meta/ilst") return;
      atoms(b, body, next, (inner, data, end) => {
        if (inner !== "data") return;
        const kind = u32(b, data) & 0xffffff;
        const payload = b.subarray(data + 8, end);
        if (type === "covr" && !tags.picture) tags.picture = { mime: kind === 14 ? "image/png" : "image/jpeg", data: payload };
        const value = clean(utf8.decode(payload));
        if (type === "\u00a9nam") tags.title = value;
        else if (type === "\u00a9ART") tags.artist = value;
        else if (type === "\u00a9alb") tags.album = value;
      });
    });
  walk(0, b.length, "");
  return tags;
}
