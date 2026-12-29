// native/mandelbrot-four: a zoom into the Mandelbrot set that never ends and never
// starts over: four arms thick with spirals, off the 1/4 bulb. Written by mandelbrots.py; change it there.
//
// It zooms into a Misiurewicz point: a c whose orbit of 0 lands, after 17
// steps, on a fixed point A it never leaves. Around such a point the set is
// self-similar: magnify by |2A| = 1.1283 and turn by 91.83 degrees and it is the
// same picture (Tan Lei, 1990). 4 such steps turn it 7.32 degrees short of whole
// turns, so the picture repeats every 0.4829 e-folds of zoom, and u.zoom is
// kept inside that period (crates/scene/src/zoom.rs): at the wrap nothing changes.
//
// zoom-period: 0.48294884732372606
//
// f32 cannot hold a point this deep, so nothing here is a point of the plane:
// a pixel is its offset d from C, and the orbit is carried as its offset from
// C's own orbit (z = Z[n] + w), which f32 holds exactly as well however small.

// The orbit of 0 under z*z + C, C = 0.29962631207254165 + 0.584183585124246i:
// the last is the fixed point A, and every later step is A again.
const LAST: i32 = 17;
const ORBIT: array<vec2<f32>, 18> = array<vec2<f32>, 18>(
    vec2<f32>(0.0, 0.0),
    vec2<f32>(0.29962631207254165, 0.584183585124246),
    vec2<f32>(0.04813177783011663, 0.9342571314924331),
    vec2<f32>(-0.57089340763484, 0.6741184985026376),
    vec2<f32>(0.17110984493001064, -0.1855160283954591),
    vec2<f32>(0.29448869431288915, 0.520696347422689),
    vec2<f32>(0.11522521693132226, 0.8908619600962424),
    vec2<f32>(-0.4807318692571071, 0.789483110340151),
    vec2<f32>(-0.09255413932038503, -0.1748757976372255),
    vec2<f32>(0.27761103617862304, 0.6165545430008044),
    vec2<f32>(-0.0034453050142203567, 0.9265082762104273),
    vec2<f32>(-0.5587794036872348, 0.5777993779047571),
    vec2<f32>(0.278008612950479, -0.06154119854870488),
    vec2<f32>(0.3731277818283798, 0.549965618628575),
    vec2<f32>(0.1363884719711975, 0.9945984878457517),
    vec2<f32>(-0.6709980246658761, 0.8554871210885373),
    vec2<f32>(0.0180064468296956, -0.5638767516307653),
    vec2<f32>(-0.01800644682969149, 0.5638767516307642),
);
const PERIOD: f32 = 0.48294884732372606;
// What is left of the period's turns after the whole ones are taken off, in radians.
const TURN: f32 = 0.12768981812836966;
// A period deeper every point takes this many steps more to leave.
const REPEATS: f32 = 4.0;
// The plane's width across the screen at the start of a period: deep enough
// that the repeat is exact to a small part of a pixel.
const WIDTH: f32 = 4e-06;
// The most steps a pixel is given at the start of a period (it grows by
// REPEATS across it, so the same pixels give up at the wrap), and the loop's bound.
const BASE: f32 = 222.0;
const STEPS: i32 = 227;
// How many steps one turn of the colors takes.
const CYCLE: f32 = 30.0;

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

// Smooth escape time of the pixel at offset d from C; STEPS when it has not
// left within `limit` steps.
fn escape(d: vec2<f32>, limit: f32) -> f32 {
    var w: vec2<f32> = vec2<f32>(0.0);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        if (f32(n) > limit) {
            break;
        }
        let at = ORBIT[min(n, LAST)];
        w = 2.0 * mul(at, w) + mul(w, w) + d;
        let z = ORBIT[min(n + 1, LAST)] + w;
        let m = dot(z, z);
        if (m > 65536.0) {
            return f32(n) + 4.0 - log2(log2(m));
        }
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
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;
    let m = escape(d, BASE + REPEATS * through);
    // taking the period's extra steps off as it goes keeps the colors whole across the wrap
    var rgb = gradient((m - REPEATS * through) / CYCLE);
    if (m >= f32(STEPS)) {
        // the set itself, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.12;
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
