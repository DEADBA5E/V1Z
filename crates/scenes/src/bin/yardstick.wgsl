// native/mandelbrot-three: a zoom into the Mandelbrot set that never ends and never
// starts over: three arms that keep turning, off the 1/3 bulb. Written by mandelbrots.py; change it there.
//
// It zooms into a Misiurewicz point: a c whose orbit of 0 lands, after 22
// steps, on a fixed point A it never leaves. Around such a point the set is
// self-similar: magnify by |2A| = 1.1346 and turn by 125.82 degrees and it is the
// same picture (Tan Lei, 1990). 20 such steps turn it 3.69 degrees short of whole
// turns, so the picture repeats every 2.5264 e-folds of zoom, and u.zoom is
// kept inside that period (crates/scene/src/zoom.rs): at the wrap nothing changes.
//
// zoom-period: 2.5264094093972265
//
// f32 cannot hold a point this deep, so nothing here is a point of the plane:
// a pixel is its offset d from C, and the orbit is carried as its offset from
// C's own orbit (z = Z[n] + w), which f32 holds exactly as well however small.

// The orbit of 0 under z*z + C, C = -0.23055188781725558 + 0.7655014194924642i:
// the last is the fixed point A, and every later step is A again.
const LAST: i32 = 22;
const ORBIT: array<vec2<f32>, 23> = array<vec2<f32>, 23>(
    vec2<f32>(0.0, 0.0),
    vec2<f32>(-0.23055188781725558, 0.7655014194924642),
    vec2<f32>(-0.7633901380861329, 0.4125258247109112),
    vec2<f32>(0.18203505905649195, 0.1356651269121475),
    vec2<f32>(-0.21582015175164415, 0.8148930382711826),
    vec2<f32>(-0.848024213737992, 0.4137607411303742),
    vec2<f32>(0.31739522836792744, 0.0637431651469954),
    vec2<f32>(-0.13387534792948388, 0.8059649724099145),
    vec2<f32>(-0.8622088157857294, 0.5497037372917558),
    vec2<f32>(0.21067795540885062, -0.18241739723416472),
    vec2<f32>(-0.21944279373568898, 0.6886387709318683),
    vec2<f32>(-0.6566201049252857, 0.4632677879564635),
    vec2<f32>(-0.014018968983237234, 0.15711953241950805),
    vec2<f32>(-0.25504190379362746, 0.7610961117891646),
    vec2<f32>(-0.7447728065071622, 0.37727861685119213),
    vec2<f32>(0.1817954907621506, 0.20352771087765886),
    vec2<f32>(-0.2389258164509043, 0.8395022596578664),
    vec2<f32>(-0.8782303860211881, 0.3643438938901946),
    vec2<f32>(0.4079902500986001, 0.12554566234116737),
    vec2<f32>(-0.07985755697441971, 0.8679442318471987),
    vec2<f32>(-0.9775018480081568, 0.6268776076017509),
    vec2<f32>(0.3319824401296112, -0.46004662031882304),
    vec2<f32>(-0.33198244012961603, 0.4600466203188169),
);
const PERIOD: f32 = 2.5264094093972265;
// What is left of the period's turns after the whole ones are taken off, in radians.
const TURN: f32 = -0.06448483475080735;
// A period deeper every point takes this many steps more to leave.
const REPEATS: f32 = 20.0;
// The plane's width across the screen at the start of a period: deep enough
// that the repeat is exact to a small part of a pixel.
const WIDTH: f32 = 4e-05;
// The most steps a pixel is given at the start of a period (it grows by
// REPEATS across it, so the same pixels give up at the wrap), and the loop's bound.
const BASE: f32 = 202.0;
const STEPS: i32 = 223;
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
