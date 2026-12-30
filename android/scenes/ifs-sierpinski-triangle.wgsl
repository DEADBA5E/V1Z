// native/ifs-sierpinski-triangle: the Sierpinski gasket as an endless zoom
// into its own corner, colored through the three accent colors.
//
// The right-triangle gasket is the points (x, y) in the unit square that never
// have a 1 in the same binary digit of x and y; the fold below reads those
// digits (scale by 2, look at the integer parts, drop them) and reports the
// level at which a pixel first lands in the removed top-right quadrant. Near
// the corner (0, 0) the fold is a pure scale by 2, so the gasket is exactly
// self-similar and the zoom repeats every ln 2 e-folds with no turn.
//
// zoom-period: 0.6931471805599453

const PERIOD: f32 = 0.6931471805599453;
const TURN: f32 = 0.0;
const WIDTH: f32 = 1.5;
const STEPS: i32 = 26;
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

// The level at which the pixel's offset falls into a removed quadrant; the
// gasket itself reads STEPS.
fn sierpinski(w: vec2<f32>) -> f32 {
    var p = w;
    for (var i: i32 = 0; i < STEPS; i = i + 1) {
        p = p * 2.0;
        let ix = floor(p.x);
        let iy = floor(p.y);
        if (ix >= 1.0 && iy >= 1.0) {
            return f32(i) + 0.5;
        }
        p = p - vec2<f32>(ix, iy);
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
    let w = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;

    var rgb: vec3<f32>;
    if (w.x < 0.0 || w.y < 0.0) {
        // outside the gasket's corner: a deep, still field
        rgb = u.accents[0] * 0.05;
    } else {
        let m = sierpinski(w);
        // a period deeper every removed triangle is one level finer
        let shifted = m - SHIFT * through;
        rgb = gradient(shifted / 4.0);
        // a rim around every removed triangle
        let rim = 1.0 - abs(fract(shifted) - 0.5) * 2.0;
        rgb = rgb * (0.5 + 0.5 * rim) + u.accents[2] * (0.15 * rim);
        if (m >= f32(STEPS)) {
            // the gasket itself: dark, tinted by the cool accent
            rgb = u.accents[0] * 0.10;
        }
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
