// native/complex-zeta: the Riemann zeta function in the critical strip 0 < Re s < 1, drawn by
// domain coloring, scrolling up the critical line so the non-trivial zeros pass one by one. The
// zeros lie on Re s = 1/2 (the Riemann hypothesis: every zero is on the line), and each is a
// dark point where the color wheel collapses once. hue is arg zeta, thin bright rings are the
// level sets |zeta| = 2^{n+1/2}, and the kick speeds the scroll so the zeros sweep past on the
// bass. zeta is evaluated by the Euler-Maclaurin formula (the real thing, not a partial sum):
// sum_{n=1}^{N-1} n^{-s} + N^{1-s}/(s-1) + (1/2) N^{-s} + sum B_{2k}/(2k)! (s)_{2k-1} N^{-s-2k+1},
// which holds across the strip; N = 12, M = 8 give the zeros exact to a few 1e-4 up past t = 50.

const N: i32 = 12;
const M: i32 = 8;
const Nf: f32 = 12.0;
const TAU: f32 = 6.283185307179586;

const LN: array<f32, 13> = array<f32, 13>(
    0.0, 0.0, 0.6931471805599453, 1.0986122886681098, 1.3862943611198906,
    1.6094379124341003, 1.791759469228055, 1.9459101490553132, 2.0794415416798357,
    2.1972245773362196, 2.302585092994046, 2.3978952727983707, 2.4849066497880004,
);
// B_{2k}/(2k)! * N^{-(2k-1)}, k = 1..8
const COEF: array<f32, 9> = array<f32, 9>(
    0.0, 0.006944444444444444, -8.037551440329218e-7, 1.3289602249221591e-10,
    -2.3072226127120817e-14, 4.0460553674103565e-18, -7.111885070412486e-22,
    1.2507837748454184e-25, -2.2000879793105536e-29,
);

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// zeta(sigma + i t) -> (re, im) by Euler-Maclaurin
fn zeta(sigma: f32, t: f32) -> vec2<f32> {
    var total_re = 0.0;
    var total_im = 0.0;
    for (var n = 1; n < N; n = n + 1) {
        let ln = LN[n];
        let e = exp(-sigma * ln);
        let c = cos(t * ln);
        let s = sin(t * ln);
        total_re = total_re + e * c;
        total_im = total_im - e * s;
    }
    let lnN = LN[N];
    let eN = exp(-sigma * lnN);
    let cN = cos(t * lnN);
    let sN = sin(t * lnN);
    // N^{1-s}/(s-1)
    let n1s_re = Nf * eN * cN;
    let n1s_im = -Nf * eN * sN;
    let d_re = sigma - 1.0;
    let d_im = t;
    let d2 = max(d_re * d_re + d_im * d_im, 1e-30);
    total_re = total_re + (n1s_re * d_re + n1s_im * d_im) / d2;
    total_im = total_im + (n1s_im * d_re - n1s_re * d_im) / d2;
    // (1/2) N^{-s}
    let ns_re = eN * cN;
    let ns_im = -eN * sN;
    total_re = total_re + 0.5 * ns_re;
    total_im = total_im + 0.5 * ns_im;
    // Bernoulli terms
    for (var k = 1; k <= M; k = k + 1) {
        var rising_re = 1.0;
        var rising_im = 0.0;
        for (var j = 0; j < 2 * k - 1; j = j + 1) {
            let sj = sigma + f32(j);
            let nr = rising_re * sj - rising_im * t;
            let ni = rising_re * t + rising_im * sj;
            rising_re = nr;
            rising_im = ni;
        }
        let coef = COEF[k];
        total_re = total_re + coef * (rising_re * ns_re - rising_im * ns_im);
        total_im = total_im + coef * (rising_re * ns_im + rising_im * ns_re);
    }
    return vec2<f32>(total_re, total_im);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let x = (in.uv.x - 0.5) * aspect;
    let y = 0.5 - in.uv.y;
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));

    let sigma = clamp(0.5 + x * 1.15, 0.05, 0.95);
    let t_range = 40.0;
    let scroll = 4.0 + t * (1.1 + 1.6 * u.bass);
    let ti = scroll + y * t_range;

    let zv = zeta(sigma, ti);
    let mag = length(zv);
    let arg = atan2(zv.y, zv.x);
    let hue = gradient(fract(arg / TAU));
    // thin contour rings at |zeta| = 2^{n+1/2}
    let logm = log2(max(mag, 1e-20));
    let d = abs(fract(logm) - 0.5);
    let contour = exp(-(d * d) / 0.0035);
    // zeros are dark points
    let dark = 1.0 - smoothstep(0.03, 0.8, mag);
    var v = 0.55 + 0.55 * contour;
    v = v * (1.0 - 0.9 * dark);
    var rgb = hue * v;
    // a faint glow on the critical line itself
    let line = exp(-120.0 * (sigma - 0.5) * (sigma - 0.5));
    rgb = rgb + u.accents[2] * (0.06 * line);
    rgb = rgb * (0.78 + 0.34 * kick) + u.accents[1] * (0.12 * kick);
    rgb = rgb + u.accents[2] * (0.06 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
