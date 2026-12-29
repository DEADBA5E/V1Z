// native/optics-newtons-rings: Newton's rings — the interference figure of the
// wedge of air between a lens and the plate it rests on.
//
// Physics: the air gap grows as the square of the radius, t = r^2 / (2 R), and
// the two reflected waves meet out of step by 4 pi t / lambda + pi (the far
// face flips the phase), so the fringes are dark where r_m^2 = m lambda R —
// rings whose squared radii step evenly, crowding outward. Each wavelength of
// the palette rings at its own spacing; white light becomes concentric bands
// that the accents carry.
//
// The lens breathes with the music: the bass presses the lens to the plate and
// the rings sweep outward; a slow irrational drift walks the contact point
// across the frame forever, so the figure never repeats and never restarts.
// The centre is never quite dark — a real contact — and the fringes fade where
// the gap runs finer than the light can hold.

const TAU: f32 = 6.283185307179586;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    // the contact point drifts on an irrational Lissajous, forever, slowly
    let cx = 0.30 * sin(u.time * 0.0431) + 0.14 * sin(u.time * 0.0213);
    let cy = 0.24 * cos(u.time * 0.0367) + 0.12 * cos(u.time * 0.0171);
    let q = p - vec2<f32>(cx, cy);
    let r2 = dot(q, q);

    // the kick presses the lens: the gap scale breathes, rings sweep out
    let kick = exp(-4.5 * fract(u.beat));
    let press = 1.0 / (1.0 + 0.55 * u.bass + 0.35 * kick);

    // gap in units of the mid-band half-wavelength: r^2 / (lambda R) scales
    // as this; the accents ring at their own wavelengths (order offsets)
    let gap = r2 * press * 34.0;
    let i0 = 0.5 - 0.5 * cos(TAU * gap);
    let i1 = 0.5 - 0.5 * cos(TAU * (gap * 1.21 + 0.33));
    let i2 = 0.5 - 0.5 * cos(TAU * (gap * 1.44 + 0.67));

    // the plate is dark glass, tinted with the cool accent
    var rgb = u.accents[0] * 0.07;
    rgb = rgb + u.accents[0] * (0.5 * i0)
        + u.accents[1] * (0.5 * i1)
        + u.accents[2] * (0.5 * i2);

    // fringes finer than the light can hold dissolve into the plate sheen:
    // spacing falls as 1/r, so past a radius they are one smooth band
    let flat = smoothstep(0.55, 0.85, sqrt(r2));
    let sheen = u.accents[1] * 0.14 * (0.5 + 0.5 * sin(TAU * gap * 0.31));
    rgb = mix(rgb, u.accents[0] * 0.07 + sheen, flat * 0.8);

    // the centre contact: a small dim spot, never fully black
    let contact = exp(-r2 * 220.0);
    rgb = rgb * (1.0 - 0.55 * contact) + u.accents[2] * (0.04 * contact);

    // treble lifts the outer sheen a touch
    rgb = rgb + u.accents[1] * (0.03 * u.treb * flat);
    return vec4<f32>(rgb * u.fade, u.fade);
}
