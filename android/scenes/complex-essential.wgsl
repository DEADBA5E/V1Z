// native/complex-essential: exp(1/z), the essential singularity at z = 0, drawn by domain
// coloring. arg exp(1/z) = Im(1/z) = -y/(x^2+y^2) is a pure color wheel around the origin, and
// log|exp(1/z)| = Re(1/z) = x/(x^2+y^2); its level sets are the circles through the origin
// tangent to the imaginary axis, piling up without end. Picard's great theorem made visible:
// every neighborhood of the singularity meets every color infinitely often, and every value
// except 0 is taken infinitely often. The plane turns on an irrational angle and the singularity
// drifts, so it never repeats; the kick draws the band stack tighter; the treble sparkles.

const TAU: f32 = 6.283185307179586;
const LN2: f32 = 0.6931471805599453;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn domain_color(arg: f32, m: f32, band_fade: f32, dark: f32, spacing: f32) -> vec3<f32> {
    let hue = gradient(fract(arg / TAU));
    var band = 0.5 + 0.5 * cos(TAU * m / spacing);
    band = band * band_fade + 0.5 * (1.0 - band_fade);
    var v = 0.42 + 0.58 * band;
    v = v * (1.0 - 0.85 * dark);
    return hue * v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let px = aspect / max(u.resolution.x, 1.0);
    let x = (in.uv.x - 0.5) * aspect;
    let y = 0.5 - in.uv.y;
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));

    // turn the plane on an irrational angle; the mids drive the turn
    let rot = 0.13 * t + 0.6 * u.mid;
    let cr = cos(rot);
    let sr = sin(rot);
    var cx = x * cr - y * sr;
    var cy = x * sr + y * cr;
    // the singularity drifts on a slow orbit
    let sx = 0.12 * sin(t * 0.07) + 0.08 * cos(t * 0.11);
    let sy = 0.1 * cos(t * 0.09);
    cx = cx - sx;
    cy = cy - sy;
    let r2 = max(cx * cx + cy * cy, 1e-12);
    // the kick pulls the singularity's strength: bands tighten
    let inv = (1.0 + 0.9 * kick) / r2;
    // zoom toward the singularity so the band stack fills the frame (exp(1/z) rescaled)
    let m = cx * inv * 3.5;
    let arg = -cy * inv * 3.5;
    let dist = sqrt(r2);
    let bf = smoothstep(px * 0.5, px * 8.0, dist);
    let dark = 1.0 - smoothstep(0.0, px * 5.0, dist);
    var rgb = domain_color(arg, m, bf, dark, LN2);
    rgb = rgb * (0.72 + 0.4 * kick) + u.accents[1] * (0.16 * kick);
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
