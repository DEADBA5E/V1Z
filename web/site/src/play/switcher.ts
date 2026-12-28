import type { Layer, Placement, Stack } from "./layers";

const FAINT = 0.1;
export const OVERLAY = { blend: "screen", opacity: 0.8 } as const satisfies Partial<Placement>;

export class Switcher {
  private swapping?: Promise<void>;
  private wanted = "";

  constructor(
    private stack: Pick<Stack, "add" | "exchange" | "layers" | "placement" | "replace" | "set">,
    private make: Record<string, () => Layer>,
  ) {}

  get current() {
    return this.top?.name ?? "";
  }

  get opacity() {
    return this.placement?.visible ? this.placement.opacity : 0;
  }

  get level() {
    const { opacity } = this.placement ?? OVERLAY;
    return opacity < FAINT ? OVERLAY.opacity : opacity;
  }

  fade(opacity: number) {
    for (const l of this.cuts) this.stack.set(l.id, l === this.top && opacity > 0 ? { opacity, visible: true } : { visible: opacity > 0 });
  }

  select(name: string): Promise<void> | undefined {
    if (!Object.hasOwn(this.make, name)) return undefined;
    this.wanted = name;
    this.swapping ??= this.swap().finally(() => (this.swapping = undefined));
    return this.swapping;
  }

  private get cuts() {
    return this.stack.layers.filter((l) => !l.source);
  }

  private get top() {
    return this.cuts.at(-1);
  }

  private get placement() {
    return this.top && this.stack.placement(this.top.id);
  }

  private async swap() {
    while (this.current !== this.wanted) {
      const name = this.wanted;
      try {
        await this.bring(name);
      } catch (e) {
        if (name === this.wanted) throw e;
      }
    }
  }

  private async bring(name: string) {
    const top = this.top;
    const below = this.cuts.find((l) => l.name === name);
    if (!top) await this.stack.add(this.make[name](), OVERLAY);
    else if (below) this.stack.exchange(top.id, below.id);
    else await this.stack.replace(top.id, this.make[name]());
  }
}
