// native/julia: a zoom into a repelling fixed point A of z*z + c that never
// ends and never starts over, colored through the three accent colors.
//
// Work in the offset w from A: since A = A*A + c, the iteration is exactly
//     w' = 2A*w + w*w
// which f32 carries at any depth however deep (no point of the plane is ever
// stored, only an offset). At a repelling fixed point the Julia set is
// self-similar: magnify by |2A| and turn by arg(2A) and the picture is the
// same (Tan Lei, 1990). Here arg(2A) = 2*pi/3, so three such steps turn
// exactly once round and the picture repeats every 3 ln|2A| e-folds, with no
// residual turn: at the wrap nothing changes.
//
// zoom-period: 0.6694306539426293
//
// A = 0.625 e^{i 2pi/3}, so c = A - A*A = -0.117187 + 0.879557i: a spiral
// Julia set of three arms, the set itself filled and dark and the escape
// around it colored by the accents.

const A: vec2<f32> = vec2<f32>(-0.312500000, 0.541265905);
const TWO_A: vec2<f32> = vec2<f32>(-0.625000000, 1.082531810);
const PERIOD: f32 = 0.6694306539426293;
// Three turns of arg(2A) are exactly one whole turn: nothing is left over.
const TURN: f32 = 0.0;
// The plane's width across the screen at the start of a period: deep enough
// that the repeat is exact to a small part of a pixel.
const WIDTH: f32 = 0.00004;
const STEPS: i32 = 220;
// A period deeper every point takes three steps more to leave.
const SHIFT: f32 = 3.0;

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

// Smooth escape time of the pixel at offset d from A; STEPS when it stays.
fn escape(d: vec2<f32>) -> f32 {
    var w: vec2<f32> = d;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        w = mul(TWO_A, w) + mul(w, w);
        let z = A + w;
        let m = dot(z, z);
        if (m > 65536.0) {
            return f32(n) + 1.0 - log2(log2(m));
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
    // a period deeper every point takes three steps more to leave: taking
    // them off as the period goes keeps the colors whole across the wrap
    var rgb = gradient((m - SHIFT * through) / 24.0);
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
