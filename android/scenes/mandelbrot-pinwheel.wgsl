// native/mandelbrot-pinwheel: a zoom into the Mandelbrot set that never ends and never
// starts over: a pinwheel of spirals near the top of the cardioid. Written by mandelbrots.py; change it there.
//
// It zooms into a Misiurewicz point: a c whose orbit of 0 lands, after 19
// steps, on a fixed point A it never leaves. Around such a point the set is
// self-similar: magnify by |2A| = 1.1443 and turn by 114.38 degrees and it is the
// same picture (Tan Lei, 1990). 22 such steps turn it 3.54 degrees short of whole
// turns, so the picture repeats every 2.9651 e-folds of zoom, and u.zoom is
// kept inside that period (crates/scene/src/zoom.rs): at the wrap nothing changes.
//
// zoom-period: 2.965059375315459
//
// f32 cannot hold a point this deep, so nothing here is a point of the plane:
// a pixel is its offset d from C, and the orbit is carried as its offset from
// C's own orbit (z = Z[n] + w), which f32 holds exactly as well however small.

// The orbit of 0 under z*z + C, C = -0.020464645659063183 + 0.7672848738250254i:
// the last is the fixed point A, and every later step is A again.
const LAST: i32 = 19;
const ORBIT: array<vec2<f32>, 20> = array<vec2<f32>, 20>(
    vec2<f32>(0.0, 0.0),
    vec2<f32>(-0.020464645659063183, 0.7672848738250254),
    vec2<f32>(-0.6087719215377974, 0.7358804477002491),
    vec2<f32>(-0.19138142651376006, -0.128681834512125),
    vec2<f32>(-0.00039680977802736966, 0.8165394999357016),
    vec2<f32>(-0.6872012431563088, 0.7666368521095853),
    vec2<f32>(-0.13595116007598107, -0.2863827218132672),
    vec2<f32>(-0.08399699108623333, 0.8451530003374867),
    vec2<f32>(-0.7276927451269782, 0.6253042557533229),
    vec2<f32>(0.11806667338815703, -0.1427738669924099),
    vec2<f32>(-0.02690928339008379, 0.7335712027799114),
    vec2<f32>(-0.5578672456744612, 0.727805123060207),
    vec2<f32>(-0.23894907901533646, -0.04475240495369448),
    vec2<f32>(0.03462923895407487, 0.7886719657198388),
    vec2<f32>(-0.6412689309809193, 0.8219070937396099),
    vec2<f32>(-0.2847700745571441, -0.28684209291104235),
    vec2<f32>(-0.021649036561368823, 0.930652962193835),
    vec2<f32>(-0.8861109009151873, 0.7269893938160643),
    vec2<f32>(0.23621430434061302, -0.5211015795952519),
    vec2<f32>(-0.23621430434061014, 0.5211015795952514),
);
const PERIOD: f32 = 2.965059375315459;
// What is left of the period's turns after the whole ones are taken off, in radians.
const TURN: f32 = -0.06172846428918888;
// A period deeper every point takes this many steps more to leave.
const REPEATS: f32 = 22.0;
// The plane's width across the screen at the start of a period: deep enough
// that the repeat is exact to a small part of a pixel.
const WIDTH: f32 = 4e-06;
// The most steps a pixel is given at the start of a period (it grows by
// REPEATS across it, so the same pixels give up at the wrap), and the loop's bound.
const BASE: f32 = 207.0;
const STEPS: i32 = 230;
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
