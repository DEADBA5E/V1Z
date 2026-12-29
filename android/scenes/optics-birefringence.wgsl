// native/optics-birefringence: a crumpled film between crossed polarisers —
// the photoelastic fringe field of birefringent plastic in polarised light.
//
// Physics: a birefringent film holds two wave speeds; a wave crosses it split
// into two, and they emerge a phase apart by the retardance
// delta = (2 pi / lambda) * Dn * t(x, y), with Dn the birefringence and t the
// thickness. Between crossed polarisers the passed intensity is
// I = sin^2(2 chi) * sin^2(delta / 2): chi the angle of the film's optic axis
// to the polariser. The sin^2(2 chi) factor draws the dark isoclinic brushes
// where the axis aligns with the polariser; the sin^2(delta/2) factor draws
// the colored isochromatic contours, one set per wavelength — the three
// accents take the three wavelength bands, so the fringe colors are always
// the palette's.
//
// The film's thickness and axis fields are slow incommensurate marble
// warps, so the contour field flows forever without repeating. The bass is
// the stress: kicks press the film and the contour bands sweep outward
// through the frame. The treble shivers the brushes.

const TAU: f32 = 6.283185307179586;

// A flowing marble field, roughly 0..1, incommensurate in time and space.
fn marble(p: vec2<f32>, t: f32) -> f32 {
    let w1 = sin(dot(p, vec2<f32>(0.8, 0.6)) * 1.1 + t * 0.29)
        + 0.7 * sin(dot(p, vec2<f32>(-0.6, 0.8)) * 1.9 + t * 0.43);
    let w2 = sin(dot(p, vec2<f32>(0.3, -1.0)) * 1.4 + t * 0.37 + w1);
    let v = dot(p, vec2<f32>(0.55, 0.83)) + w1 * 0.8 + w2 * 0.9;
    return fract(v * 0.35);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.4;
    let t = u.time * 0.26;

    // the stress: kicks press the film, raising the retardance count on screen
    let kick = exp(-4.0 * fract(u.beat));
    let stress = 3.2 + 2.0 * u.bass + 1.2 * kick;

    // retardance in half-wavelengths of the mid band
    let drift = vec2<f32>(u.time * 0.013, -u.time * 0.009);
    let ret = marble(p + drift, t) * stress;

    // the optic axis turns slowly across the film; the isoclinic factor
    // sin^2(2 chi) gives the moving dark brushes
    let chi = 0.5 * (p.x * 0.4 - p.y * 0.3) + 0.6 * sin(dot(p, vec2<f32>(0.7, -0.5)) + t * 0.23);
    let iso = sin(2.0 * chi);
    let isoc = iso * iso;

    // per-band retardance: the accents carry the three wavelength bands, each
    // retarded by its own wavelength's count
    let i0 = 0.5 - 0.5 * cos(TAU * (ret * 0.87 + 0.13));
    let i1 = 0.5 - 0.5 * cos(TAU * (ret + 0.0));
    let i2 = 0.5 - 0.5 * cos(TAU * (ret * 1.16 + 0.29));

    // crossed polarisers kill the background; what passes is the fringe field
    var rgb = u.accents[0] * 0.04;
    let passed0 = i0 * isoc;
    let passed1 = i1 * isoc;
    let passed2 = i2 * isoc;
    rgb = rgb + u.accents[0] * (0.6 * passed0)
        + u.accents[1] * (0.6 * passed1)
        + u.accents[2] * (0.6 * passed2);

    // where bands cross bright together the light pools white-ish in the palette
    let pool = passed0 * passed1 + passed1 * passed2 + passed0 * passed2;
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * (0.07 * pool);

    // treble shivers the brushes: a faint shimmer on the dark isoclinics
    rgb = rgb + u.accents[1] * ((1.0 - isoc) * 0.03 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
