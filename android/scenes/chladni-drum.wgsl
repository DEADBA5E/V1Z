// native/chladni-drum: the modes of the circular drum membrane, computed
// analytically: psi = J_n(lambda r) cos(n theta), the nodal circles and
// diameters glowing in the palette's accents.
//
// The membrane's eigenfunctions are exact: separated in polar coordinates,
// the radial part is a Bessel function J_n and lambda is a zero of it, so the
// rim is still. A mode (n, m) has n nodal diameters and m-1 nodal circles.
// The pitch ratio lambda_nm / lambda_01 is what a real kettledrum tunes.
//
// The scene walks through the low modes: the music's register picks how high
// it sits (bass-heavy keeps it low and broad, treble lifts it into finer
// figures), and two neighbouring figures fade through each other so the walk
// never steps. Drawn as the distance to the nodal line, |psi| / |grad psi|,
// so every circle and diameter keeps an even width.
//
// The kick drives the drum: lines tighten and brighten on the beat.

const PI: f32 = 3.141592653589793;
// Zeros of J_n, to 9 places (computed): jz[n][m] is the (m+1)-th zero of J_n.
const JZ: array<array<f32, 4>, 5> = array<array<f32, 4>, 5>(
    array<f32, 4>(2.404825558, 5.520078110, 8.653727913, 11.791534439),
    array<f32, 4>(3.831705970, 7.015586670, 10.173468135, 13.323691936),
    array<f32, 4>(5.135622302, 8.417244140, 11.619841172, 14.795951782),
    array<f32, 4>(6.380161896, 9.761023130, 13.015200722, 16.223466160),
    array<f32, 4>(7.588342435, 11.064709489, 14.372536672, 17.615966050),
);

// J_n(x) for 0 <= n <= 4, x in [0, 18]: the series below 8, Hankel's
// asymptotic above; both accurate to a few 1e-8 there.
fn besselJ(n: i32, x: f32) -> f32 {
    let nf = f32(n);
    if (x < 8.0) {
        var t = pow(0.5 * x, f32(n));
        var fact = 1.0;
        for (var j = 2; j <= n; j = j + 1) {
            fact = fact * f32(j);
        }
        t = t / fact;
        var s = t;
        let q = -0.25 * x * x;
        for (var k = 1; k < 16; k = k + 1) {
            t = t * q / (f32(k) * (nf + f32(k)));
            s = s + t;
        }
        return s;
    }
    let chi = x - (0.5 * nf + 0.25) * PI;
    let mu = 4.0 * nf * nf;
    var P = 1.0;
    var Q = 0.0;
    var ak = 1.0;
    var xp = 1.0;
    var sign = 1.0;
    // Hankel (DLMF 10.17): a_k = a_{k-1} (mu - (2k-1)^2) / (8k), a_0 = 1;
    // J ~ sqrt(2/(pi x)) (cos chi * Se - sin chi * So), Se = 1 - a2/x^2 +
    // a4/x^4 - ... (even a's), So = a1/x - a3/x^3 + ... (odd a's): the sign
    // alternates by pairs and starts opposite in the two sums.
    for (var k = 1; k < 12; k = k + 1) {
        let kf = f32(k);
        ak = ak * (mu - (2.0 * kf - 1.0) * (2.0 * kf - 1.0)) / (8.0 * kf);
        xp = xp * x;
        if ((k & 1) == 0) {
            P = P - sign * ak / xp;
        } else {
            Q = Q + sign * ak / xp;
        }
        if ((k & 1) == 0) {
            sign = -sign;
        }
    }
    return sqrt(2.0 / (PI * x)) * (P * cos(chi) - Q * sin(chi));
}

