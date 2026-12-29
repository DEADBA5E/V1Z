// native/spectra-zones: a Fresnel zone plate, the real diffraction optic whose
// concentric rings are dark and bright at radii r_n = sqrt(n * lambda * f),
// and here wound into a spiral zone plate — an optical vortex — by a phase
// that also turns with the angle. The rings are the cosine of
//     phi(r, th) = A r^2 + m th,
// A the ring density, m the number of spiral arms: a plate with concentric
// rings when m is whole, and a forked spiral when the treble bends m off a
// whole number. The bass sets A (so the rings crowd or open), the treble the
// arms, and the mid drifts the whole plate round on an irrational rate, so the
// spiral turns forever and never lines back up. Rings finer than a couple of
// pixels fade out instead of aliasing.

const TAU: f32 = 6.283185307179586;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let r = length(p);
    let th = atan2(p.y, p.x);

    // the plate's phase: rings at A r^2 = n*pi, wound by m arms
    let A = 260.0 + 240.0 * u.bass;
    let m = 1.0 + 4.0 * u.treb;
    let drift = u.time * 0.29 + 0.5 * u.mid * sin(u.time * 0.13);
    let phase = A * r * r + m * th + drift;

    // fade rings finer than a couple of pixels (their spacing shrinks as 1/r)
    let dr = TAU / (A * r + 1e-4);
    let drpx = dr * u.resolution.x;
    let aa = smoothstep(2.0, 7.0, drpx);

    let band = cos(phase) * aa; // -1..1, the plate's bright and dark rings
    // a soft central core, like the plate's undiffracted spot
    let core = exp(-r * r * 18.0);

    let kick = exp(-6.0 * fract(u.beat));
    // the plate glows in the accents: bright rings in the hot accent, the dark
    // between in the cool one, coloured along the radius
    let bright = gradient(0.5 + r * 1.4 + th / TAU * 0.5) * 0.6 + u.accents[1] * 0.4;
    let dark = u.accents[0] * 0.5;
    var rgb = mix(dark, bright, smoothstep(-0.15, 0.65, band));
    // the core and a faint outer sheen
    rgb = mix(rgb, u.accents[2] * 0.9 + u.accents[1] * 0.4, core * (0.6 + 0.4 * u.bass));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[2] * (0.10 * u.treb * max(band, 0.0));
    return vec4<f32>(rgb * u.fade, u.fade);
}
