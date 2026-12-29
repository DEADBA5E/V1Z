// native/newton-secant: the secant method for z^3 - 1, colored through the
// three accent colors.
//
// The secant method trades the derivative for a secant through the last two
// iterates: z' = z - f(z)(z - z_prev)/(f(z) - f(z_prev)). Seeded from the
// pixel and a point just beside it, its basins are shredded: chains of
// bubbles torn into streamers, and pockets of black where the dance never
// settles. The seed offset rides a slow circle, so the shredding breathes
// and never repeats against the beat.
//
// Convergence is the golden-ratio order, so the smooth count is
// n - log_phi(-ln err); the pockets are left dark, tinted by the cool accent.

const WIDTH: f32 = 3.4;
const STEPS: i32 = 96;
const TOL: f32 = 0.00001;
// the seed offset's ride: reach and rate
const REACH: f32 = 0.004;
const RATE: f32 = 0.041;
// 1 / log2(phi), the golden-ratio-order smooth count factor
const LOGPHI: f32 = 1.4404200904125564;

const ROOTS: array<vec2<f32>, 3> = array<vec2<f32>, 3>(
    vec2<f32>(1.0, 0.0),
    vec2<f32>(-0.5, 0.8660254037844386),
    vec2<f32>(-0.5, -0.8660254037844386),
);

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// a / b, with b kept off zero so no pixel can make NaN.
fn cdiv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let d = max(dot(b, b), 1e-30);
    return vec2<f32>(a.x * b.x + a.y * b.y, a.y * b.x - a.x * b.y) / d;
}

// f(z) = z^3 - 1
fn f(z: vec2<f32>) -> vec2<f32> {
    return mul(mul(z, z), z) - vec2<f32>(1.0, 0.0);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = ((in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect)) * WIDTH;
    // the seed pair: the pixel and a point just beside it, offset on a slow circle
    let off = REACH * vec2<f32>(cos(RATE * u.time), sin(RATE * u.time));
    var z0: vec2<f32> = p;
    var z1: vec2<f32> = p * 1.01 + off;
    var f0 = f(z0);
    var rgb: vec3<f32>;
    var done: bool = false;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let f1 = f(z1);
        let z2 = z1 - cdiv(mul(f1, z1 - z0), f1 - f0);
        z0 = z1;
        f0 = f1;
        z1 = z2;
        // an orbit thrown far is chaos: leave it dark
        if (dot(z1, z1) > 1e8) {
            break;
        }
        var best: i32 = 0;
        var err: f32 = 1e30;
        for (var k: i32 = 0; k < 3; k = k + 1) {
            let dd = distance(z1, ROOTS[k]);
            if (dd < err) {
                err = dd;
                best = k;
            }
        }
        if (err < TOL) {
            // golden-ratio order: n - log_phi(-ln err) is continuous in z
            let e = clamp(-log(max(err, 1e-30)), 0.0, 40.0);
            let s = f32(n) - log2(max(e, 0.001)) * LOGPHI;
            let band = 0.5 + 0.5 * cos(s * 0.8);
            rgb = u.accents[u32(best)] * (0.22 + 0.78 * band);
            // the streamers glow where the count runs high
            let rim = smoothstep(20.0, 48.0, s);
            rgb = rgb + u.accents[2] * (0.4 * rim * (0.35 + 0.65 * u.bass));
            done = true;
            break;
        }
    }
    if (!done) {
        // the chaos pockets, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.12;
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
