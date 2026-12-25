import type { NowPlaying } from "./gen/protocol";

export const trackKey = (now: Pick<NowPlaying, "artist" | "title">) => (now.title || now.artist ? `${now.artist}\u001f${now.title}` : undefined);

export class Rotation {
  auto = true;
  private last: number;
  private track?: string;

  constructor(
    public seconds: number,
    now: number,
  ) {
    this.last = now;
  }

  get onTrack() {
    return this.track !== undefined;
  }

  switched(now: number) {
    this.last = now;
  }

  due(now: number, track?: string): boolean {
    const changed = track !== undefined && track !== this.track;
    this.track = track;
    if (!this.auto) return false;
    return track !== undefined ? changed : now - this.last >= this.seconds * 1000;
  }
}
