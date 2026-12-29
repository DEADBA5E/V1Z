// native/mandelbrot-seahorse: a zoom into the Mandelbrot set that never ends and never
// starts over: seahorse valley, where the big disc and the small one meet: a two-armed spiral of seahorses. Written by mandelbrots.py; change it there.
//
// It zooms into a Misiurewicz point: a c whose orbit of 0 lands, after 17
// steps, on a fixed point A it never leaves. Around such a point the set is
// self-similar: magnify by |2A| = 1.0738 and turn by 170.74 degrees and it is the
// same picture (Tan Lei, 1990). 2 such steps turn it 18.53 degrees short of whole
// turns, so the picture repeats every 0.1425 e-folds of zoom, and u.zoom is
// kept inside that period (crates/scene/src/zoom.rs): at the wrap nothing changes.
//
// zoom-period: 0.14247412160837178
//
// f32 cannot hold a point this deep, so nothing here is a point of the plane:
// a pixel is its offset d from C, and the orbit is carried as its offset from
// C's own orbit (z = Z[n] + w), which f32 holds exactly as well however small.

// The orbit of 0 under z*z + C, C = -0.803252943233743 + 0.17804437382008653i:
// the last is the fixed point A, and every later step is A again.
const LAST: i32 = 17;
const ORBIT: array<vec2<f32>, 18> = array<vec2<f32>, 18>(
    vec2<f32>(0.0, 0.0),
    vec2<f32>(-0.803252943233743, 0.17804437382008653),
    vec2<f32>(-0.18973745146905896, -0.10798496077430003),
    vec2<f32>(-0.7789133944971965, 0.2190219563286905),
    vec2<f32>(-0.24451748446064447, -0.16315389712670758),
    vec2<f32>(-0.7700833371744137, 0.2578323348308331),
    vec2<f32>(-0.27670210992438005, -0.21906039585591103),
    vec2<f32>(-0.7746763426296877, 0.29927332128848755),
    vec2<f32>(-0.2926940282386761, -0.2856355501447234),
    vec2<f32>(-0.7991708165736389, 0.34525201338014544),
    vec2<f32>(-0.28377790191381036, -0.3737862930933209),
    vec2<f32>(-0.8624392385235848, 0.39018895385641295),
    vec2<f32>(-0.2116989228001641, -0.4949841546683914),
    vec2<f32>(-1.003445822691775, 0.3876195985129831),
    vec2<f32>(0.05340162269246407, -0.5998661600225452),
    vec2<f32>(-1.1602406198677484, 0.11397672113308406),
    vec2<f32>(0.5299146597971054, -0.08643646933579935),
    vec2<f32>(-0.5299146597970996, 0.08643646933580044),
);
const PERIOD: f32 = 0.14247412160837178;
// What is left of the period's turns after the whole ones are taken off, in radians.
const TURN: f32 = -0.32337998794662504;
// A period deeper every point takes this many steps more to leave.
const REPEATS: f32 = 2.0;
// The plane's width across the screen at the start of a period: deep enough
// that the repeat is exact to a small part of a pixel.
const WIDTH: f32 = 6e-05;
// The most steps a pixel is given at the start of a period (it grows by
// REPEATS across it, so the same pixels give up at the wrap), and the loop's bound.
const BASE: f32 = 300.0;
const STEPS: i32 = 303;
// How many steps one turn of the colors takes.
const CYCLE: f32 = 40.0;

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
