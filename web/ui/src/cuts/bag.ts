export class Bag {
  private left: string[] = [];
  private out = new Set<string>();

  constructor(
    private names: readonly string[],
    private random: () => number = Math.random,
  ) {}

  deal(showing: string): string | undefined {
    if (!this.left.length) {
      const good = this.names.filter((n) => !this.out.has(n));
      this.left = good.length > 1 ? good.filter((n) => n !== showing) : good;
    }
    return this.left.splice(Math.floor(this.random() * this.left.length), 1)[0];
  }

  pick(name: string): boolean {
    this.out.delete(name);
    return this.names.includes(name);
  }

  retire(name: string) {
    this.out.add(name);
    this.left = this.left.filter((n) => n !== name);
  }
}
