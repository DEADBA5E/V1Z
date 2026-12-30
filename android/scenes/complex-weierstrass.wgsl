// native/complex-weierstrass: the Weierstrass elliptic function P(z) on the square lattice
// (periods 2 and 2i), drawn by domain coloring. P has a double pole at every lattice point —
// the lattice of poles is the picture — and stationary points at the half-periods. It is
// evaluated by its q-expansion, the real doubly-periodic function, not a truncated lattice sum:
// P(z) = (pi/2w1)^2 [ csc^2(pi z/(2 w1)) - 1/3 + 8 sum_n n q^{2n}/(1-q^{2n}) (1 - cos(2 n pi z/(2 w1))) ],
// with q = e^{-pi} for the square lattice; three terms of the sum are already exact to 1e-9.
// hue is arg P (winding twice around each double pole), brightness rings are |P| = 2^n. The
// lattice turns on an irrational angle and breathes with the kick; the treble sparkles.

const TAU: f32 = 6.283185307179586;
const LN2: f32 = 0.6931471805599453;
const Q2: f32 = 0.001867442731707989; // e^{-2 pi}
const PI: f32 = 3.141592653589793;
const PREF: f32 = 2.4674011002723395; // pi^2 / 4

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

fn weierstrass(zx: f32, zy: f32) -> vec2<f32> {
    let th_re = 0.5 * PI * zx;
    let th_im = 0.5 * PI * zy;
    let sin_re = sin(th_re) * cosh(th_im);
    let sin_im = cos(th_re) * sinh(th_im);
    let s2 = max(sin_re * sin_re + sin_im * sin_im, 1e-30);
    let inv_re = (sin_re * sin_re - sin_im * sin_im) / (s2 * s2);
    let inv_im = (-2.0 * sin_re * sin_im) / (s2 * s2);
    var ssum_re = 0.0;
    var ssum_im = 0.0;
    var q2n = Q2;
    for (var n = 1; n <= 3; n = n + 1) {
        let coef = 8.0 * f32(n) * q2n / (1.0 - q2n);
        let ang_re = f32(n) * PI * zx;
        let ang_im = f32(n) * PI * zy;
        let c_re = cos(ang_re) * cosh(ang_im);
        let c_im = -sin(ang_re) * sinh(ang_im);
        ssum_re = ssum_re + coef * (1.0 - c_re);
        ssum_im = ssum_im + coef * (-c_im);
        q2n = q2n * Q2;
    }
    let w_re = PREF * (inv_re - 0.3333333333333333 + ssum_re);
    let w_im = PREF * (inv_im + ssum_im);
    return vec2<f32>(w_re, w_im);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let px = 3.0 * aspect / max(u.resolution.x, 1.0);
    let x = (in.uv.x - 0.5) * aspect;
    let y = 0.5 - in.uv.y;
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));

    let rot = 0.11 * t;
    let scale = 1.0 + 0.06 * sin(t * 0.21) + 0.1 * u.bass;
    let cr = cos(rot);
    let sr = sin(rot);
    let zx = (x * cr - y * sr) / scale * 3.0;
    let zy = (x * sr + y * cr) / scale * 3.0;

    let wv = weierstrass(zx, zy);
    let m = 0.5 * log(max(dot(wv, wv), 1e-30));
    let arg = atan2(wv.y, wv.x);
    // fold into the fundamental cell [0,2]^2 and fade near its four pole corners
    let fx = zx - 2.0 * floor(zx / 2.0);
    let fy = zy - 2.0 * floor(zy / 2.0);
    let d2 = min(
        min(fx * fx + fy * fy, (fx - 2.0) * (fx - 2.0) + fy * fy),
        min(fx * fx + (fy - 2.0) * (fy - 2.0), (fx - 2.0) * (fx - 2.0) + (fy - 2.0) * (fy - 2.0)),
    );
    let bf = smoothstep(px * 0.6, px * 10.0, sqrt(d2));
    var rgb = domain_color(arg, m, bf, 0.0, LN2);
    rgb = rgb * (0.72 + 0.4 * kick) + u.accents[1] * (0.16 * kick);
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
