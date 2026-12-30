// native/bulb-power: the Multibrot family swept through its degrees,
// colored through the three accent colors.
//
// The z = 0 slice of the power-p Mandelbulb is exactly the Multibrot set
// of z -> z^p + c: the bulb iteration reduces to the complex power on the
// slice. This scene sweeps p slowly from 2 up to 8 and back: the cardioid
// grows three lobes, then five, then seven, the whole family of flowers
// blooming through one another. The sweep rides a slow cosine over two and
// a half minutes, out of tune with every other clock in the scene, and the
// bass rocks it gently.
//
// Nothing here is a deep point: the view stays at the size of the sets,
// and f32 holds it exactly.

const STEPS: i32 = 60;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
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

// Smooth escape time of c under z -> z^p + c from 0; STEPS when it stays.
//
// The orbit starts at its first point, c, with one step counted: the step
// from 0 would take atan2(0, 0), which is not a number on Metal, and the
// whole orbit after it would be lost.
fn multibrot(c: vec2<f32>, p: f32) -> f32 {
    var z: vec2<f32> = c;
    for (var n: i32 = 1; n < STEPS; n = n + 1) {
        let r2 = dot(z, z);
        if (r2 > 4.0) {
            return f32(n) + 1.0 - log2(0.5 * log2(r2)) / log2(p);
        }
        let r = sqrt(r2);
        let th = atan2(z.y, z.x) * p;
        let rp = pow(r, p);
        z = rp * vec2<f32>(cos(th), sin(th)) + c;
    }
    return f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect) * 3.0
        + vec2<f32>(-0.35, 0.0);
    // the degree sweeps 2 up to 8 and back over two and a half minutes,
    // rocked by the bass
    var power = 5.0 - 3.0 * cos(u.time * 0.0416);
    power = power + 0.35 * (u.bass - 0.6);
    power = clamp(power, 2.0, 8.0);
    let m = multibrot(p, power);
    var rgb = gradient(m / 9.0);
    if (m >= f32(STEPS)) {
        // the set itself, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.14;
    }
    // the rim of each band glows
    let edge = 1.0 - abs(fract(m) - 0.5) * 2.0;
    rgb = rgb * (0.6 + 0.5 * edge) + u.accents[2] * (0.18 * edge);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.16 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
