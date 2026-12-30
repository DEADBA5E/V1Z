// native/chladni-chorale: two organ pipes of the drum, nearly in tune. Two
// Bessel modes of the circular membrane whose pitches stand a hair apart are
// sounded together, and the figure beats: the nodal circles and diameters of
// psi_1 + psi_2 breathe around the drum at the difference frequency, here
// slowed to a procession the eye can follow.
//
// Each mode is J_n(lambda r) cos(n theta) with lambda a zero of J_n; a
// detune between neighbours is the physical picture of two drums (or one
// drum struck off centre, exciting both). The beat rate is irrational
// against the drift, so the procession never repeats. Drawn as the distance
// to the nodal line of the summed field.
//
// The music: the kick drives the drum and brightens the lines, the bass
// deepens the field, and the beat of the figure itself is the motion.

const PI: f32 = 3.141592653589793;
const JZ: array<array<f32, 4>, 5> = array<array<f32, 4>, 5>(
    array<f32, 4>(2.404825558, 5.520078110, 8.653727913, 11.791534439),
    array<f32, 4>(3.831705970, 7.015586670, 10.173468135, 13.323691936),
    array<f32, 4>(5.135622302, 8.417244140, 11.619841172, 14.795951782),
    array<f32, 4>(6.380161896, 9.761023130, 13.015200722, 16.223466160),
    array<f32, 4>(7.588342435, 11.064709489, 14.372536672, 17.615966050),
);
const PEAK: array<f32, 5> = array<f32, 5>(1.0, 0.581865, 0.4865, 0.4344, 0.3997);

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
    // Hankel (DLMF 10.17), alternating by pairs, opposite starts in the sums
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

// psi and grad psi of the mode (n, m), its own phase o included in cos(n th + o)
fn mode(n: i32, m: i32, r: f32, th: f32, o: f32) -> vec3<f32> {
    let lam = JZ[n][m];
    let jr = besselJ(n, lam * r);
    let djr = besselJp(n, lam * r);
    let nf = f32(n);
    let c = cos(nf * th + o);
    let s = sin(nf * th + o);
    let pk = PEAK[n];
    let psi = jr * c / pk;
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
    // the procession turns slowly, riding the mids so the music rotates it
    let turn = u.time * (0.05 + 0.10 * u.mid);
    let ca = cos(turn);
    let sa = sin(turn);
    let p = vec2<f32>(ca * q.x - sa * q.y, sa * q.x + ca * q.y);
    let r = length(p) / 0.46;
    let th = atan2(p.y, p.x);

    // a pair of near modes; the music's register picks which pair sounds
    let t = u.time * 0.045;
    let lift = clamp(0.4 + 0.6 * u.treb + 0.3 * u.mid, 0.0, 1.0);
    let wn = clamp(1.0 + 1.8 * sin(t * 1.41421356) + 1.6 * lift, 0.0, 2.999);
    let n0 = i32(floor(wn));
    let fn_ = fract(wn);
    // the two voices: mode (n0, 0) and (n0+1, 0) — one diameter set apart —
    // sounded with a slow detune: their relative phase runs at an irrational
    // rate, the beat the figure breathes with
    let detune = u.time * 0.6180339887498949;
    let o1 = 0.5 * detune;
    let o2 = -0.5 * detune;
    let a = mode(n0, 0, r, th, o1);
    let b = mode(min(n0 + 1, 4), 0, r, th, o2);
    // equal voices; the walk fades the pair itself in and out of neighbours
    let psi = mix(a.x, b.x, 0.5 + 0.5 * sin(u.time * 0.233));
    let gr = mix(a.yz, b.yz, 0.5 + 0.5 * sin(u.time * 0.233));

    let dist = abs(psi) / (length(gr) + 1e-4);

    let kick = exp(-6.0 * fract(u.beat));
    let width = 0.045 * (1.0 - 0.35 * kick - 0.2 * u.bass);
    let line = exp(-dist * dist / (width * width));

    let inside = smoothstep(1.02, 1.0, r);
    let rim = exp(-abs(r - 1.0) * abs(r - 1.0) / (0.02 * 0.02));

    // the summed field: the beat shows in |psi|'s slow swell. The drumhead is
    // washed with the reverse of the drum's (mid at the centre, deep at the
    // rim), so the beating diameters read against a cool heart.
    let wash = smoothstep(1.0, 0.0, r);
    let field = 0.5 + 0.5 * clamp(psi, -1.0, 1.0);
    var rgb = mix(u.accents[0], u.accents[1], wash) * (0.30 + 0.15 * field);
    rgb = rgb * inside;
    // the beating lines glow hot in the light accent
    let halo = exp(-dist * dist / (width * width * 4.0));
    rgb = rgb + u.accents[2] * (halo * 0.7 + line * 0.9) * (0.9 + 0.4 * kick + 0.3 * u.bass) * inside;
    rgb = rgb + u.accents[2] * (rim * 0.32);
    rgb = rgb + u.accents[1] * (0.08 * field * field * (0.3 + u.mid)) * inside;

    return vec4<f32>(rgb * u.fade, u.fade);
}
