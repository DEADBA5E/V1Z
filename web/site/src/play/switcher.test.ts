import { describe, expect, it } from "vitest";
import type { Layer, Placement } from "./layers";
import { OVERLAY, Switcher } from "./switcher";

const NAMES = ["A", "B", "C"];
const layer = (name: string, source = false) => ({ id: name.toLowerCase(), name, source }) as Layer;

class FakeStack {
  broken = "";
  items: { layer: Layer; placement: Placement }[];

  constructor(...names: string[]) {
    this.items = [layer("Milkdrop", true), ...names.map((n) => layer(n))].map((l) => ({ layer: l, placement: { blend: "normal", opacity: 1, visible: true } }));
  }

  get layers() {
    return this.items.map((i) => i.layer);
  }

  get names() {
    return this.layers.slice(1).map((l) => l.name);
  }

  private at = (id: string) => this.items.findIndex((i) => i.layer.id === id);

  placement = (id: string) => this.items[this.at(id)].placement;
  set = (id: string, p: Partial<Placement>) => void Object.assign(this.placement(id), p);

  async add(l: Layer, p: Partial<Placement> = {}) {
    await this.load(l);
    this.items.push({ layer: l, placement: { blend: "normal", opacity: 1, visible: true, ...p } });
  }

  async replace(id: string, l: Layer) {
    await this.load(l);
    this.items[this.at(id)].layer = l;
  }

  exchange(a: string, b: string) {
    const [i, j] = [this.items[this.at(a)], this.items[this.at(b)]];
    [i.layer, j.layer] = [j.layer, i.layer];
  }

  private async load(l: Layer) {
    await Promise.resolve();
    if (l.name === this.broken) throw new Error("no GPU");
  }
}

const setup = (...names: string[]) => {
  const stack = new FakeStack(...names);
  return { stack, switcher: new Switcher(stack, Object.fromEntries(NAMES.map((n) => [n, () => layer(n)]))) };
};

describe("Switcher", () => {
  it("replaces the top layer", async () => {
    const { stack, switcher } = setup("A", "B");
    await switcher.select("C");
    expect(stack.names).toEqual(["A", "C"]);
    expect(switcher.current).toBe("C");
  });

  it("trades places with a layer that is already stacked", async () => {
    const { stack, switcher } = setup("A", "B");
    await switcher.select("A");
    expect(stack.names).toEqual(["B", "A"]);
  });

  it("adds a layer when there is none", async () => {
    const { stack, switcher } = setup();
    expect([switcher.current, switcher.opacity]).toEqual(["", 0]);
    await switcher.select("B");
    expect(stack.names).toEqual(["B"]);
    expect(stack.placement("b")).toMatchObject(OVERLAY);
  });

  it("lands on the last of several quick picks", async () => {
    const { stack, switcher } = setup("A");
    await Promise.all(["B", "C", "B", "C"].map((n) => switcher.select(n)));
    expect(stack.names).toEqual(["C"]);
  });

  it("ignores names it can't make", () => {
    const { switcher } = setup("A");
    for (const name of ["Z", "", "constructor"]) expect(switcher.select(name)).toBeUndefined();
  });

  it("keeps the old layer when the new one fails, and recovers", async () => {
    const { stack, switcher } = setup("A");
    stack.broken = "B";
    await expect(switcher.select("B")).rejects.toThrow("no GPU");
    expect(switcher.current).toBe("A");
    await switcher.select("C");
    expect(switcher.current).toBe("C");
  });

  it("moves on to a newer pick when the one before it fails", async () => {
    const { stack, switcher } = setup("A");
    stack.broken = "B";
    await Promise.all(["B", "C"].map((n) => switcher.select(n)));
    expect(stack.names).toEqual(["C"]);
  });

  it("fades the top cut, and hides them all at zero", () => {
    const { stack, switcher } = setup("A", "B");
    switcher.fade(0.4);
    expect(stack.placement("b")).toMatchObject({ opacity: 0.4, visible: true });
    switcher.fade(0);
    expect([stack.placement("a").visible, stack.placement("b").visible]).toEqual([false, false]);
    expect(stack.placement("a").opacity).toBe(1);
    expect([switcher.opacity, switcher.level]).toEqual([0, 0.4]);
  });

  it("comes back at a level you can see after a slide to zero", () => {
    const { switcher } = setup("A");
    switcher.fade(0.01);
    switcher.fade(0);
    expect(switcher.level).toBe(OVERLAY.opacity);
  });
});
