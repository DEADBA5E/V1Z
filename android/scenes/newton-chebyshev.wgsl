// native/newton-chebyshev: Chebyshev's method for z^3 = q, colored through
// the three accent colors.
//
// Chebyshev's method adds a curvature term to Newton's step:
// z - (1 + f f''/(2 f'^2)) f/f'. For f(z) = z^3 - q it is
//     C(z) = z - (4 z^3 - q)(z^3 - q) / (9 z^5)
// and its basins wear daisy chains: flowers of bubbles planted along the
// boundaries, petal over petal down to the pole at z = 0. q = e^(3 i phi)
// precesses slowly, so the three roots ride the unit circle and the daisies
// turn with them, never repeating against the beat.
//
// Convergence is cubic, so the smooth step count n - log_3(-ln err) shades
// the basins without banding.

const WIDTH: f32 = 3.4;
const STEPS: i32 = 64;
const TOL: f32 = 0.00001;
// how fast the polynomial turns (q = e^(3 i phi), phi = RATE * time)
const RATE: f32 = 0.023;
// 1 / log2(3): the cubic-convergence smooth count factor
const LOG3: f32 = 0.6309297535714575;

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
    let phi = RATE * u.time;
    let q = vec2<f32>(cos(3.0 * phi), sin(3.0 * phi));
    // the three roots: e^(i phi) times the cube roots of unity
    let turn = vec2<f32>(cos(phi), sin(phi));
    var roots: array<vec2<f32>, 3>;
    roots[0] = turn;
    roots[1] = mul(turn, vec2<f32>(-0.5, 0.8660254037844386));
    roots[2] = mul(turn, vec2<f32>(-0.5, -0.8660254037844386));

    let p = ((in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect)) * WIDTH;
    var z: vec2<f32> = p;
    var rgb: vec3<f32>;
    var done: bool = false;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let z2 = mul(z, z);
        let z3 = mul(z2, z);
        // C(z) = z - (4 z^3 - q)(z^3 - q)/(9 z^5)
        //      = z - ((4 z^3 - q)/(9 z^2))(1 - q/z^3), carried so big z
        // cannot overflow f32
        let w3 = cdiv(q, z3);
        z = z - mul(cdiv(4.0 * z3 - q, 9.0 * z2), vec2<f32>(1.0, 0.0) - w3);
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
            // cubic convergence: n - log_3(-ln err) is continuous in z
            let e = clamp(-log(max(err, 1e-30)), 0.0, 40.0);
            let s = f32(n) - log2(max(e, 0.001)) * LOG3;
            let band = 0.5 + 0.5 * cos(s * 1.1);
            rgb = u.accents[u32(best)] * (0.22 + 0.78 * band);
            // the petals glow where the count runs high
            let rim = smoothstep(9.0, 20.0, s);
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
