const reduced = matchMedia("(prefers-reduced-motion: reduce)");
const wide = matchMedia("(min-width: 64rem)");

export function pinning(): boolean {
  return wide.matches && !reduced.matches;
}

function navHeight(root: HTMLElement): number {
  return parseFloat(getComputedStyle(root).getPropertyValue("--nav-h")) * 16 || 64;
}

export function steps(root: HTMLElement, onStep: (i: number) => void) {
  const entries = [...root.querySelectorAll<HTMLElement>("[data-slot=steps-entry]")];
  const visuals = [...root.querySelectorAll<HTMLElement>("[data-slot=steps-visual]")];
  const run = root.querySelector<HTMLElement>("[data-slot=steps-run]");
  if (!run || entries.length === 0) return;
  let frame = 0;
  let current = -1;

  const paint = () => {
    frame = 0;
    root.classList.toggle("is-pinning", pinning());
    if (!pinning()) {
      for (const el of [...entries, ...visuals]) el.classList.remove("is-active", "is-done");
      for (const e of entries) e.querySelector<HTMLElement>("[data-slot=steps-fill]")?.style.removeProperty("--fill");
      if (current !== -1) onStep((current = -1));
      return;
    }
    const top = root.getBoundingClientRect().top - navHeight(root);
    const progress = Math.min(Math.max(-top / run.offsetHeight, 0), 0.9999) * entries.length;
    const at = Math.floor(progress);
    entries.forEach((e, i) => {
      e.classList.toggle("is-active", i === at);
      e.classList.toggle("is-done", i < at);
      const fill = Math.min(Math.max(progress - i, 0), 1);
      e.querySelector<HTMLElement>("[data-slot=steps-fill]")?.style.setProperty("--fill", fill.toFixed(3));
    });
    visuals.forEach((v, i) => v.classList.toggle("is-active", i === at));
    if (at !== current) onStep((current = at));
  };
  const schedule = () => {
    if (!frame) frame = requestAnimationFrame(paint);
  };

  entries.forEach((e, i) => {
    e.querySelector("[data-slot=steps-link]")?.addEventListener("click", () => {
      if (!pinning()) {
        visuals[i]?.scrollIntoView({ behavior: "smooth", block: "center" });
        return;
      }
      const at = window.scrollY + root.getBoundingClientRect().top - navHeight(root);
      window.scrollTo({ behavior: "smooth", top: at + (run.offsetHeight * (i + 0.15)) / entries.length });
    });
  });

  addEventListener("scroll", schedule, { passive: true });
  addEventListener("resize", schedule);
  wide.addEventListener("change", schedule);
  reduced.addEventListener("change", schedule);
  paint();
}
