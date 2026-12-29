// native/apollonian: a zoom into a Kleinian limit set that never ends and
// never starts over, colored through the three accent colors.
//
// The set is the attractor of three similitudes, z -> (z + d) / L for the
// three digits d in {0, 1, w}, where L = rho e^{i theta}, w = e^{i theta},
// rho = 2, theta = 2 pi / 3. It is a spiral gasket: the limit set of the
// group these maps and their inverses generate, and near 0 (a fixed point of
// the loxodromic inverse z -> L z) it is exactly self-similar under z -> L z.
// Magnify by rho and turn by theta and the picture is the same; three such
// steps turn exactly once round, so the picture repeats every 3 ln 2 e-folds
// with no residual turn, and u.zoom is kept inside that period: at the wrap
// nothing changes.
//
// zoom-period: 2.0794415416798357
//
// A pixel is carried as its offset from 0, and the orbit is the inverse
// iteration w -> L w - d (d the digit nearest L w), which f32 holds exactly
// however deep: near 0 the only digit is 0, so the arithmetic is exact.

const LAMBDA: vec2<f32> = vec2<f32>(-1.0, 1.7320508075688772);
const OMEGA: vec2<f32> = vec2<f32>(-0.5, 0.8660254037844386);
const PERIOD: f32 = 2.0794415416798357;
const TURN: f32 = 0.0;
const WIDTH: f32 = 1.0;
const STEPS: i32 = 200;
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

// The digit in {0, 1, w} nearest p.
fn nearest(p: vec2<f32>) -> vec2<f32> {
    let d0 = dot(p, p);
    let d1 = dot(p - vec2<f32>(1.0, 0.0), p - vec2<f32>(1.0, 0.0));
    let dw = dot(p - OMEGA, p - OMEGA);
    if (d0 < d1 && d0 < dw) {
        return vec2<f32>(0.0, 0.0);
    }
    if (d1 < dw) {
        return vec2<f32>(1.0, 0.0);
    }
    return OMEGA;
}

// Smooth escape time of the pixel at offset d from 0; STEPS when it stays.
fn escape(d: vec2<f32>) -> f32 {
    var w: vec2<f32> = d;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let m = dot(w, w);
        if (m > 65536.0) {
            return f32(n) + 1.0 - log2(log2(m));
        }
        let lw = mul(LAMBDA, w);
        w = lw - nearest(lw);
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
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;
    let m = escape(d);
    // a period deeper every point takes three steps more to leave: taking
    // them off as the period goes keeps the colors whole across the wrap
    var rgb = gradient((m - SHIFT * through) / 4.0);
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