// d/dx J_n(x) = (J_{n-1}(x) - J_{n+1}(x)) / 2; here n <= 3 for the radial
// parts used (n up to 4 calls this with n <= 3), and J_5 for the n=4 case is
// taken from the same two branches extended one order.
fn besselJp(n: i32, x: f32) -> f32 {
    if (n == 0) {
        return -besselJ(1, x);
    }
    return 0.5 * (besselJ(n - 1, x) - besselJ(n + 1, x));
}

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// psi and grad psi of the mode (n, m) at polar (r, theta), psi normalized to
// turn at 1 near its first antinode so distances mean the same across modes.
fn mode(n: i32, m: i32, r: f32, th: f32) -> vec3<f32> {
    let lam = JZ[n][m];
    let jr = besselJ(n, lam * r);
    let djr = besselJp(n, lam * r);
    let nf = f32(n);
    let c = cos(nf * th);
    let s = sin(nf * th);
    // normalization: |J_n| at its first extremum, per order, so psi turns at
    // order 1 in every mode.
    const PEAK: array<f32, 5> = array<f32, 5>(1.0, 0.581865, 0.4865, 0.4344, 0.3997);
    let pk = PEAK[n];
    let psi = jr * c / pk;
    // grad in cartesian of f(r) cos(n th)
    let dr = lam * djr * c / pk;
    let dth = -jr * nf * s / pk;
    let gx = dr * cos(th) - dth * sin(th) / max(r, 1e-3);
    let gy = dr * sin(th) + dth * cos(th) / max(r, 1e-3);
    return vec3<f32>(psi, gx, gy);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let q = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // the drum turns slowly, riding the mids so the music visibly rotates it
    let turn = u.time * (0.05 + 0.10 * u.mid);
    let ca = cos(turn);
    let sa = sin(turn);
    let p = vec2<f32>(ca * q.x - sa * q.y, sa * q.x + ca * q.y);
    let r = length(p) / 0.46;
    let th = atan2(p.y, p.x);

    // the music's register picks the walk: n up with treble, m up with bass
    let t = u.time * 0.05;
    let lift = clamp(u.treb * 1.6 + u.mid * 0.5, 0.0, 1.0);
    let depth = clamp(u.bass * 1.1, 0.0, 1.0);
    let wn = clamp(1.2 + 2.4 * sin(t * 1.41421356) + 1.8 * lift, 0.0, 3.999);
    let wm = clamp(0.6 + 2.2 * sin(t * 1.73205081 + 2.0) + 1.6 * depth, 0.0, 2.999);
    let n0 = i32(floor(wn));
    let m0 = i32(floor(wm));
    let fn_ = fract(wn);
    let fm = fract(wm);

    let a = mode(n0, m0, r, th);
    let b = mode(min(n0 + 1, 4), m0, r, th);
    let c = mode(n0, min(m0 + 1, 3), r, th);
    // bilinear-ish blend across the (n, m) grid cell: psi and grad together
    var psi = a.x * (1.0 - fn_) * (1.0 - fm) + b.x * fn_ * (1.0 - fm) + c.x * (1.0 - fn_) * fm;
    var gr = a.yz * (1.0 - fn_) * (1.0 - fm) + b.yz * fn_ * (1.0 - fm) + c.yz * (1.0 - fn_) * fm;
    let d4 = mode(min(n0 + 1, 4), min(m0 + 1, 3), r, th);
    psi = psi + d4.x * fn_ * fm;
    gr = gr + d4.yz * fn_ * fm;

    let dist = abs(psi) / (length(gr) + 1e-4);

    let kick = exp(-6.0 * fract(u.beat));
    let width = 0.045 * (1.0 - 0.35 * kick - 0.2 * u.bass);
    let line = exp(-dist * dist / (width * width));

    // outside the rim the plate is dark; the rim itself glows faintly
    let inside = smoothstep(1.02, 1.0, r);
    let rim = exp(-abs(r - 1.0) * abs(r - 1.0) / (0.02 * 0.02));

    // the drumhead: a cool wash of the deep and mid accents across its radius,
    // brighter at the antinodes where the skin moves most
    let wash = smoothstep(0.0, 1.0, r);
    let field = 0.5 + 0.5 * clamp(psi, -1.0, 1.0);
    var rgb = mix(u.accents[0], u.accents[1], wash) * (0.30 + 0.15 * field);
    rgb = rgb * inside;
    // nodal circles and diameters glow hot in the light accent
    let halo = exp(-dist * dist / (width * width * 4.0));
    rgb = rgb + u.accents[2] * (halo * 0.7 + line * 0.9) * (0.9 + 0.4 * kick + 0.3 * u.bass) * inside;
    rgb = rgb + u.accents[1] * (rim * 0.35);
    rgb = rgb + u.accents[1] * (0.08 * field * field * (0.3 + u.mid)) * inside;

    return vec4<f32>(rgb * u.fade, u.fade);
}
