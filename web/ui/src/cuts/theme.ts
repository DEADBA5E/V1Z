import { bright, type Color, type Colors, dim, hexOf, mix, parse } from "./colors";

type Role = "bg" | "dim" | "fg" | "head" | "link";
export type Theme = Record<Role, string>;
export type Hues = Record<string, string>;

const BLACK: Color = [0, 0, 0];
const WHITE: Color = [1, 1, 1];
const PAIRS = [[0, 1], [1, 0], [2, 0], [0, 2], [1, 2], [2, 1]] as const;
const HUES: Record<string, readonly [accent: 0 | 1 | 2, light: number]> = { blue: [0, 0], cyan: [0, 0.3], indigo: [0, 0.15], magenta: [1, 0], pink: [1, 0.5], teal: [2, 0.4], violet: [2, 0] };

export function themeOf(colors: Colors, at: number): Record<Role, Color> {
  const [a, b] = PAIRS[at % PAIRS.length].map((i) => colors[i]);
  const other = [b, ...colors].find((c) => hexOf(c) !== hexOf(a));
  const head = bright(a);
  const link = other ? bright(other) : mix(head, WHITE, 0.5);
  return { bg: dim(head, 0.1), dim: mix(BLACK, head, 0.55), fg: mix(head, WHITE, 0.45), head, link };
}

export function repaint(themes: Theme[], hues: Hues) {
  const [plainThemes, plainHues] = [themes.map((t) => ({ ...t })), { ...hues }];
  let painted = "";
  return (colors: Colors, grade: number) => {
    const key = [...colors, grade].join();
    if (key === painted) return;
    painted = key;
    const toward = (plain: string, goal: Color) => (grade > 0 ? hexOf(mix(parse(plain), goal, grade)) : plain);
    themes.forEach((theme, i) => {
      const goal = themeOf(colors, i);
      for (const role of Object.keys(goal) as Role[]) theme[role] = toward(plainThemes[i][role], goal[role]);
    });
    for (const [name, [accent, light]] of Object.entries(HUES)) if (plainHues[name]) hues[name] = toward(plainHues[name], mix(bright(colors[accent]), WHITE, light));
  };
}
