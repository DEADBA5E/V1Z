// native/newton-trinomial: Newton's method for the trinomial z^5 + z - 1,
// colored through the accent colors.
//
// z^5 + z - 1 has no formula for its roots (it is the textbook quintic that
// proves Abel right), but Newton's method finds them anyway: one real root
// 0.7549 and two conjugate pairs. Its five basins are asymmetric - an
// organic, off-balance web of bubble chains, nothing like z^n - 1's mandala.
// The camera drifts on a small orbit and turns slowly, the two rates in
// irrational ratio, so the picture never repeats and never starts over.
//
// Convergence is quadratic, so the smooth count n - log2(-ln err) shades
// the basins without banding.

const WIDTH: f32 = 3.4;
const CENTER: vec2<f32> = vec2<f32>(-0.1, 0.0);
const STEPS: i32 = 64;
const TOL: f32 = 0.00001;
// the camera's ride: orbit and turn rates in irrational ratio
const ORBIT_X: f32 = 0.013;
const ORBIT_Y: f32 = 0.018384776310850235;
const SPIN: f32 = 0.011;
const REACH: f32 = 0.15;

// the five roots, sorted by angle
const ROOTS: array<vec2<f32>, 5> = array<vec2<f32>, 5>(
    vec2<f32>(-0.87743883, -0.74486177),
    vec2<f32>(0.5, -0.86602540),
    vec2<f32>(0.75487767, 0.0),
    vec2<f32>(0.5, 0.86602540),
    vec2<f32>(-0.87743883, 0.74486177),
);

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// a / b, with b kept off zero so no pixel can make NaN.
fn cdiv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let d = max(dot(b, b), 1e-30);
    return vec2<f32>(a.x * b.x + a.y * b.y, a.y * b.x - a.x * b.y) / d;
}

// the five basins: the three accents and two mixes
fn basin_color(k: i32) -> vec3<f32> {
    if (k == 0) {
        return u.accents[0];
    }
    if (k == 1) {
        return u.accents[2];
    }
    if (k == 2) {
        return u.accents[1];
    }
    if (k == 3) {
        return mix(u.accents[1], u.accents[2], 0.5);
    }
    return mix(u.accents[0], u.accents[2], 0.5);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let center = CENTER + REACH * vec2<f32>(cos(ORBIT_X * u.time), sin(ORBIT_Y * u.time));
    let spin = SPIN * u.time;
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let d = mul(p, vec2<f32>(cos(-spin), sin(-spin))) * WIDTH;
    var z: vec2<f32> = d + center;
    var rgb: vec3<f32>;
    var done: bool = false;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let z2 = mul(z, z);
        let z4 = mul(z2, z2);
        // f/f' = (z^5 + z - 1)/(5 z^4 + 1) = (z + (z - 1)/z^4)/(5 + 1/z^4),
        // carried so big z cannot overflow f32
        let v4 = cdiv(vec2<f32>(1.0, 0.0), z4);
        z = z - cdiv(z + mul(z - vec2<f32>(1.0, 0.0), v4), vec2<f32>(5.0, 0.0) + v4);
        // an orbit thrown far is on the Julia boundary: leave it dark
        if (dot(z, z) > 1e12) {
            break;
        }
        var best: i32 = 0;
        var err: f32 = 1e30;
        for (var k: i32 = 0; k < 5; k = k + 1) {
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
            let band = 0.5 + 0.5 * cos(s * 0.9);
            rgb = basin_color(best) * (0.22 + 0.78 * band);
            // the chains glow where the count runs high
            let rim = smoothstep(10.0, 22.0, s);
            rgb = rgb + u.accents[2] * (0.4 * rim * (0.35 + 0.65 * u.bass));
            done = true;
            break;
        }
    }
    if (!done) {
        // the Julia set itself, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.12;
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
