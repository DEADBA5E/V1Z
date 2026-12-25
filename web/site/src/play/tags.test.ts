import { describe, expect, it } from "vitest";
import { readTags } from "./tags";

const enc = new TextEncoder();
const bytes = (...parts: (number[] | Uint8Array | string)[]) => {
  const chunks = parts.map((p) => (typeof p === "string" ? enc.encode(p) : Uint8Array.from(p)));
  const out = new Uint8Array(chunks.reduce((n, c) => n + c.length, 0));
  let at = 0;
  for (const c of chunks) {
    out.set(c, at);
    at += c.length;
  }
  return out;
};
const be32 = (n: number) => [(n >>> 24) & 255, (n >>> 16) & 255, (n >>> 8) & 255, n & 255];
const le32 = (n: number) => [n & 255, (n >>> 8) & 255, (n >>> 16) & 255, (n >>> 24) & 255];
const safe = (n: number) => [(n >> 21) & 127, (n >> 14) & 127, (n >> 7) & 127, n & 127];
const JPEG = [0xff, 0xd8, 0xff, 0xe0];

function id3(version: number, frames: Uint8Array[]) {
  const body = bytes(...frames);
  return bytes("ID3", [version, 0, 0], safe(body.length), body, [0, 0, 0, 0]);
}
const frame = (version: number, id: string, body: Uint8Array) => bytes(id, version === 4 ? safe(body.length) : be32(body.length), [0, 0], body);

describe("readTags", () => {
  it("reads ID3v2.4 text and the cover", () => {
    const tags = readTags(
      id3(4, [
        frame(4, "TIT2", bytes([3], "Sister Saviour")),
        frame(4, "TPE1", bytes([1, 0xff, 0xfe], new Uint8Array(Array.from("Rapture").flatMap((c) => [c.charCodeAt(0), 0])))),
        frame(4, "APIC", bytes([0], "image/jpeg", [0, 3], "front", [0], JPEG)),
      ]),
    );
    expect(tags).toEqual({ title: "Sister Saviour", artist: "Rapture", picture: { mime: "image/jpeg", data: Uint8Array.from(JPEG) } });
  });

  it("reads ID3v2.3 sizes", () => {
    expect(readTags(id3(3, [frame(3, "TALB", bytes([0], "Wired"))])).album).toBe("Wired");
  });

  it("reads FLAC vorbis comments and pictures", () => {
    const comments = bytes(le32(3), "abc", le32(2), le32(11), "TITLE=Hello", le32(9), "artist=Me");
    const picture = bytes(be32(3), be32(9), "image/png", be32(0), be32(1), be32(1), be32(24), be32(0), be32(4), [137, 80, 78, 71]);
    const flac = bytes("fLaC", [4], [0, 0, comments.length], comments, [0x86], [0, 0, picture.length], picture);
    expect(readTags(flac)).toEqual({ title: "Hello", artist: "Me", picture: { mime: "image/png", data: Uint8Array.from([137, 80, 78, 71]) } });
  });

  it("reads MP4 ilst atoms", () => {
    const atom = (type: string, ...body: Uint8Array[]) => {
      const b = bytes(...body);
      return bytes(be32(b.length + 8), Array.from(type, (c) => c.charCodeAt(0)), b);
    };
    const data = (kind: number, payload: Uint8Array | string) => atom("data", bytes(be32(kind), be32(0), typeof payload === "string" ? enc.encode(payload) : payload));
    const ilst = atom("ilst", atom("\u00a9nam", data(1, "Track")), atom("\u00a9ART", data(1, "Band")), atom("covr", data(13, Uint8Array.from(JPEG))));
    const file = bytes(atom("ftyp", enc.encode("M4A ")), atom("moov", atom("udta", atom("meta", bytes([0, 0, 0, 0]), ilst))));
    expect(readTags(file)).toEqual({ title: "Track", artist: "Band", picture: { mime: "image/jpeg", data: Uint8Array.from(JPEG) } });
  });

  it("undoes ID3v2.3 unsynchronisation", () => {
    const tag = id3(3, [frame(3, "APIC", bytes([0], "image/jpeg", [0, 3, 0], [0xff, 0xd8, 0xff, 0xe0]))]);
    const unsynced = bytes(tag.subarray(0, 10), Array.from(tag.subarray(10)).flatMap((v) => (v === 0xff ? [0xff, 0] : [v])));
    unsynced[5] = 0x80;
    unsynced.set(safe(unsynced.length - 10), 6);
    expect(readTags(unsynced).picture?.data).toEqual(Uint8Array.from(JPEG));
  });

  it("skips the ID3v2.4 data length and undoes frame unsynchronisation", () => {
    const body = bytes(safe(14), [0], "image/png", [0, 3, 0], [0xff, 0, 0xd8]);
    const f = bytes("APIC", safe(body.length), [0, 0x03], body);
    expect(readTags(id3(4, [f])).picture).toEqual({ mime: "image/png", data: Uint8Array.from([0xff, 0xd8]) });
  });

  it("drops a cover cut off by the end of the data", () => {
    const tag = id3(4, [frame(4, "TIT2", bytes([3], "Song")), frame(4, "APIC", bytes([0], "image/jpeg", [0, 3, 0], new Uint8Array(64)))]);
    expect(readTags(tag.subarray(0, tag.length - 40))).toEqual({ title: "Song" });
  });

  it("ignores anything else", () => {
    expect(readTags(bytes("RIFF", [0, 0, 0, 0], "WAVE"))).toEqual({});
  });
});
