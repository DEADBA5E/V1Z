// native/optics-grating: a diffraction grating held up to white light — the
// fan of spectra off a compact disc's grooves.
//
// Physics: a grating of pitch a sends light of wavelength lambda into the
// orders sin(theta_m) = m lambda / a. Each wavelength fans into its own set of
// sharp orders; a screen across the frame collects them as bands, brightest
// along the blaze direction. The three accents stand for three wavelength
// bands of the palette, each fanned by the grating equation at its own
// effective lambda, so the fan is always the palette's own spectrum.
//
// Between the orders the field is dark glass; at each order the grating's
// finite number of grooves rings the line with a sin^2 falloff, and the
// envelope of the single-groove diffraction (sin^2 the broader way) softens
// the outer orders. The grating turns slowly with the mids, the fan sweeps;
// the bass widens the blaze so more orders catch the light; the treble
// sparkles the lines.
//
// It drifts forever on irrational ratios; there is no loop to wrap.


// The intensity along one axis at normalised angle x (wavelength-scaled):
// the m-th order sits at x = m, with the grating's line shape around it.
fn order_field(x: f32, orders: f32) -> f32 {
    // distance to the nearest order line
    let m = round(x);
    let dm = x - m;
    // blaze envelope: the m-th order fades with |m| (single-groove diffraction)
    let env = 1.0 / (1.0 + 0.55 * m * m / (orders * orders));
    // line shape: sharp, with a floor of scattered light
    return env * exp(-dm * dm * 260.0) * step(abs(m), orders + 0.49);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);

    // the grating's grooves run at a slow angle that wanders forever; the
    // angle of the fan is the grating's normal
    let ang = u.time * 0.037 + 0.35 * sin(u.time * 0.019) + 0.5 * (u.mid - 1.0);
    let nrm = vec2<f32>(cos(ang), sin(ang));
    // position along the fan axis, in units of one order spacing of the mid band
    let kick = exp(-4.0 * fract(u.beat));
    let spread = 1.0 + 0.4 * u.bass + 0.3 * kick;
    let x = dot(p, nrm) * 9.0 * spread;

    // each accent band fans by its own wavelength: orders sit at m lambda,
    // so the same field evaluated at scaled x
    let lam0 = 0.86;
    let lam1 = 1.0;
    let lam2 = 1.17;
    let orders = 6.0;
    let f0 = order_field(x / lam0, orders);
    let f1 = order_field(x / lam1, orders);
    let f2 = order_field(x / lam2, orders);

    // dark glass ground
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + u.accents[0] * (0.62 * f0)
        + u.accents[1] * (0.62 * f1)
        + u.accents[2] * (0.62 * f2);

    // where two bands land together the light is additive and brighter —
    // the screen's bloom at the coincidences, lifted by the treble
    let coin = f0 * f1 + f1 * f2 + f0 * f2;
    rgb = rgb + mix(u.accents[1], u.accents[2], 0.5) * (coin * (0.25 + 0.35 * u.treb));

    // the zero order: a bright undispersed core where all bands meet
    let core = exp(-x * x * 2.2);
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * (0.16 * core);

    // vignette into the dark
    let r2 = dot(in.uv - vec2<f32>(0.5), in.uv - vec2<f32>(0.5));
    rgb = rgb * (1.0 - 0.4 * r2);
    return vec4<f32>(rgb * u.fade, u.fade);
}
