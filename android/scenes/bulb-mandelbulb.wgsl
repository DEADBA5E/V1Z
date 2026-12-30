// native/bulb-mandelbulb: a slice through the power-8 Mandelbulb that
// breathes, colored through the three accent colors.
//
// The power-8 Mandelbulb is the set of c in R^3 for which the orbit of 0
// under z -> z^8 + c stays bounded, the power taken in the bulb's spherical
// coordinates. This scene is a flat cut through it: each pixel is
// c = (x, y, w) with w the cut plane, and the plane drifts slowly through
// the set on two irrational frequencies. At w = 0 the cut is the seven-fold
// Multibrot flower; as the plane slides the flower opens into rings of
// buds, the sections of the bulb's lobes. The bass leans on the plane.
//
// Nothing here is a deep point: the cut stays at the size of the set, and
// f32 holds it exactly.

const STEPS: i32 = 48;
// How many steps one turn of the colors takes.
const CYCLE: f32 = 10.0;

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

// Smooth escape time of c = (x, y, w) under the power-8 bulb iteration;
// STEPS when the orbit stays.
//
// The orbit starts at its first point, c, with one step counted: the step
// from 0 would take atan2(0, 0), which is not a number on Metal, and the
// whole orbit after it would be lost.
fn bulb(c: vec3<f32>) -> f32 {
    var z: vec3<f32> = c;
    for (var n: i32 = 1; n < STEPS; n = n + 1) {
        let r2 = dot(z, z);
        if (r2 > 4.0) {
            return f32(n) + 1.0 - log2(0.5 * log2(r2)) / 3.0;
        }
        let r = sqrt(r2);
        let rho = sqrt(z.x * z.x + z.y * z.y);
        let theta = atan2(rho, z.z) * 8.0;
        let phi = atan2(z.y, z.x) * 8.0;
        let r8 = r2 * r2 * r2 * r2;
        z = r8 * vec3<f32>(sin(theta) * cos(phi), sin(theta) * sin(phi), cos(theta)) + c;
    }
    return f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect) * 2.4;
    // the cut plane drifts through the set on irrational ratios, the bass
    // leaning on it
    let w = 0.38 * sin(u.time * 0.043) + 0.13 * sin(u.time * 0.0163)
        + 0.10 * (u.bass - 0.6);
    let m = bulb(vec3<f32>(p.x, p.y, w));
    var rgb = gradient(m / CYCLE);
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
