export class Rotation {
  auto = true;
  private last: number;
  private track?: string;
  private heard?: string;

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

  joined(track: string) {
    this.heard ??= track;
  }

  due(now: number, track?: string): boolean {
    const changed = track !== undefined && track !== this.heard;
    if (track === undefined && this.track !== undefined) this.last = now;
    this.track = track;
    if (track !== undefined) this.heard = track;
    if (!this.auto) return false;
    return track !== undefined ? changed : now - this.last >= this.seconds * 1000;
  }
}
