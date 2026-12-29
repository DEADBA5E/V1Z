// native/droste-dragon: a zoom into the Heighway dragon that never ends and
// never starts over, colored through the three accent colors.
//
// The dragon tile is the attractor of two similitudes:
//   w1(z) = (1+i)/2 * z        (fixed point 0)
//   w2(z) = (1-i)/2 * z + (1+i)/2
// the curve traced by folding a strip of paper in half, again and again, and
// opening every crease to a right angle. Near 0 the tile is exactly
// self-similar: magnify by sqrt(2) and turn 45 degrees and the picture is the
// same. So the picture repeats every ln(sqrt(2)) e-folds with a 45 degree
// turn, and u.zoom is kept inside that period: at the wrap nothing changes.
//
// zoom-period: 0.34657359027997265
//
// The pixel is carried as its offset from 0 and inverse-iterated toward the
// whole tile: under the inverses g1(w) = (1-i)w and g2(w) = (1+i)(w-(1+i)/2)
// the radius grows by sqrt(2) a step, so one zoom period is exactly one step.

const PERIOD: f32 = 0.34657359027997265;
const TURN: f32 = -0.7853981633974483;
const WIDTH: f32 = 1.4;
const STEPS: i32 = 48;
// one period deeper every point takes one step more to leave
const SHIFT: f32 = 1.0;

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

// Smooth escape time of the pixel at offset d from 0; STEPS when it stays.
// The inverse orbit doubles the square of the radius every two steps, so the
// smooth part is n + 16 - log2(|w|^2) at |w|^2 = 65536.
fn escape(d: vec2<f32>) -> f32 {
    var w: vec2<f32> = d;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let m = dot(w, w);
        if (m > 65536.0) {
            return f32(n) + 16.0 - log2(m);
        }
        let d1 = dot(w - vec2<f32>(1.0, 0.0), w - vec2<f32>(1.0, 0.0));
        if (m <= d1) {
            // g1(w) = (1 - i) w
            w = mul(vec2<f32>(1.0, -1.0), w);
        } else {
            // g2(w) = (1 + i)(w - (1+i)/2)
            w = mul(vec2<f32>(1.0, 1.0), w - vec2<f32>(0.5, 0.5));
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
    let m = escape(d);
    // one period deeper every band is one step finer: taking it off keeps the
    // colors whole across the wrap
    var rgb = gradient((m - SHIFT * through) / 6.0);
    // deepen the darks: the bands stand off the tile like lacquer
    rgb = rgb * rgb * 1.5;
    if (m >= f32(STEPS)) {
        // the dragon itself: a lacquered body tinted by the cool accent
        rgb = u.accents[0] * 0.10;
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.66 + 0.55 * kick) + u.accents[1] * (0.16 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
