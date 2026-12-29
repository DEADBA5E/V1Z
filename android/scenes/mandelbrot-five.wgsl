// native/mandelbrot-five: a zoom into the Mandelbrot set that never ends and never
// starts over: five arms, off the 2/5 bulb. Written by mandelbrots.py; change it there.
//
// It zooms into a Misiurewicz point: a c whose orbit of 0 lands, after 21
// steps, on a fixed point A it never leaves. Around such a point the set is
// self-similar: magnify by |2A| = 1.1206 and turn by 144.33 degrees and it is the
// same picture (Tan Lei, 1990). 5 such steps turn it 1.67 degrees short of whole
// turns, so the picture repeats every 0.5693 e-folds of zoom, and u.zoom is
// kept inside that period (crates/scene/src/zoom.rs): at the wrap nothing changes.
//
// zoom-period: 0.5692582977294293
//
// f32 cannot hold a point this deep, so nothing here is a point of the plane:
// a pixel is its offset d from C, and the orbit is carried as its offset from
// C's own orbit (z = Z[n] + w), which f32 holds exactly as well however small.

// The orbit of 0 under z*z + C, C = -0.5556948471088401 + 0.6240869558785471i:
// the last is the fixed point A, and every later step is A again.
const LAST: i32 = 21;
const ORBIT: array<vec2<f32>, 22> = array<vec2<f32>, 22>(
    vec2<f32>(0.0, 0.0),
    vec2<f32>(-0.5556948471088401, 0.6240869558785471),
    vec2<f32>(-0.6363826125032745, -0.06951685518055428),
    vec2<f32>(-0.15554461076654136, 0.712565591704173),
    vec2<f32>(-1.0392504436510435, 0.4024154806640355),
    vec2<f32>(0.3624084184419838, -0.21233397774574647),
    vec2<f32>(-0.4694407034565512, 0.4701837137658844),
    vec2<f32>(-0.5563929977377375, 0.18264020919040613),
    vec2<f32>(-0.2794791251903694, 0.420847488880752),
    vec2<f32>(-0.6546988745889006, 0.3888507798166346),
    vec2<f32>(-0.27826915968487187, 0.11492662002061305),
    vec2<f32>(-0.4914692498664778, 0.56012588792143),
    vec2<f32>(-0.6278938338642921, 0.07351765594346704),
    vec2<f32>(-0.16684902623946285, 0.5317643901844281),
    vec2<f32>(-0.8106296162199998, 0.4466382144963599),
    vec2<f32>(-0.09806016706435228, -0.10002937293419323),
    vec2<f32>(-0.5560849261937594, 0.643704749921086),
    vec2<f32>(-0.6608202070398891, -0.09182206082233169),
    vec2<f32>(-0.1274427919302582, 0.7454427023654322),
    vec2<f32>(-1.0951380044037395, 0.4340843574515728),
    vec2<f32>(0.45520317219642026, -0.32667759804624286),
    vec2<f32>(-0.45520317219641887, 0.3266775980462334),
);
const PERIOD: f32 = 0.5692582977294293;
// What is left of the period's turns after the whole ones are taken off, in radians.
const TURN: f32 = 0.029216872980127206;
// A period deeper every point takes this many steps more to leave.
const REPEATS: f32 = 5.0;
// The plane's width across the screen at the start of a period: deep enough
// that the repeat is exact to a small part of a pixel.
const WIDTH: f32 = 4e-06;
// The most steps a pixel is given at the start of a period (it grows by
// REPEATS across it, so the same pixels give up at the wrap), and the loop's bound.
const BASE: f32 = 236.0;
const STEPS: i32 = 242;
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
