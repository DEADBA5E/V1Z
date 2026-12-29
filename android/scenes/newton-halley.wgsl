// native/newton-halley: Halley's method for z^4 = q, colored through the
// accent colors.
//
// Halley's method is Newton's cubic-order cousin: z - f/f' / (1 - f f''/(2 f'^2)).
// For f(z) = z^4 - q it is the clean rational map
//     H(z) = z (3 z^4 + 5q) / (5 z^4 + 3q)
// whose four basins are fat and round, their boundaries chains of four-colored
// bubbles that accumulate at the pole z = 0 and at infinity. q = e^(4 i phi)
// precesses slowly, so the four roots ride the unit circle and the whole
// web turns with them, never repeating against the beat.
//
// Convergence is cubic, so the smooth step count n - log_3(-ln err) shades
// the basins without banding.

const WIDTH: f32 = 3.0;
const STEPS: i32 = 48;
const TOL: f32 = 0.00001;
// how fast the polynomial turns (q = e^(4 i phi), phi = RATE * time)
const RATE: f32 = 0.03;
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

// the four basins: the three accents and one mix
fn basin_color(k: i32) -> vec3<f32> {
    if (k == 0) {
        return u.accents[0];
    }
    if (k == 1) {
        return u.accents[1];
    }
    if (k == 2) {
        return u.accents[2];
    }
    return mix(u.accents[0], u.accents[1], 0.5);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let phi = RATE * u.time;
    let q = vec2<f32>(cos(4.0 * phi), sin(4.0 * phi));
    // the four roots: e^(i phi) times the fourth roots of unity
    let turn = vec2<f32>(cos(phi), sin(phi));
    var roots: array<vec2<f32>, 4>;
    roots[0] = turn;
    roots[1] = mul(turn, vec2<f32>(0.0, 1.0));
    roots[2] = -turn;
    roots[3] = mul(turn, vec2<f32>(0.0, -1.0));

    let p = ((in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect)) * WIDTH;
    var z: vec2<f32> = p;
    var rgb: vec3<f32>;
    var done: bool = false;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let z2 = mul(z, z);
        let z4 = mul(z2, z2);
        // H(z) = z (3 z^4 + 5q)/(5 z^4 + 3q) = z (3 + 5v)/(5 + 3v) with
        // v = q/z^4, carried so big z cannot overflow f32
        let v = cdiv(q, z4);
        z = mul(z, cdiv(vec2<f32>(3.0, 0.0) + 5.0 * v, vec2<f32>(5.0, 0.0) + 3.0 * v));
        // an orbit thrown far is on the Julia boundary: leave it dark
        if (dot(z, z) > 1e14) {
            break;
        }
        var best: i32 = 0;
        var err: f32 = 1e30;
        for (var k: i32 = 0; k < 4; k = k + 1) {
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
            rgb = basin_color(best) * (0.22 + 0.78 * band);
            // the chains glow where the count runs high
            let rim = smoothstep(8.0, 18.0, s);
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
