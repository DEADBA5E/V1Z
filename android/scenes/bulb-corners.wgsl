// native/bulb-corners: a zoom into a Cantor dust (the sponge's eight corner
// cubes) that never ends and never starts over, colored through the three
// accent colors.
//
// The corner dust is the points of the square whose ternary digits are never
// 1: the four corner sub-squares kept and the cross removed, over and over.
// Zoom into P = (1/4, 1/4), whose address repeats 00 22 00 22...; the two
// corner maps composed, g(x) = (x + (2,2)) / 9, fix P and, near P, are a
// pure scale by 1/9. So the picture repeats every ln 9 = 2 ln 3 e-folds with
// no turn, and u.zoom is kept inside that period: at the wrap nothing
// changes.
//
// zoom-period: 2.1972245773362196
//
// f32 cannot hold a point this deep, so nothing here is a point of the
// plane: a pixel is its offset w from P, and the fold below carries only
// that offset (it triples each level, staying around the size of the
// picture), so the dust is exact in f32 at any depth however deep.

const PERIOD: f32 = 2.1972245773362196;
const TURN: f32 = 0.0;
// The square's width across the screen at the start of a period.
const WIDTH: f32 = 0.001;
// The levels of the dust resolved at the start of a period.
const STEPS: i32 = 26;
// A period deeper every gap is two levels smaller.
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

// P's orbit under the fold, tripled: the position 3*P_i the pixel is
// classified against, for the cycle 00, 22.
const THREE_P: array<vec2<f32>, 2> = array<vec2<f32>, 2>(
    vec2<f32>(0.75),
    vec2<f32>(2.25),
);

// The corner origin of P's own cell at each level of the cycle.
const P_ORIGIN: array<vec2<f32>, 2> = array<vec2<f32>, 2>(
    vec2<f32>(0.0),
    vec2<f32>(2.0),
);

// The level at which the pixel's offset first lands with a ternary digit 1
// (in the removed cross), smoothed by its place within it; the dust itself
// reads STEPS.
fn dust(w0: vec2<f32>) -> f32 {
    var w: vec2<f32> = w0;
    var cycle: i32 = 0;
    for (var i: i32 = 0; i < STEPS; i = i + 1) {
        let t = 3.0 * w;
        let r = THREE_P[cycle] + t;
        let dx = i32(floor(r.x));
        let dy = i32(floor(r.y));
        if (dx == 1 || dy == 1) {
            // the removed cross: smooth the level by how far in
            var d = 1.0;
            if (dx == 1) {
                d = min(d, min(r.x - 1.0, 2.0 - r.x));
            }
            if (dy == 1) {
                d = min(d, min(r.y - 1.0, 2.0 - r.y));
            }
            return f32(i) + clamp(d, 0.0, 1.0);
        }
        w = t + P_ORIGIN[cycle] - vec2<f32>(f32(dx), f32(dy));
        cycle = (cycle + 1) % 2;
    }
    return f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // how far through the period: 0 to 1
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // a slow sway of the whole face, and a slow drift of the look-at across
    // the neighbourhood on irrational ratios: it never repeats
    let sway = 0.24 * sin(u.time * 0.097) + 0.1 * sin(u.time * 0.061);
    p = mul(p, vec2<f32>(cos(sway), sin(sway)));
    let drift = vec2<f32>(
        sin(u.time * 0.0713) + 0.6 * sin(u.time * 0.0343),
        sin(u.time * 0.0581) + 0.6 * sin(u.time * 0.0419)
    ) * 0.13;
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale + drift * scale;
    let m = dust(d);
    // taking the period's extra levels off as it goes keeps the colors
    // whole across the wrap
    let shifted = m - SHIFT * through;
    var rgb = gradient(shifted / 4.0);
    // the dust itself: dark, tinted by the cool accent
    if (m >= f32(STEPS)) {
        rgb = u.accents[0] * 0.15;
    }
    // gaps smaller than a couple of pixels fade into the dust
    let finest = log(u.resolution.x / (2.0 * WIDTH)) / log(3.0) - 1.0 + SHIFT * through;
    let seen = 1.0 - smoothstep(finest - 1.5, finest, m);
    // the rim of each removed gap glows
    let edge = 1.0 - abs(fract(shifted) - 0.5) * 2.0;
    rgb = rgb * (0.5 + 0.6 * edge) + u.accents[1] * (0.2 * edge * edge);
    rgb = mix(u.accents[0] * 0.15, rgb, seen);
    // depth: the deeper gaps sink toward the dark face
    rgb = rgb * (1.0 - 0.3 * smoothstep(0.0, f32(STEPS), shifted));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.16 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
