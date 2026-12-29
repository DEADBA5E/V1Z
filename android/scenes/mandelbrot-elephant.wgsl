// native/mandelbrot-elephant: a zoom into the Mandelbrot set that never ends and never
// starts over: elephant valley: one wide spiral of trunks. Written by mandelbrots.py; change it there.
//
// It zooms into a Misiurewicz point: a c whose orbit of 0 lands, after 15
// steps, on a fixed point A it never leaves. Around such a point the set is
// self-similar: magnify by |2A| = 1.1583 and turn by -21.72 degrees and it is the
// same picture (Tan Lei, 1990). 33 such steps turn it 3.36 degrees short of whole
// turns, so the picture repeats every 4.8509 e-folds of zoom, and u.zoom is
// kept inside that period (crates/scene/src/zoom.rs): at the wrap nothing changes.
//
// zoom-period: 4.850856988757422
//
// f32 cannot hold a point this deep, so nothing here is a point of the plane:
// a pixel is its offset d from C, and the orbit is carried as its offset from
// C's own orbit (z = Z[n] + w), which f32 holds exactly as well however small.

// The orbit of 0 under z*z + C, C = 0.29447552362463314 + 0.016316441734205107i:
// the last is the fixed point A, and every later step is A again.
const LAST: i32 = 15;
const ORBIT: array<vec2<f32>, 16> = array<vec2<f32>, 16>(
    vec2<f32>(0.0, 0.0),
    vec2<f32>(0.29447552362463314, 0.016316441734205107),
    vec2<f32>(0.3809251313677693, 0.025926027180946838),
    vec2<f32>(0.43890732044679825, 0.03606819235369817),
    vec2<f32>(0.4858142450667582, 0.047977629052847824),
    vec2<f32>(0.5281891514448847, 0.06293287301100957),
    vec2<f32>(0.5694987568232805, 0.08279736332155277),
    vec2<f32>(0.6119489542748939, 0.11062243269394467),
    vec2<f32>(0.656719723647643, 0.15170700574701365),
    vec2<f32>(0.7027413034597452, 0.21557440751338547),
    vec2<f32>(0.7418485380381876, 0.31930252199124265),
    vec2<f32>(0.7428606764640614, 0.49006465999642435),
    vec2<f32>(0.606154137283865, 0.7444159714063532),
    vec2<f32>(0.10774322328611541, 0.9187780835905018),
    vec2<f32>(-0.5380690410975203, 0.2143006661555664),
    vec2<f32>(0.5380690410975186, -0.21430066615556576),
);
const PERIOD: f32 = 4.850856988757422;
// What is left of the period's turns after the whole ones are taken off, in radians.
const TURN: f32 = 0.058698100354904525;
// A period deeper every point takes this many steps more to leave.
const REPEATS: f32 = 33.0;
// The plane's width across the screen at the start of a period: deep enough
// that the repeat is exact to a small part of a pixel.
const WIDTH: f32 = 4e-06;
// The most steps a pixel is given at the start of a period (it grows by
// REPEATS across it, so the same pixels give up at the wrap), and the loop's bound.
const BASE: f32 = 191.0;
const STEPS: i32 = 225;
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
