// native/complex-blaschke: a Blaschke product B(z) = prod (z - a_k)/(1 - conj(a_k) z) with
// four zeros drifting inside the unit disk. B is the most general holomorphic automorphism of
// the disk: |B| = 1 everywhere on the unit circle (the bright rim), the zeros sit inside as
// dark points, and the poles 1/conj(a_k) lie outside. Domain coloring: hue is arg B (winding
// once per zero), brightness rings are |B| = 2^n. The kick slides the zeros outward and
// brightens; the mids drift them; the treble sparkles. The arg and log modulus are summed from
// the four factors, never the product itself, so f32 is exact.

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
    // z spans the unit disk with a little room around it (scale 2)
    let px = 2.0 * aspect / max(u.resolution.x, 1.0);
    let zx = (in.uv.x - 0.5) * aspect * 2.0;
    let zy = (0.5 - in.uv.y) * 2.0;
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));
    let slide = 0.25 * kick;

    var arg = 0.0;
    var m = 0.0;
    var mind = 1e9;
    for (var k = 0; k < 4; k = k + 1) {
        let kf = f32(k);
        let ang = 1.4 + kf * 1.5708 + t * (0.06 + 0.02 * kf);
        let rad = (0.42 + 0.18 * sin(t * 0.23 + kf * 2.1)) + slide;
        let ax = rad * cos(ang);
        let ay = rad * sin(ang);
        let dx = zx - ax;
        let dy = zy - ay;
        // factor (z - a)/(1 - conj(a) z)
        let den_re = 1.0 - (ax * zx + ay * zy);
        let den_im = -(ay * zx - ax * zy);
        let num2 = dx * dx + dy * dy;
        let den2 = den_re * den_re + den_im * den_im;
        mind = min(mind, num2);
        arg = arg + atan2(dy, dx) - atan2(den_im, den_re);
        m = m + 0.5 * (log(max(num2, 1e-30)) - log(max(den2, 1e-30)));
    }
    let dist = sqrt(mind);
    let bf = smoothstep(px, px * 8.0, dist);
    let dark = 1.0 - smoothstep(0.0, px * 4.0, dist);
    var rgb = domain_color(arg, m, bf, dark, LN2 * 0.5);
    // a faint rim glow where |B| = 1 (the unit circle), pulled toward the hot accent
    let rr = zx * zx + zy * zy;
    let rim = exp(-900.0 * (rr - 1.0) * (rr - 1.0));
    rgb = rgb * (0.72 + 0.4 * kick) + u.accents[1] * (0.16 * kick) + u.accents[0] * (0.14 * rim);
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
