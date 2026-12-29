#!/usr/bin/env python3
"""Write the Mandelbrot zoom scenes (mandelbrot*.wgsl) from the table below.

Each is a zoom into a Misiurewicz point: a c whose orbit of 0 lands, after
`steps` steps, on a fixed point A it never leaves. The set is self-similar
there (magnify by |2A|, turn by arg 2A), so the zoom never ends. `repeats`
is how many such steps make one period: chosen so the turns add up to nearly
a whole number of turns, and the camera barely rotates.

Run it from anywhere: `python3 android/scenes/mandelbrots.py`. With a folder
as its argument it also writes a small grey picture of each period's start
and end there, and says how far apart they are (they must be the same).
Standard library only.
"""
import cmath, math, os, struct, sys, zlib

# name, a point near the one wanted, steps to the fixed point, repeats a
# period, how many escape steps one turn of the colors takes, what it is
SCENES = [
    ("mandelbrot", -0.1011 + 0.9563j, 4, 3, 24.0, "a three-armed dendrite"),
    ("mandelbrot-four", 0.29962631207254165 + 0.584183585124246j, 17, 4, 30.0, "four arms thick with spirals, off the 1/4 bulb"),
    ("mandelbrot-five", -0.55569484710884 + 0.6240869558785471j, 21, 5, 30.0, "five arms, off the 2/5 bulb"),
    ("mandelbrot-double", -0.8963108757633833 + 0.24200858188993965j, 21, 17, 34.0, "two arms winding round each other, above the period-2 bulb"),
    ("mandelbrot-three", -0.23055188781725558 + 0.7655014194924642j, 22, 20, 30.0, "three arms that keep turning, off the 1/3 bulb"),
    ("mandelbrot-pinwheel", -0.020464645659063183 + 0.7672848738250254j, 19, 22, 30.0, "a pinwheel of spirals near the top of the cardioid"),
    ("mandelbrot-seahorse", -0.803252943233743 + 0.17804437382008653j, 17, 2, 40.0, "seahorse valley, where the big disc and the small one meet: a two-armed spiral of seahorses", 0.00006),
    ("mandelbrot-elephant", 0.2925 + 0.0149j, 15, 33, 40.0, "elephant valley: one wide spiral of trunks"),
]
WIDTH = 0.000004


def point(seed, k):
    """Newton's method on f^(k+1)(0) = f^k(0)."""
    c = seed
    for _ in range(80):
        z = dz = 0j
        zs, ds = [], []
        for _ in range(k + 1):
            dz = 2 * z * dz + 1
            z = z * z + c
            zs.append(z)
            ds.append(dz)
        c -= (zs[k] - zs[k - 1]) / (ds[k] - ds[k - 1])
    orbit, z = [], 0j
    for _ in range(k + 1):
        orbit.append(z)
        z = z * z + c
    a = orbit[k]
    assert abs(a * a + c - a) < 1e-12 and abs(orbit[k - 1] - a) > 1e-6, (seed, k)
    return c, orbit


def scene(name, seed, k, repeats, cycle, what, width=None):
    width = width or WIDTH
    c, orbit = point(seed, k)
    lam = 2 * orbit[k]
    period = repeats * math.log(abs(lam))
    turn = repeats * cmath.phase(lam)
    turn -= 2 * math.pi * round(turn / (2 * math.pi))
    # enough steps for the pixel nearest the point to leave at the start of a
    # period, and some over; a period deeper it takes `repeats` more
    base = int(k + math.log(2000 / width) / math.log(abs(lam)) + 40)
    steps = base + repeats + 1
    return dict(name=name, c=c, orbit=orbit, k=k, repeats=repeats, period=period, turn=turn,
                steps=steps, base=base, cycle=cycle, what=what, lam=lam, width=width)


