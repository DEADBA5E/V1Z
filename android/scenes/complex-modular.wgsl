// native/complex-modular: the modular j-invariant j(tau) on the upper half plane, drawn by
// domain coloring. j is the one holomorphic function invariant under every SL(2,Z) Möbius move
// tau -> (a tau + b)/(c tau + d), so the picture tiles the upper half plane with the fundamental
// domain; j = 0 at tau = e^{2 pi i/3}, j = 1728 at tau = i, and j -> infinity at every rational
// cusp on the real axis (the bright snowflake along the bottom). j is computed by its real
// q-expansion: q = e^{2 pi i tau}, E4 = 1 + 240 sum sigma_3(n) q^n, E6 = 1 - 504 sum sigma_5(n) q^n,
// j = 1728 E4^3 / (E4^3 - E6^2). The kick pushes the view toward the cusp; the mids breathe it
// back; hue is arg j, brightness rings are |j| = 2^n.

const TAU: f32 = 6.283185307179586;
const LN2: f32 = 0.6931471805599453;
const SIG3: array<f32, 7> = array<f32, 7>(0.0, 1.0, 9.0, 28.0, 73.0, 126.0, 252.0);
const SIG5: array<f32, 7> = array<f32, 7>(0.0, 1.0, 33.0, 244.0, 1057.0, 3126.0, 8052.0);

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn cmul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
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
    let x = (in.uv.x - 0.5) * aspect;
    let y = 0.5 - in.uv.y;
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));

    let vmin = 0.12 + 0.05 * u.bass;
    let vmax = 2.6 - 0.35 * u.mid;
    let vv = vmax - (y + 0.5) * (vmax - vmin);
    // j has period 1 in Re(tau), so the drift must be irrational or the picture
    // visibly loops every 1/rate seconds: 0.03 * sqrt(2) never returns to the same place.
    let uu = x * 2.2 + 0.04242640687119285 * t;

    // q = e^{2 pi i tau}
    let eq = exp(-TAU * vv);
    let q_re = eq * cos(TAU * uu);
    let q_im = eq * sin(TAU * uu);
    var E4 = vec2<f32>(1.0, 0.0);
    var E6 = vec2<f32>(1.0, 0.0);
    var pq = vec2<f32>(1.0, 0.0);
    let qv = vec2<f32>(q_re, q_im);
    for (var n = 1; n <= 6; n = n + 1) {
        pq = cmul(pq, qv);
        E4 = E4 + vec2<f32>(240.0 * SIG3[n] * pq.x, 240.0 * SIG3[n] * pq.y);
        E6 = E6 - vec2<f32>(504.0 * SIG5[n] * pq.x, 504.0 * SIG5[n] * pq.y);
    }
    let e4c = cmul(E4, cmul(E4, E4));
    let e6s = cmul(E6, E6);
    let den = e4c - e6s;
    let d2 = max(dot(den, den), 1e-30);
    let num = vec2<f32>(1728.0 * e4c.x, 1728.0 * e4c.y);
    let j_re = (num.x * den.x + num.y * den.y) / d2;
    let j_im = (num.y * den.x - num.x * den.y) / d2;

    let m = 0.5 * log(max(j_re * j_re + j_im * j_im, 1e-30));
    let arg = atan2(j_im, j_re);
    // fade toward the real axis (the cusp, where |j| diverges)
    let bf = smoothstep(vmin, vmin + 0.12, vv);
    var rgb = domain_color(arg, m, bf, 0.0, LN2);
    rgb = rgb * (0.74 + 0.38 * kick) + u.accents[1] * (0.14 * kick);
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
