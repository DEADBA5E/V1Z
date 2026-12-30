// native/newton-spiral: a zoom into infinity under a relaxed Newton's map
// that never ends and never starts over: two spiral arms of bubbles winding
// out of the point at infinity.
//
// The relaxed Newton's map for f(z) = z^3 - 1 is N(z) = z - a f/f' with the
// complex relaxation a = 1 + 0.75 e^(2i). The roots still attract (their
// multiplier is 1 - a, |1 - a| = 0.75 < 1), but orbits spiral into them, and
// the basin boundaries wind into spiral arms. Infinity is a repelling fixed
// point with multiplier mu = 1/(1 - a/3), |mu| = 1.2445, arg mu = 16.4
// degrees: magnify by |mu| and turn by arg mu and the picture is the same
// (asymptotically, Tan Lei style), so the picture repeats every ln|mu|
// e-folds with the turn applied across it, and u.zoom is kept inside that
// period: at the wrap nothing changes.
//
// zoom-period: 0.21874107091900036
//
// f32 cannot hold a point this deep, so nothing here is a point of the plane:
// a pixel is its offset from the point at infinity, carried inverted.

const PERIOD: f32 = 0.21874107091900036;
// What one period turns, in radians.
const TURN: f32 = 0.28682379285377574;
// The plane's width across the screen at the start of a period (in w = 1/z).
const WIDTH: f32 = 0.001;
// The most steps a pixel is given at the start of a period. This once ran
// 110 deep; it is trimmed to 88 so the scene stays fast enough on a phone
// GPU (the spiral arms still wind for ~12 color bands), and the unit-circle
// band gate on the root check below does the rest of the work.
const BASE: f32 = 88.0;
const STEPS: i32 = 90;
// A period deeper every point takes one step more to converge.
const SHIFT: f32 = 1.0;
const TOL: f32 = 0.001;
// All three roots sit on the unit circle, so by the triangle inequality only
// z this near the circle can be within TOL of one: everywhere else the
// per-root distance check is skipped (the check is the bulk of an iteration's
// work). (1 - TOL)^2 and (1 + TOL)^2.
const ROOT_BAND_LO: f32 = 0.998001;
const ROOT_BAND_HI: f32 = 1.002001;
// The relaxation a = 1 + 0.75 e^(2i), and ln|1 - a| for the smooth count.
const A: vec2<f32> = vec2<f32>(0.6878898725896432, 0.6819730701192612);
const ONE_MINUS_A_OVER3: vec2<f32> = vec2<f32>(0.7707033758034523, -0.22732435670642043);
const LN_Q: f32 = -0.2876820724517809;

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
fn newton(w: vec2<f32>, limit: f32) -> vec3<f32> {
    // the pixel is an offset from infinity: work in z = 1/w
    var z: vec2<f32> = cdiv(vec2<f32>(1.0, 0.0), w);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        if (f32(n) > limit) {
            break;
        }
        let z2 = mul(z, z);
        // N(z) = z(1 - a/3) + a/(3z^2), carried so big z cannot overflow f32
        z = mul(ONE_MINUS_A_OVER3, z) + mul(A, cdiv(vec2<f32>(1.0, 0.0), 3.0 * z2));
        // an orbit thrown far is on the Julia boundary: leave it dark
        let m2 = dot(z, z);
        if (m2 > 1e16) {
            break;
        }
        // only when z is near the unit circle can it be within TOL of a root
        if (m2 >= ROOT_BAND_LO && m2 <= ROOT_BAND_HI) {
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
                // geometric convergence at rate |1 - a|: n + ln(err/tol)/ln q
                // is continuous in z
                let s = f32(n) + clamp(log(max(err, 1e-30) / TOL) / LN_Q, 0.0, 8.0);
                return vec3<f32>(f32(best), s, 1.0);
            }
        }
    }
    return vec3<f32>(0.0, f32(STEPS), 0.0);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // how far through the period: 0 to 1
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let w = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;
    let got = newton(w, BASE + SHIFT * through);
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
        let rim = smoothstep(24.0, 44.0, s);
        rgb = rgb + u.accents[2] * (0.35 * rim * (0.4 + 0.6 * u.bass));
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
