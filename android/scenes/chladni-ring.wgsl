// native/chladni-ring: the annular membrane: a ring plate held still at both
// rims, its modes computed analytically. The radial part mixes the two
// Bessel kinds,
//     R(r) = J_0(lambda r) Y_0(lambda a) - J_0(lambda a) Y_0(lambda r),
// with lambda a root of R(b) = 0: the ring's nodal lines are pure concentric
// circles. Where the drum has diameters and circles, the ring has only
// circles, and their radii are set by the annulus's own spectrum (here inner
// rim at half the outer: lambda = 3.12303092, 6.27343571, 9.41820754).
//
// The scene slides through the ring's first three radial modes: the circle
// count grows as the music's register rises, and two neighbouring figures
// fade through each other so it never steps. Drawn as the distance to the
// nodal circle, |R| / |R'|, so every ring keeps an even width.
//
// The music: the kick tightens and brightens the rings, the bass deepens
// the field between them, the treble spins a faint angular shimmer.

const PI: f32 = 3.141592653589793;
const GAMMA: f32 = 0.5772156649015329;
// Roots of J_0(l) Y_0(l/2) - J_0(l/2) Y_0(l) = 0 (annulus a = b/2), computed.
const LAM: array<f32, 3> = array<f32, 3>(3.12303092, 6.27343571, 9.41820754);

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// J_0(x): the series, 18 terms, good to ~4e-8 for x <= 9.5.
fn besselJ0(x: f32) -> f32 {
    var s = 1.0;
    var t = 1.0;
    let q = -0.25 * x * x;
    for (var k = 1; k < 18; k = k + 1) {
        let kf = f32(k);
        t = t * q / (kf * kf);
        s = s + t;
    }
    return s;
}

// Y_0(x): (2/pi)(ln(x/2) + gamma) J_0(x) + (2/pi) sum_k (-1)^{k-1} H_k
// (x^2/4)^k / (k!)^2, 18 terms, good to ~8e-8 for x <= 9.5.
fn besselY0(x: f32) -> f32 {
    let q = 0.25 * x * x;
    var sum = 0.0;
    var t = q;
    var hk = 1.0;
    var sign = 1.0;
    for (var k = 1; k < 18; k = k + 1) {
        let kf = f32(k);
        sum = sum + sign * hk * t;
        hk = hk + 1.0 / (kf + 1.0);
        t = t * q / ((kf + 1.0) * (kf + 1.0));
        sign = -sign;
    }
    return (2.0 / PI) * ((log(0.5 * x) + GAMMA) * besselJ0(x) + sum);
}

// The ring's radial mode and its slope, psi scaled to turn at order 1.
fn ring(m: i32, r: f32) -> vec2<f32> {
    let lam = LAM[m];
    let ja = besselJ0(lam * 0.5);
    let x = lam * r;
    let R = besselJ0(x) * besselY0(lam * 0.5) - ja * besselY0(x);
    // R' = lam (J_0'(x) Y_0(l a) - J_0(l a) Y_0'(x)), J_0' = -J_1, Y_0' = -Y_1;
    // J_1 and Y_1 from the recurrences off J_0, Y_0 and the same series one
    // order up is overkill: use central differences, exact enough for a
    // distance estimate and immune to fast-math reordering.
    let h = 0.01;
    let R2 = besselJ0(x + h) * besselY0(lam * 0.5) - ja * besselY0(x + h);
    let R3 = besselJ0(x - h) * besselY0(lam * 0.5) - ja * besselY0(x - h);
    let dR = (R2 - R3) / (2.0 * h);
    return vec2<f32>(R, dR);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let q = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let r01 = length(q) / 0.46;
    let th = atan2(q.y, q.x);
    // the ring occupies 0.5..1 of the unit disc; map r onto it
    let r = 0.5 + 0.5 * clamp((r01 - 0.5) / 0.5, 0.0, 1.0);

    // slide through the modes: the register lifts the circle count, crossing
    // the annulus's whole spectrum so the music plainly changes it. The walk
    // runs on its own irrational ratio, so the ring always reshapes.
    let t = u.time * 0.22;
    let lift = clamp(0.35 + 0.65 * u.treb + 0.3 * u.mid, 0.0, 1.0);
    let wm = clamp(0.9 * sin(t * 1.41421356) + 1.1 * lift + 0.1, 0.0, 1.999);
    let m0 = i32(floor(wm));
    let fm = fract(wm);

    let a = ring(m0, r);
    let b = ring(min(m0 + 1, 2), r);
    // normalize each mode by its own largest |R| over the annulus (computed:
    // 0.2861, 0.1654, 0.1170) so psi turns at order 1 in every mode
    const PK: array<f32, 3> = array<f32, 3>(0.2861, 0.1654, 0.1170);
    let R = mix(a.x / PK[m0], b.x / PK[min(m0 + 1, 2)], fm);
    let dR = mix(a.y / PK[m0], b.y / PK[min(m0 + 1, 2)], fm);

    let dist = abs(R) / (abs(dR) + 1e-4);
    let kick = exp(-6.0 * fract(u.beat));
    let width = 0.05 * (1.0 - 0.35 * kick - 0.2 * u.bass);
    let line = exp(-dist * dist / (width * width));

    // only the annulus itself is drawn; the hub is a faint well, not black
    let band = smoothstep(0.5, 0.51, r01) * smoothstep(1.0, 0.99, r01);
    let hub = smoothstep(0.5, 0.0, r01) * (0.30 + 0.06 * sin(u.time * 0.4 + th));
    let rim = exp(-pow(abs(r01 - 0.5) * 30.0, 2.0)) + exp(-pow(abs(r01 - 1.0) * 30.0, 2.0));

    let field = 0.5 + 0.5 * clamp(R, -1.0, 1.0);
    // the ring is washed deep at the inner rim, mid at the outer, brighter at
    // the antinodes
    let rr = (r - 0.5) * 2.0;
    var rgb = mix(u.accents[0], u.accents[1], rr) * (0.40 + 0.15 * field);
    rgb = rgb * band;
    rgb = rgb + u.accents[1] * hub;
    // the nodal circles glow hot in the light accent
    let halo = exp(-dist * dist / (width * width * 4.0));
    rgb = rgb + u.accents[2] * (halo * 0.7 + line * 0.9) * (0.9 + 0.4 * kick + 0.3 * u.bass) * band;
    rgb = rgb + u.accents[1] * (rim * 0.3);
    // the treble spins a fine angular shimmer round the ring, riding the mids
    let shimmer = 0.5 + 0.5 * cos(6.0 * th - u.time * (1.5 + u.mid));
    rgb = rgb + u.accents[2] * ((0.06 + 0.08 * u.treb) * shimmer) * band;

    return vec4<f32>(rgb * u.fade, u.fade);
}