TEMPLATE = """// native/{name}: a zoom into the Mandelbrot set that never ends and never
// starts over: {what}. Written by mandelbrots.py; change it there.
//
// It zooms into a Misiurewicz point: a c whose orbit of 0 lands, after {k}
// steps, on a fixed point A it never leaves. Around such a point the set is
// self-similar: magnify by |2A| = {mag:.4f} and turn by {deg:.2f} degrees and it is the
// same picture (Tan Lei, 1990). {repeats} such step{s} turn it {left:.2f} degrees short of whole
// turns, so the picture repeats every {period:.4f} e-folds of zoom, and u.zoom is
// kept inside that period (crates/scene/src/zoom.rs): at the wrap nothing changes.
//
// zoom-period: {period!r}
//
// f32 cannot hold a point this deep, so nothing here is a point of the plane:
// a pixel is its offset d from C, and the orbit is carried as its offset from
// C's own orbit (z = Z[n] + w), which f32 holds exactly as well however small.

// The orbit of 0 under z*z + C, C = {cre!r} + {cim!r}i:
// the last is the fixed point A, and every later step is A again.
const LAST: i32 = {k};
const ORBIT: array<vec2<f32>, {n}> = array<vec2<f32>, {n}>(
{orbit}
);
const PERIOD: f32 = {period!r};
// What is left of the period's turns after the whole ones are taken off, in radians.
const TURN: f32 = {turn!r};
// A period deeper every point takes this many steps more to leave.
const REPEATS: f32 = {repeats}.0;
// The plane's width across the screen at the start of a period: deep enough
// that the repeat is exact to a small part of a pixel.
const WIDTH: f32 = {width!r};
// The most steps a pixel is given at the start of a period (it grows by
// REPEATS across it, so the same pixels give up at the wrap), and the loop's bound.
const BASE: f32 = {base}.0;
const STEPS: i32 = {steps};
// How many steps one turn of the colors takes.
const CYCLE: f32 = {cycle!r};

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {{
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}}

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {{
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}}

// Smooth escape time of the pixel at offset d from C; STEPS when it has not
// left within `limit` steps.
fn escape(d: vec2<f32>, limit: f32) -> f32 {{
    var w: vec2<f32> = vec2<f32>(0.0);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {{
        if (f32(n) > limit) {{
            break;
        }}
        let at = ORBIT[min(n, LAST)];
        w = 2.0 * mul(at, w) + mul(w, w) + d;
        let z = ORBIT[min(n + 1, LAST)] + w;
        let m = dot(z, z);
        if (m > 65536.0) {{
            return f32(n) + 4.0 - log2(log2(m));
        }}
    }}
    return f32(STEPS);
}}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {{
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // how far through the period: 0 to 1
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;
    let m = escape(d, BASE + REPEATS * through);
    // taking the period's extra steps off as it goes keeps the colors whole across the wrap
    var rgb = gradient((m - REPEATS * through) / CYCLE);
    if (m >= f32(STEPS)) {{
        // the set itself, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.12;
    }}
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}}
"""


def write(s, folder):
    orbit = "\n".join(f"    vec2<f32>({z.real!r}, {z.imag!r})," for z in s["orbit"])
    text = TEMPLATE.format(
        name=s["name"], what=s["what"], k=s["k"], n=s["k"] + 1, mag=abs(s["lam"]),
        deg=math.degrees(cmath.phase(s["lam"])), repeats=s["repeats"], s="" if s["repeats"] == 1 else "s",
        left=abs(math.degrees(s["turn"])), period=s["period"], cre=s["c"].real, cim=s["c"].imag,
        orbit=orbit, turn=s["turn"], width=s["width"], steps=s["steps"], base=s["base"], cycle=s["cycle"])
    with open(os.path.join(folder, s["name"] + ".wgsl"), "w") as f:
        f.write(text)


def frame(s, through, w=160, h=90):
    """The shader's arithmetic: each pixel's smooth escape time, less the period's share."""
    orbit, k, steps = s["orbit"], s["k"], s["steps"]
    rot = cmath.exp(-1j * s["turn"] * through)
    sc = s["width"] * math.exp(-s["period"] * through)
    rows = []
    for y in range(h):
        row = []
        for x in range(w):
            d = complex((x + 0.5) / w - 0.5, ((y + 0.5) / h - 0.5) * h / w) * rot * sc
            wv, out = 0j, None
            for n in range(steps):
                if n > s["base"] + s["repeats"] * through:
                    break
                wv = 2 * orbit[min(n, k)] * wv + wv * wv + d
                z = orbit[min(n + 1, k)] + wv
                m = z.real * z.real + z.imag * z.imag
                if m > 65536:
                    out = n + 4 - math.log2(math.log2(m)) - s["repeats"] * through
                    break
            row.append(out)
        rows.append(row)
    return rows


def png(rows, cycle, path):
    raw = b""
    for r in rows:
        raw += b"\0" + bytes(0 if v is None else int(40 + 215 * ((v / cycle) % 1)) for v in r)
    def chunk(t, d):
        return struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">IIBBBBB", len(rows[0]), len(rows), 8, 0, 0, 0, 0))
                + chunk(b"IDAT", zlib.compress(raw)) + chunk(b"IEND", b""))


if __name__ == "__main__":
    here = os.path.dirname(os.path.abspath(__file__))
    for row in SCENES:
        s = scene(*row)
        write(s, here)
        line = f'{s["name"]}: C = {s["c"]:.10f}, |2A| {abs(s["lam"]):.4f}, period {s["period"]:.4f}, turn {math.degrees(s["turn"]):.2f} deg, {s["steps"]} steps'
        if len(sys.argv) > 1:
            a, b = frame(s, 0.0), frame(s, 1.0 - 1e-9)
            side = sum((x is None) != (y is None) for ra, rb in zip(a, b) for x, y in zip(ra, rb))
            d = sorted(abs(x - y) for ra, rb in zip(a, b) for x, y in zip(ra, rb) if x is not None and y is not None)
            inside = sum(x is None for r in a for x in r)
            line += f'; seam: {side} pixels change side, median {d[len(d) // 2]:.4f}, 99th {d[int(len(d) * 0.99)]:.2f} steps apart; {inside} of {len(a) * len(a[0])} inside'
            png(a, s["cycle"], os.path.join(sys.argv[1], s["name"] + "-start.png"))
            png(b, s["cycle"], os.path.join(sys.argv[1], s["name"] + "-end.png"))
        print(line)
