// native/astro-hexagon: Saturn's north-polar hexagon, colored through the
// three accent colors.
//
// Saturn's north pole carries a standing hexagon: a jet stream whose
// barotropic instability locks into a wavenumber-6 Rossby wave, six straight
// sides and six vortices at the corners, drifting slowly with the jet. A
// Rossby wave's restoring force is the Coriolis parameter's change with
// latitude (the beta effect); the wave's phase speed matches the jet, so the
// pattern stands still in the jet's frame. Here the polar atmosphere is
// drawn in polar coordinates about the pole: the jet is a solid rotation,
// the hexagon the m = 6 standing wave of the boundary r < R (1 + eps cos 6
// (theta - Omega t)) in the jet's frame, and a vortex at each corner is a
// compact Gaussian advected with the jet. Turbulent cloud bands (fbm in the
// corotating frame) fill the polygon. The bass rocks the wave's amplitude
// (the hexagon breathes), the treble shimmers the clouds, the mids turn the
// whole pattern slowly against the jet. It never repeats.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(234.34, 435.345));
    let q2 = q + dot(q, q + 34.23);
    return fract(q2.x * q2.y);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 4; i = i + 1) {
        v = v + a * vnoise(q);
        q = q * 2.09 + vec2<f32>(6.7, 12.3);
        a = a * 0.5;
    }
    return v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    // the pole in the middle, the atmosphere in polar coordinates about it
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.2;
    let r = length(p) + 1e-4;
    let th = atan2(p.y, p.x);
    let t = u.time;

    // the jet's rotation; the pattern stands in this frame. The mids turn
    // the whole pattern slowly against it.
    let omega = 0.10 + 0.03 * u.mid * sin(0.13 * t);
    let thj = th - omega * t; // the corotating angle

    // the m = 6 standing wave: the hexagon's boundary radius at this angle
    let eps = 0.14 + 0.05 * u.bass + 0.06 * kick; // the wave amplitude breathes
    let R = 0.85;
    let boundary = R * (1.0 + eps * cos(6.0 * thj));

    // outside the hexagon: the subpolar bands, darker, with their own clouds
    let outbands = fbm(vec2<f32>(th * 2.0 - 0.35 * t, r * 5.0));
    var col = gradient(0.9) * (0.10 * (0.5 + 0.5 * outbands));

    // inside: the polar cloud deck, corotating; stretched azimuthally by the
    // jet's shear
    let clouds = fbm(vec2<f32>(thj * 3.0, r * 6.0 - 0.05 * t));
    let clouds2 = fbm(vec2<f32>(thj * 7.0 + 3.0, r * 11.0));
    let deck = 0.4 + 0.4 * clouds + 0.2 * clouds2;
    // the hexagon's edge: a sharp bright rim (the jet core)
    let rim = exp(-pow((r - boundary) * 22.0, 2.0));
    let inside = smoothstep(boundary, boundary - 0.04, r);
    // the interior's color: warmer toward the pole
    var deckcol = gradient(0.15 + 0.5 * r / R);
    col = mix(col, deckcol * deck * 0.5, inside);
    col = col + u.accents[2] * (rim * (0.5 + 0.4 * kick));

    // the six corner vortices: compact Gaussians at the wave's corners,
    // corotating
    for (var k = 0; k < 6; k = k + 1) {
        let fk = f32(k);
        let va = (fk + 0.5) * TAU / 6.0 + omega * t;
        let vpos = vec2<f32>(cos(va), sin(va)) * (boundary * 0.92);
        let vd = length(p - vpos);
        let vortex = exp(-vd * vd * 90.0);
        // the vortex core spins visibly
        let spin = sin(12.0 * (atan2(p.y - vpos.y, p.x - vpos.x) - t * 1.3) + fk);
        col = col + u.accents[1] * (vortex * (0.5 + 0.3 * spin) * (0.6 + 0.3 * u.treb));
    }

    // the polar vortex at the very center: a small warm eye
    let eye = exp(-r * r * 30.0);
    col = col + gradient(0.05) * (eye * 0.7);

    // the scene breathes with the kick
    col = col * (0.9 + 0.25 * kick);
    return vec4<f32>(col * u.fade, u.fade);
}
