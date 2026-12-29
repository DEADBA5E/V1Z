// native/optics-soap-film: a soap film standing in light, its colors the
// thin-film interference of white light off its two faces.
//
// Physics: a film of thickness d reflects two copies of the same wave, one
// off the front, one off the back. They meet a half-wavelength out of step
// (the front face flips the phase, n_film > n_air) plus the path difference
// 2 n d cos(theta). Each wavelength lambda of the light interferes by its own
// amount, so white light comes apart into bands: I = 1 - cos(4 pi n d /
// lambda) per channel, roughly. Here the three accents stand in for three
// wavelength bands of the palette, and each is sent through the interference
// law at its own effective wavelength, so the film's swirl of thickness reads
// as flowing sheets of palette color — never a hard-coded hue.
//
// The thickness field is a slow marble of standing waves (domain-warped), so
// the film flows forever without repeating. The bass swells the film (the
// bands sweep outward), the treble shivers the surface.
//
// It drifts forever on irrational ratios; there is no loop to wrap.

const TAU: f32 = 6.283185307179586;

// A smooth incommensurate marble field for the film thickness, 0..1.
fn thickness(p: vec2<f32>, t: f32) -> f32 {
    // two nested warps keep it from ever looking like plain stripes
    let w1 = sin(dot(p, vec2<f32>(0.9, 0.44)) + t * 0.31)
        + 0.6 * sin(dot(p, vec2<f32>(-0.5, 0.87)) * 1.7 + t * 0.47);
    let w2 = sin(dot(p, vec2<f32>(0.31, -0.95)) * 1.3 + t * 0.23 + w1 * 0.8);
    let v = dot(p, vec2<f32>(0.71, 0.71)) * 0.9 + w1 * 0.9 + w2 * 0.7 + t * 0.11;
    return fract(v * 0.5);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.6;
    let t = u.time * 0.30;

    // bass swells the film; kick snaps a wave of thickness across it
    let kick = exp(-4.0 * fract(u.beat));
    let swell = 1.0 + 0.35 * u.bass + 0.20 * kick;
    // film thickness in half-wavelengths of the mid band: this many orders of
    // interference are on screen at once
    let orders = 5.0 * swell;
    let d = thickness(p + vec2<f32>(u.time * 0.017, -u.time * 0.011), t) * orders;

    // Interference law per accent band: I = 0.5*(1 - cos(2 pi (d + phase))).
    // Each accent band carries its own order offset, as its own wavelength
    // would: the three channels never peak together, so the film is always
    // colored, and always in the palette.
    let ph0 = d + 0.00;
    let ph1 = d + 0.62;
    let ph2 = d + 1.31;
    let i0 = 0.5 - 0.5 * cos(TAU * ph0);
    let i1 = 0.5 - 0.5 * cos(TAU * ph1);
    let i2 = 0.5 - 0.5 * cos(TAU * ph2);

    // thin-film colors on a dark ground; the ground is the cool accent, deep
    var rgb = u.accents[0] * 0.06;
    rgb = rgb + u.accents[0] * (0.55 * i0)
        + u.accents[1] * (0.55 * i1)
        + u.accents[2] * (0.55 * i2);

    // the film's specular slick: a broad sheen that rides the warp, treble-lit
    let slick = 0.5 + 0.5 * sin(dot(p, vec2<f32>(-0.42, 0.91)) + t * 0.53);
    rgb = rgb + mix(u.accents[1], u.accents[2], 0.5) * (0.10 * slick * (0.4 + 0.6 * u.treb));

    // soft edge darkening so it sits in the frame
    let r2 = dot(in.uv - vec2<f32>(0.5), in.uv - vec2<f32>(0.5));
    rgb = rgb * (1.0 - 0.5 * r2);
    return vec4<f32>(rgb * u.fade, u.fade);
}
