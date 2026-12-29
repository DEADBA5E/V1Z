// native/newton-nova: the nova fractal, colored through the three accent
// colors.
//
// The nova map is Newton's map for z^3 - 1 with a constant c added every
// step: G(z) = z - (z^3 - 1)/(3 z^2) + c. Around c = -0.5 its Julia set
// grows a black Mandelbrot-shaped island with a chain of smaller islands
// trailing off to the left, and the sea of converging orbits wraps it in
// contour bands that crowd onto the shore. c rides a slow circle about
// -0.5, the two rates in irrational ratio, so the island breathes and the
// picture never repeats and never starts over.
//
// A pixel is iterated until its steps shrink to nothing (converged to a
// cycle) and shaded by how long that took; the island, whose orbits never
// settle, is left dark, tinted by the cool accent.

const WIDTH: f32 = 3.2;
const CENTER: vec2<f32> = vec2<f32>(-0.15, 0.0);
const STEPS: i32 = 96;
const TOL: f32 = 0.000001;
// c's ride: reach and the two irrational rates about c0 = -0.5
const C0: vec2<f32> = vec2<f32>(-0.5, 0.0);
const REACH: f32 = 0.06;
const RX: f32 = 0.023;
const RY: f32 = 0.032527526804971216;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// a / b, with b kept off zero so no pixel can make NaN.
fn cdiv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let d = max(dot(b, b), 1e-30);
    return vec2<f32>(a.x * b.x + a.y * b.y, a.y * b.x - a.x * b.y) / d;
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

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let c = C0 + REACH * vec2<f32>(cos(RX * u.time), sin(RY * u.time));
    let p = ((in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect)) * WIDTH;
    var z: vec2<f32> = p + CENTER;
    var prev: vec2<f32> = z;
    var rgb: vec3<f32>;
    var done: bool = false;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let z2 = mul(z, z);
        // G(z) = (2/3)z + 1/(3z^2) + c, carried so big z cannot overflow f32
        z = z * (2.0 / 3.0) + cdiv(vec2<f32>(1.0, 0.0), 3.0 * z2) + c;
        let step = distance(z, prev);
        prev = z;
        if (step < TOL) {
            // geometric settling: the count with a smooth fractional part
            let s = f32(n) + clamp(log2(max(step, 1e-30)) / 16.0, -4.0, 0.0);
            let shade = 0.55 + 0.45 * cos(s * 0.5);
            rgb = gradient(s / 9.0) * shade;
            done = true;
            break;
        }
        // an orbit thrown far is on its way home; keep going
        if (dot(z, z) > 1e10) {
            break;
        }
    }
    if (!done) {
        // the island: orbits that never settle, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.1;
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
