// native/newton-pole: a zoom into the pole of Newton's map for z^3 - 1 that
// never ends and never starts over: six channels of bubbles meeting at a point.
//
// Newton's map for f(z) = z^3 - 1 is N(z) = (2z^3 + 1) / (3z^2). Its pole at
// z = 0 is on the Julia set: N(z) ~ 1/(3z^2) throws every small z far out
// toward infinity, where N(z) ~ (2/3)z, so the six preimages of the three
// basin channels meet at the pole in a sixfold junction of bubble chains.
// Near the pole the picture is self-similar: magnify z by sqrt(3/2) and the
// first iterate scales by 2/3, exactly one step of the far orbit, so the
// picture repeats every ln(sqrt(3/2)) e-folds with no turn, and u.zoom is
// kept inside that period (crates/scene/src/zoom.rs): at the wrap nothing
// changes.
//
// zoom-period: 0.2027325540540822
//
// f32 cannot hold a point this deep, so nothing here is a point of the plane:
// a pixel is its offset from the pole.

const PERIOD: f32 = 0.2027325540540822;
// The plane's width across the screen at the start of a period.
const WIDTH: f32 = 0.003;
const BASE: f32 = 96.0;
const STEPS: i32 = 98;
// A period deeper every point takes one step more to converge.
const SHIFT: f32 = 1.0;
const TOL: f32 = 0.00001;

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

// Which root, and how many steps it took (smooth, so the bands are whole);
// STEPS when it has not converged within `limit`.
fn newton(d: vec2<f32>, limit: f32) -> vec3<f32> {
    var z: vec2<f32> = d;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        if (f32(n) > limit) {
            break;
        }
        let z2 = mul(z, z);
        // N(z) = (2/3)z + 1/(3z^2), carried so big z cannot overflow f32
        z = z * (2.0 / 3.0) + cdiv(vec2<f32>(1.0, 0.0), 3.0 * z2);
        // an orbit thrown far is on the Julia boundary: leave it dark
        if (dot(z, z) > 1e24) {
            break;
        }
        var best: i32 = 0;
        var err: f32 = 1e30;
        for (var k: i32 = 0; k < 3; k = k + 1) {
            let dd = distance(z, ROOTS[k]);
            if (dd < err) {
                err = dd;
                best = k;
            }
        }
        if (err < TOL) {
            // quadratic convergence: n - log2(-ln err) is continuous in z
            let e = clamp(-log(max(err, 1e-30)), 0.0, 40.0);
            let s = f32(n) - log2(max(e, 0.001));
            return vec3<f32>(f32(best), s, 1.0);
        }
    }
    return vec3<f32>(0.0, f32(STEPS), 0.0);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // how far through the period: 0 to 1
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let d = p * scale;
    let got = newton(d, BASE + SHIFT * through);
    // taking the period's extra step off as it goes keeps the colors whole across the wrap
    let s = got.y - SHIFT * through;
    var rgb: vec3<f32>;
    if (got.z < 0.5) {
        // the Julia set itself, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.12;
    } else {
        let k = u32(got.x);
        let band = 0.5 + 0.5 * cos(s * 0.9);
        rgb = u.accents[k] * (0.25 + 0.75 * band);
        // the bubble rims glow with the hot accent where the count runs high
        let rim = smoothstep(28.0, 48.0, s);
        rgb = rgb + u.accents[2] * (0.35 * rim * (0.4 + 0.6 * u.bass));
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
