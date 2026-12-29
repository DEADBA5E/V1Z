// native/newton-exp: Newton's method for e^z - 1, a tide of bubbles rising
// forever, colored through the three accent colors.
//
// Newton's map for f(z) = e^z - 1 is N(z) = z - 1 + e^(-z). Its roots are
// 2 pi i k for every integer k, one horizontal band of bubbles each, and the
// bands stack with period 2 pi i. For Re z very negative e^(-z) blows up and
// the orbit is thrown far right, then marches home one unit a step: that
// march is the smoke between the bands. The camera drifts up the stack
// forever (the pattern is 2 pi i -periodic, so the drift never ends and
// never starts over) and sways a little across it, in irrational ratio.
//
// e^(-z) is clamped in its exponent, which only touches orbits already
// lost to the smoke.

const WIDTH: f32 = 10.0;
const STEPS: i32 = 64;
const TOL: f32 = 0.00001;
const TAU: f32 = 6.283185307179586;
// the climb's speed and the sway's rate and reach, in irrational ratio
const CLIMB: f32 = 0.05;
const SWAY: f32 = 0.024041630560342615;
const REACH: f32 = 0.9;
const CX: f32 = -1.5;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let center = vec2<f32>(CX + REACH * sin(SWAY * u.time), CLIMB * u.time);
    let p = ((in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect)) * WIDTH;
    var z: vec2<f32> = p + center;
    var rgb: vec3<f32>;
    var done: bool = false;
    var s: f32 = 0.0;
    var which: i32 = 0;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        // z - 1 + e^(-z), the exponent clamped against overflow
        let ex = clamp(-z.x, -60.0, 60.0);
        let ez = exp(ex) * vec2<f32>(cos(z.y), -sin(z.y));
        z = z + ez - vec2<f32>(1.0, 0.0);
        // converged when near 2 pi i k for some integer k (tested only for
        // orbits still in reach: far ones are smoke and skip the round)
        if (abs(z.x) < 100.0 && abs(z.y) < 100.0) {
            let k = floor(z.y / TAU + 0.5);
            let err = distance(z, vec2<f32>(0.0, k * TAU));
            which = ((i32(k) % 3) + 3) % 3;
            if (err < TOL) {
                // quadratic convergence: n - log2(-ln err) is continuous in z
                let e = clamp(-log(max(err, 1e-30)), 0.0, 40.0);
                s = f32(n) - log2(max(e, 0.001));
                done = true;
                break;
            }
        }
    }
    if (done) {
        let band = 0.5 + 0.5 * cos(s * 0.9);
        rgb = u.accents[u32(which)] * (0.22 + 0.78 * band);
        // the bubble rims glow where the count runs high
        let rim = smoothstep(16.0, 36.0, s);
        rgb = rgb + u.accents[2] * (0.4 * rim * (0.35 + 0.65 * u.bass));
    } else {
        // the smoke: orbits still marching home, dark, tinted by the band
        rgb = u.accents[u32(which)] * 0.18;
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
