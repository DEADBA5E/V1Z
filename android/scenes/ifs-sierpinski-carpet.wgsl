// native/ifs-sierpinski-carpet: a zoom into the Sierpinski carpet that never
// ends and never starts over, rendered as a neon circuit through the three
// accent colors.
//
// The carpet is exactly self-similar: scale any of its eight kept sub-squares
// up by 3 and it is the whole carpet again. Zoom into P = (1/4, 1/4), whose
// base-3 address repeats 02 02 02...; the two sub-square maps composed,
// g(z) = (z + (2,2)) / 9, fix P and, near P, are a pure scale by 1/9. So the
// picture repeats every ln 9 = 2 ln 3 e-folds with no turn, and u.zoom is kept
// inside that period.
//
// zoom-period: 2.1972245773362196
//
// f32 cannot hold a point this deep, so a pixel is its offset w from P, and
// the fold below carries only that offset (it multiplies by 3 each level,
// staying around the size of the picture), so the carpet is exact in f32 at
// any depth.

const PERIOD: f32 = 2.1972245773362196;
const TURN: f32 = 0.0;
const WIDTH: f32 = 0.00004;
const STEPS: i32 = 21;
const SHIFT: f32 = 2.0;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Signed distance from p to a box centred at the origin of half-extent b.
fn sd_box(p: vec2<f32>, b: vec2<f32>) -> f32 {
    let q = abs(p) - b;
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}

// The level at which the pixel's offset first falls into a removed square,
// smoothed by its place within the square; the carpet itself reads STEPS.
fn carpet(w0: vec2<f32>) -> f32 {
    var w: vec2<f32> = w0;
    var flip: bool = false;
    for (var i = 0; i < STEPS; i = i + 1) {
        let t = 3.0 * w;
        if (abs(t.x) < 0.25 && abs(t.y) < 0.25) {
            w = t;
            flip = !flip;
            continue;
        }
        let three_p = select(0.75, 2.25, flip);
        let floor3p = select(0.0, 2.0, flip);
        let r = vec2<f32>(three_p + 3.0 * w.x, three_p + 3.0 * w.y);
        let id = floor(r);
        let dd = sd_box(r - vec2<f32>(1.5), vec2<f32>(0.5));
        if (id.x == 1.0 && id.y == 1.0) {
            return f32(i) + 0.5 - dd;
        }
        w = vec2<f32>(3.0 * w.x - (id.x - floor3p), 3.0 * w.y - (id.y - floor3p));
        flip = !flip;
    }
    return f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;
    let m = carpet(d);
    // a period deeper every hole is two levels smaller: taking them off as the
    // period goes keeps the colors whole across the wrap
    let shifted = m - SHIFT * through;
    let inside = m >= f32(STEPS);
    // a neon rim around every removed square: 1 at its boundary, 0 at its
    // center and at the far edge of the kept cell around it
    let rim = 1.0 - abs(fract(shifted) - 0.5) * 2.0;
    // the rim's hue walks the accents by level
    var rgb = gradient(shifted / 8.0) * (0.12 + 0.55 * rim) + u.accents[2] * (0.10 * rim * rim);
    if (inside) {
        // the carpet itself: dark, tinted by the cool accent
        rgb = u.accents[0] * 0.18;
    }
    // rims smaller than a couple of pixels fade into the carpet: below that
    // they are noise. The level that is a pixel wide moves two levels a
    // period, with the zoom.
    let finest = log(u.resolution.x / (2.0 * WIDTH)) / log(3.0) - 1.0 + SHIFT * through;
    let seen = 1.0 - smoothstep(finest - 1.5, finest, m);
    rgb = mix(u.accents[0] * 0.18, rgb, seen);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.70 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble runs a faint sparkle along the rims
    rgb = rgb + u.accents[2] * (0.06 * u.treb * (0.5 + 0.5 * rim));
    return vec4<f32>(rgb * u.fade, u.fade);
}
