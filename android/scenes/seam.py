#!/usr/bin/env python3
"""Prove each native scene's wrap is seamless: run the shader's own arithmetic
(f32, standard library only) at the start and the very end of its zoom period
and report how many pixels differ and by how much.

For every scene the depth `u.zoom` is kept inside the scene's period (see
crates/scene/src/zoom.rs), so the wrap is depth = period -> depth = 0. A pixel
is the scene's arithmetic at the start (through 0) and the end (through 1),
and the two pictures must be the same up to the scene's declared shift. The
report prints, per scene, the escape-time drift (median / 99th / max in steps)
and the color difference (average / max in 0..255), plus how many pixels move
in or out of the "set" (the dark region).

Run from anywhere: `python3 android/scenes/seam.py`.
"""
import math
import struct


def f32(x):
    return struct.unpack("f", struct.pack("f", x))[0]


def cmul(a, b):
    return (f32(a[0] * b[0] - a[1] * b[1]), f32(a[0] * b[1] + a[1] * b[0]))


def cadd(a, b):
    return (f32(a[0] + b[0]), f32(a[1] + b[1]))


def cscale(a, s):
    return (f32(a[0] * s), f32(a[1] * s))


def dot(a):
    return f32(a[0] * a[0] + a[1] * a[1])


def log2(x):
    return f32(math.log2(x))


ACCENTS = ((1.0, 0.239, 0.604), (0.545, 0.361, 1.0), (0.239, 0.878, 1.0))


def smoothstep(a, b, x):
    t = max(0.0, min(1.0, (x - a) / (b - a)))
    return t * t * (3.0 - 2.0 * t)


def gradient(t, accents=ACCENTS):
    x = (t - math.floor(t)) * 3.0
    i = int(x)
    f = x - i
    a = accents[i % 3]
    b = accents[(i + 1) % 3]
    s = smoothstep(0.0, 1.0, f)
    return tuple(f32(a[c] + (b[c] - a[c]) * s) for c in range(3))


BAIL = 65536.0
RES = (320, 180)


def frame(scene, through):
    """One frame of a scene: every pixel's color at `through` (0..1)."""
    w, h = RES
    aspect = w / h
    scale = f32(scene["width"] * math.exp(-scene["period"] * through))
    turn = f32(scene["turn"] * through)
    ct, st = math.cos(-turn), math.sin(-turn)
    out = []
    for y in range(h):
        row = []
        for x in range(w):
            p = (f32((x + 0.5) / w - 0.5), f32(((y + 0.5) / h - 0.5) * h / w))
            pr = (f32(p[0] * ct - p[1] * st), f32(p[0] * st + p[1] * ct))
            d = (f32(pr[0] * scale), f32(pr[1] * scale))
            m = scene["escape"](d)
            row.append(scene["color"](m, through))
        out.append(row)
    return out


