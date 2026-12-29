// native/mandelbrot-double: a zoom into the Mandelbrot set that never ends and never
// starts over: two arms winding round each other, above the period-2 bulb. Written by mandelbrots.py; change it there.
//
// It zooms into a Misiurewicz point: a c whose orbit of 0 lands, after 21
// steps, on a fixed point A it never leaves. Around such a point the set is
// self-similar: magnify by |2A| = 1.1748 and turn by 168.97 degrees and it is the
// same picture (Tan Lei, 1990). 17 such steps turn it 7.54 degrees short of whole
// turns, so the picture repeats every 2.7386 e-folds of zoom, and u.zoom is
// kept inside that period (crates/scene/src/zoom.rs): at the wrap nothing changes.
//
// zoom-period: 2.738590781918411
//
// f32 cannot hold a point this deep, so nothing here is a point of the plane:
// a pixel is its offset d from C, and the orbit is carried as its offset from
// C's own orbit (z = Z[n] + w), which f32 holds exactly as well however small.

// The orbit of 0 under z*z + C, C = -0.8963108757633833 + 0.24200858188993965i:
// the last is the fixed point A, and every later step is A again.
const LAST: i32 = 21;
const ORBIT: array<vec2<f32>, 22> = array<vec2<f32>, 22>(
    vec2<f32>(0.0, 0.0),
    vec2<f32>(-0.8963108757633833, 0.24200858188993965),
    vec2<f32>(-0.1515058434600398, -0.1918212660621129),
    vec2<f32>(-0.9101522532745171, 0.3001326673065659),
    vec2<f32>(-0.15801336960725632, -0.30432426497078424),
    vec2<f32>(-0.9639559090387521, 0.33818318701250993),
    vec2<f32>(-0.08146774917059474, -0.4099787810265929),
    vec2<f32>(-1.0577564825005115, 0.308808678885821),
    vec2<f32>(0.1271751003532655, -0.4112801819978522),
    vec2<f32>(-1.0492887577177066, 0.1373993850521673),
    vec2<f32>(0.18581743029667086, -0.046334678215191244),
    vec2<f32>(-0.8639296607666305, 0.2247890002107997),
    vec2<f32>(-0.20046651162680895, -0.14639518750243277),
    vec2<f32>(-0.8775556044034343, 0.3007032470050703),
    vec2<f32>(-0.2166294797028987, -0.28575905745327956),
    vec2<f32>(-0.9310407832036215, 0.36581625376292903),
    vec2<f32>(-0.16329546729211408, -0.43917112093416466),
    vec2<f32>(-1.0625167395878041, 0.3854378887182316),
    vec2<f32>(0.08406858008134632, -0.577059835779065),
    vec2<f32>(-1.2222414036758509, 0.1449833798580979),
    vec2<f32>(0.5765429926610535, -0.11240079752492169),
    vec2<f32>(-0.5765429926610581, 0.11240079752492468),
);
const PERIOD: f32 = 2.738590781918411;
// What is left of the period's turns after the whole ones are taken off, in radians.
const TURN: f32 = -0.1316104643429341;
// A period deeper every point takes this many steps more to leave.
const REPEATS: f32 = 17.0;
// The plane's width across the screen at the start of a period: deep enough
// that the repeat is exact to a small part of a pixel.
const WIDTH: f32 = 4e-06;
// The most steps a pixel is given at the start of a period (it grows by
// REPEATS across it, so the same pixels give up at the wrap), and the loop's bound.
const BASE: f32 = 185.0;
const STEPS: i32 = 203;
// How many steps one turn of the colors takes.
const CYCLE: f32 = 34.0;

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
