// native/newton-roots: Newton's method for a cubic whose three roots are on
// the move, colored through the three accent colors.
//
// The polynomial is (z - r0)(z - r1)(z - r2) with each root riding the unit
// circle: r_k = exp(i(2 pi k / 3 + A sin(w_k t + p_k))), the three w_k in
// irrational ratio so the dance never repeats and never starts over. As the
// roots wander, their three basins of attraction swirl and the bubble chains
// on the boundaries stretch and relax. f and f' are built straight from the
// roots each frame, so the motion is the polynomial's, not a camera's.
//
// A pixel is iterated to a root, colored by which root and shaded by the
// smooth count of steps: the fat basins carry the three accents, the Julia
// boundary between them glows with the hot one.

const WIDTH: f32 = 3.4;
const STEPS: i32 = 64;
const TOL: f32 = 0.00001;
// the roots' ride: amplitude and the three irrational rates
const AMP: f32 = 0.4;
const W0: f32 = 0.05;
const W1: f32 = 0.07071067811865475;
const W2: f32 = 0.08660254037844387;
const P0: f32 = 0.0;
const P1: f32 = 1.7;
const P2: f32 = 3.9;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// a / b, with b kept off zero so no pixel can make NaN.
fn cdiv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let d = max(dot(b, b), 1e-30);
    return vec2<f32>(a.x * b.x + a.y * b.y, a.y * b.x - a.x * b.y) / d;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the three wandering roots
    var roots: array<vec2<f32>, 3>;
    roots[0] = vec2<f32>(cos(AMP * sin(W0 * u.time + P0)), sin(AMP * sin(W0 * u.time + P0)));
    roots[1] = vec2<f32>(cos(2.0943951023931953 + AMP * sin(W1 * u.time + P1)), sin(2.0943951023931953 + AMP * sin(W1 * u.time + P1)));
    roots[2] = vec2<f32>(cos(4.1887902047863905 + AMP * sin(W2 * u.time + P2)), sin(4.1887902047863905 + AMP * sin(W2 * u.time + P2)));
    // f(z) = z^3 + a z^2 + b z + c from the roots
    let a = -(roots[0] + roots[1] + roots[2]);
    let b = mul(roots[0], roots[1]) + mul(roots[0], roots[2]) + mul(roots[1], roots[2]);
    let c = -mul(mul(roots[0], roots[1]), roots[2]);

    let p = ((in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect)) * WIDTH;
    var z: vec2<f32> = p;
    var rgb: vec3<f32>;
    var done: bool = false;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let f = mul(mul(z + a, z) + b, z) + c;
        let fp = mul(3.0 * z + 2.0 * a, z) + b;
        z = z - cdiv(f, fp);
        // an orbit thrown far is on the Julia boundary: leave it dark
        if (dot(z, z) > 1e12) {
            break;
        }
        var best: i32 = 0;
        var err: f32 = 1e30;
        for (var k: i32 = 0; k < 3; k = k + 1) {
            let dd = distance(z, roots[k]);
            if (dd < err) {
                err = dd;
                best = k;
            }
        }
        if (err < TOL) {
            // quadratic convergence: n - log2(-ln err) is continuous in z
            let e = clamp(-log(max(err, 1e-30)), 0.0, 40.0);
            let s = f32(n) - log2(max(e, 0.001));
            let band = 0.5 + 0.5 * cos(s * 1.6);
            rgb = u.accents[u32(best)] * (0.22 + 0.78 * band);
            // the boundary glows where the count runs high
            let rim = smoothstep(12.0, 26.0, s);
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