def seam(scene):
    a = frame(scene, 0.0)
    b = frame(scene, 1.0 - 1e-9)
    side = 0
    color_diffs = []
    for ra, rb in zip(a, b):
        for pa, pb in zip(ra, rb):
            if (pa is None) != (pb is None):
                side += 1
            else:
                color_diffs.append(max(abs(pa[c] - pb[c]) for c in range(3)))
    diffs = sorted(color_diffs)
    n = len(diffs)
    inside = sum(px is None for r in a for px in r)
    avg = sum(diffs) / n
    return dict(
        side=side,
        inside=inside,
        avg_color=avg * 255,
        median_color=diffs[n // 2] * 255,
        p99_color=diffs[int(n * 0.99)] * 255,
        max_color=diffs[-1] * 255,
        over_one=sum(1 for d in diffs if d > 1 / 255),
        total=len(a) * len(a[0]),
    )


# --- the scenes: the same arithmetic as the WGSL --------------------------

def mandelbrot_scene():
    orbit = [
        (0.0, 0.0),
        (-0.10109636384562218, 0.9562865108091415),
        (-1.005359779818338, 0.7629323327342985),
        (0.3275861786993566, -0.5777564532989491),
        (-0.32758617869935613, 0.5777564532989495),
    ]

    def escape(d):
        w = (0.0, 0.0)
        for n in range(220):
            at = orbit[min(n, 4)]
            w = cadd(cmul(cscale(at, 2.0), w), cadd(cmul(w, w), d))
            z = cadd(orbit[min(n + 1, 4)], w)
            m = dot(z)
            if m > BAIL:
                return f32(n) + 4.0 - log2(log2(m))
        return None

    def color(m, through):
        if m is None:
            return tuple(f32(c * 0.12) for c in ACCENTS[0])
        return gradient((m - 3.0 * through) / 24.0)

    return dict(period=0.8517678028847219, turn=-0.023399272963460227,
                width=0.00004, escape=escape, color=color, shift=3.0)


def julia_scene():
    A = (-0.312500000, 0.541265905)
    two_a = (-0.625000000, 1.082531810)

    def escape(d):
        w = d
        for n in range(220):
            w = cadd(cmul(two_a, w), cmul(w, w))
            z = cadd(A, w)
            m = dot(z)
            if m > BAIL:
                return f32(n) + 1.0 - log2(log2(m))
        return None

    def color(m, through):
        if m is None:
            return tuple(f32(c * 0.12) for c in ACCENTS[0])
        return gradient((m - 3.0 * through) / 24.0)

    return dict(period=0.6694306539426293, turn=0.0, width=0.00004,
                escape=escape, color=color, shift=3.0)


def carpet_scene():
    steps = 21

    def sd_box(p, b):
        q = (abs(p[0]) - b[0], abs(p[1]) - b[1])
        mx = (max(q[0], 0.0), max(q[1], 0.0))
        return math.sqrt(mx[0] * mx[0] + mx[1] * mx[1]) + min(max(q[0], q[1]), 0.0)

    def escape(w0):
        w = w0
        flip = False
        for i in range(steps):
            three_p = 2.25 if flip else 0.75
            floor3p = 2.0 if flip else 0.0
            r = (f32(three_p + f32(3.0 * w[0])), f32(three_p + f32(3.0 * w[1])))
            rid = (math.floor(r[0]), math.floor(r[1]))
            dd = f32(sd_box((f32(r[0] - 1.5), f32(r[1] - 1.5)), (0.5, 0.5)))
            if rid[0] == 1.0 and rid[1] == 1.0:
                return f32(i) + 0.5 - dd
            w = (f32(f32(3.0 * w[0]) - (rid[0] - floor3p)),
                 f32(f32(3.0 * w[1]) - (rid[1] - floor3p)))
            flip = not flip
        return None

    def color(m, through):
        if m is None:
            return tuple(f32(c * 0.2) for c in ACCENTS[0])
        shifted = f32(m - 2.0 * through)
        rgb = gradient(shifted / 4.0)
        edge = 1.0 - abs((shifted - math.floor(shifted)) - 0.5) * 2.0
        rgb = tuple(f32(rgb[c] * (0.5 + 0.6 * edge) + ACCENTS[2][c] * (0.25 * edge))
                    for c in range(3))
        rgb = tuple(f32(rgb[c] * (1.0 - 0.32 * smoothstep(0.0, steps, shifted)))
                    for c in range(3))
        return rgb

    return dict(period=2.1972245773362196, turn=0.0, width=0.00004,
                escape=escape, color=color, shift=2.0)


def droste_scene():
    ln_rho = 0.6931471805599453
    theta = 2.399963229728653
    tau = 6.283185307179586

    def tile(uu, vv):
        h = (f32(uu - 0.3), f32(vv - 0.5))
        head = math.exp(-55.0 * (h[0] * h[0] + h[1] * h[1]))
        tail = math.exp(-1.8 * max(uu - 0.3, 0.0) * 12.0) * math.exp(-40.0 * (vv - 0.5) * (vv - 0.5))
        body = 0.3 + 1.6 * head + 0.7 * tail
        rgb = gradient(uu * 2.0 + vv * 0.5)
        return tuple(f32(rgb[c] * body + ACCENTS[1][c] * (0.9 * head + 0.25 * tail))
                     for c in range(3))

    def escape(z):
        r = max(math.sqrt(dot(z)), 1e-12)
        u = math.log(r) / ln_rho
        v = math.atan2(z[1], z[0])
        m = math.floor(u)
        uu = u - m
        vv = (v - m * theta) / tau
        vv = vv - math.floor(vv)
        return tile(uu, vv)

    def color(rgb, _through):
        return rgb

    return dict(period=0.6931471805599453, turn=2.399963229728653, width=1.0,
                escape=escape, color=color, shift=0.0)


def apollonian_scene():
    lam = (-1.0, 1.7320508075688772)
    omega = (-0.5, 0.8660254037844386)

    def nearest(p):
        d0 = dot(p)
        d1 = dot((f32(p[0] - 1.0), p[1]))
        dw = dot((f32(p[0] - omega[0]), f32(p[1] - omega[1])))
        if d0 < d1 and d0 < dw:
            return (0.0, 0.0)
        if d1 < dw:
            return (1.0, 0.0)
        return omega

    def escape(d):
        w = d
        for n in range(200):
            m = dot(w)
            if m > BAIL:
                return f32(n) + 1.0 - log2(log2(m))
            lw = cmul(lam, w)
            w = cadd(lw, tuple(-x for x in nearest(lw)))
        return None

    def color(m, through):
        if m is None:
            return tuple(f32(c * 0.12) for c in ACCENTS[0])
        return gradient((m - 3.0 * through) / 4.0)

    return dict(period=2.0794415416798357, turn=0.0, width=1.0,
                escape=escape, color=color, shift=3.0)


def main():
    scenes = [
        ("mandelbrot", mandelbrot_scene()),
        ("julia", julia_scene()),
        ("carpet", carpet_scene()),
        ("droste", droste_scene()),
        ("apollonian", apollonian_scene()),
    ]
    print(f"{'scene':12} {'side':>6} {'inside':>7} {'median':>7} {'p99':>7} "
          f"{'max':>7} {'avg':>6} {'>1/255':>8}")
    for name, scene in scenes:
        r = seam(scene)
        print(f"{name:12} {r['side']:6} {r['inside']:7} "
              f"{r['median_color']:6.2f}/ {r['p99_color']:6.2f}/ {r['max_color']:6.2f}/ "
              f"{r['avg_color']:5.2f}/ {r['over_one']:8} "
              f"(of {r['total']})")


if __name__ == "__main__":
    main()
