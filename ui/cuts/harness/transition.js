// The cut transitions' math, shared by the droid's display page and the
// harness: how the outgoing and incoming cuts combine at each point of a
// transition, as a function of progress p in [0, 1]. Coordinates are
// normalized to the frame ([0, 1] x [0, 1], the corner ~0.707 from the
// centre). This file has no imports and runs as plain ES.

export const TRANSITIONS = ["cut", "fade", "dip", "wipe", "iris", "flash"];
export const LENGTHS = ["1 beat", "1 bar", "4 bars"];
// The wipe/iris soft edge, as a fraction of the frame.
export const SOFT = 0.08;
// The bpm a wall-clock length is measured by when there is no beat.
export const FALLBACK_BPM = 120;

export function lengthBeats(length) {
  switch (length) {
    case "1 beat":
      return 1;
    case "4 bars":
      return 16;
    default:
      return 4; // "1 bar"
  }
}

// The wipe edge / iris radius as a fraction of the frame at progress p: it
// starts one soft edge before the frame (-SOFT) and ends one after (1 + SOFT),
// so the incoming is fully hidden at p == 0 and fully shown at p == 1.
function edge(p) {
  return p * (1 + 2 * SOFT) - SOFT;
}

// The outgoing cut's uniform opacity at progress p.
export function outgoingAlpha(kind, p) {
  switch (kind) {
    case "fade":
      return 1 - p;
    case "dip":
      return p < 0.5 ? 1 - 2 * p : 0;
    case "flash":
      return 0;
    case "cut":
      return p < 1 ? 1 : 0;
    default:
      return 1; // wipe, iris: the outgoing shows where the incoming does not
  }
}

// The incoming cut's uniform opacity (before its spatial mask) at progress p.
export function incomingOpacity(kind, p) {
  switch (kind) {
    case "fade":
      return p;
    case "dip":
      return p < 0.5 ? 0 : 2 * p - 1;
    case "flash":
      return 1;
    case "cut":
      return p < 1 ? 0 : 1;
    default:
      return 1; // wipe, iris: the mask is the spatial part
  }
}

// The incoming cut's spatial factor at (x, y): 1 everywhere for the uniform
// transitions, a soft edge for wipe and iris.
export function spatialFactor(kind, p, x, y) {
  switch (kind) {
    case "wipe":
      return clamp(0.5 + (edge(p) - x) / SOFT, 0, 1);
    case "iris": {
      const d = Math.hypot(x - 0.5, y - 0.5) * Math.SQRT2;
      return clamp(0.5 + (edge(p) - d) / SOFT, 0, 1);
    }
    default:
      return 1;
  }
}

// The incoming cut's full alpha at (x, y), uniform part times spatial part.
export function incomingAlpha(kind, p, x, y) {
  return incomingOpacity(kind, p) * spatialFactor(kind, p, x, y);
}

// Where the incoming cut's soft edge starts and ends, along the wipe or out
// from the iris's centre to the corner.
export function maskEdge(p) {
  return [clamp(edge(p) - SOFT / 2, 0, 1), clamp(edge(p) + SOFT / 2, 0, 1)];
}

// The CSS mask-image for the incoming cut's spatial part ("" when uniform).
export function incomingMask(kind, p) {
  if (kind !== "wipe" && kind !== "iris") return "";
  const [a, b] = maskEdge(p).map((v) => v * 100);
  const shape = kind === "wipe" ? "linear-gradient(to right" : "radial-gradient(circle at 50% 50%";
  if (a <= 0 && b <= 0) return `${shape}, transparent 0%, transparent 100%)`;
  if (a >= 100 && b >= 100) return `${shape}, black 0%, black 100%)`;
  return `${shape}, black ${a}%, transparent ${b}%)`;
}

// Whether the incoming cut is live (placed and drawing) yet. For CUT, the
// incoming does not start until the hard swap at p == 1.
export function incomingLive(kind, p) {
  return kind !== "cut" || p >= 1;
}

// Whether the outgoing cut still exists. FLASH drops it at the start (the
// burst covers it); every other kind keeps it until the transition ends (the
// hard cut at its swap, the rest at p == 1).
export function outgoingLive(kind, p) {
  if (kind === "flash") return false;
  return p < 1;
}

// The white burst's opacity (FLASH only, the incoming under a white screen
// that clears over the length).
export function flashAlpha(kind, p) {
  return kind === "flash" ? 1 - p : 0;
}

function clamp(v, lo, hi) {
  return v < lo ? lo : v > hi ? hi : v;
}
