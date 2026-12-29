// native/newton-sin: Newton's method for sin z, an endless colonnade drifting
// by, colored through the three accent colors.
//
// Newton's map for f(z) = sin z is N(z) = z - tan z. Its roots are k pi for
// every integer k, and the plane falls into vertical stripes: one basin per
// root, repeating with period pi, with fractal capitals where the stripes
// meet along Re z = pi/2 + k pi. The picture pans along the colonnade
// forever (the pattern is pi-periodic, so the pan never ends and never
// starts over) and breathes a little in the imaginary direction, where the
// stripes fray into chains.
//
// tan(x + iy) = (sin 2x + i sinh 2y) / (cos 2x + cosh 2y), which f32 holds
// easily in the strip the camera visits.

const WIDTH: f32 = 7.0;
const STEPS: i32 = 40;
const TOL: f32 = 0.00001;
const PI: f32 = 3.141592653589793;
// the pan's speed and the breathing's rate and reach, in irrational ratio
const PAN: f32 = 0.06;
const BREATHE: f32 = 0.02687005769508877;
const REACH: f32 = 0.5;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let center = vec2<f32>(PAN * u.time, REACH * sin(BREATHE * u.time));
    let p = ((in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect)) * WIDTH;
    var z: vec2<f32> = p + center;
    var rgb: vec3<f32>;
    var done: bool = false;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        // tan z = (sin 2x + i sinh 2y) / (cos 2x + cosh 2y)
        let sx = sin(2.0 * z.x);
        let cx = cos(2.0 * z.x);
        let shy = sinh(clamp(2.0 * z.y, -80.0, 80.0));
        let chy = cosh(clamp(2.0 * z.y, -80.0, 80.0));
        let d = max(cx + chy, 1e-18);
        let t = vec2<f32>(sx / d, shy / d);
        z = z - t;
        // an orbit thrown far is on the Julia boundary: leave it dark
        if (dot(z, z) > 1e8) {
            break;
        }
        // converged when near k pi for some integer k
        let k = floor(z.x / PI + 0.5);
        let err = distance(z, vec2<f32>(k * PI, 0.0));
        if (err < TOL) {
            // quadratic convergence: n - log2(-ln err) is continuous in z
            let e = clamp(-log(max(err, 1e-30)), 0.0, 40.0);
            let s = f32(n) - log2(max(e, 0.001));
            let band = 0.5 + 0.5 * cos(s * 1.3);
            let which = ((i32(k) % 3) + 3) % 3;
            rgb = u.accents[u32(which)] * (0.22 + 0.78 * band);
            // the capitals glow where the count runs high
            let rim = smoothstep(6.0, 14.0, s);
            rgb = rgb + u.accents[2] * (0.4 * rim * (0.35 + 0.65 * u.bass));
            done = true;
            break;
        }
    }
    if (!done) {
        // the far imaginary reaches, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.12;
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
