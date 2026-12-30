// native/field-dipole: the electric field of a dipole — two opposite point
// charges whose field lines and equipotentials fill the frame as two families
// of orthogonal circles (Apollonian circles). The dipole slowly turns, so the
// whole field turns with it, and the bass stretches the two charges apart.
//
// In two dimensions a line charge's potential is logarithmic, so for charges
// +q at a and -q at -a the potential is
//     phi = ln |p - a| - ln |p + a|          (equipotentials: |p-a|/|p+a| = c)
// and the stream function is
//     psi = arg(p - a) - arg(p + a)          (field lines: psi = c).
// Both families are circles: equipotentials are the circles that do not pass
// through the charges, field lines are the circles that do, and the two
// families cross at right angles everywhere — the textbook dipole picture.

const TAU: f32 = 6.283185307179586;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// A smooth thin line at each integer of t (0..1 cycle); w is its half-width
// as a fraction of the spacing.
fn level(t: f32, w: f32) -> f32 {
    let d = 0.5 - abs(fract(t) - 0.5); // distance to the nearest integer, 0..0.5
    return exp(-d * d / (w * w));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // The dipole axis turns steadily (a period of 48 s; it is a rotating
    // dipole, not a looping camera).
    let ang = u.time * 0.131;
    let axis = vec2<f32>(cos(ang), sin(ang));
    // The charges breathe apart with the bass.
    let a = 0.20 + 0.05 * u.bass;
    let q = axis * a;

    let rp = p - q;
    let rm = p + q;
    let rp_len = max(length(rp), 1e-4);
    let rm_len = max(length(rm), 1e-4);

    let phi = log(rp_len / rm_len); // potential
    let psi = atan2(rp.y, rp.x) - atan2(rm.y, rm.x); // stream function, in (-2pi, 2pi)

    // Field lines: 24 of them round the full turn. Equipotentials: geometrically
    // spaced (phi/step = k), which is what ln of the ratio gives naturally.
    let field = level(psi / TAU * 24.0 + 0.5, 0.016);
    let equip = level(phi / 0.22, 0.026);

    // Field strength: lines and levels crowd where the field is strong, so fade
    // them there instead of letting them alias into a couple of pixels.
    let e = 1.0 / rp_len + 1.0 / rm_len;
    let strong = clamp(e * 0.18, 0.0, 1.0);
    let crowd = smoothstep(1.2, 3.2, e * 0.22);

    var rgb = u.accents[0] * 0.055; // the dark field
    // field lines glow, colored round the dipole, brightest near the charges
    rgb += gradient(psi / TAU * 2.0 + 0.25) * field * (0.35 + 0.9 * strong) * (1.0 - 0.55 * crowd);
    // equipotentials, fainter, in the cool accent, also fading when crowded
    rgb += u.accents[2] * equip * (0.22 + 0.4 * strong) * (1.0 - 0.5 * crowd);
    // the two charges, small and hot
    let c1 = exp(-dot(rp, rp) * 240.0);
    let c2 = exp(-dot(rm, rm) * 240.0);
    rgb += u.accents[1] * (c1 + c2) * 1.7;
    rgb += (u.accents[0] + u.accents[2]) * (c1 + c2) * 0.25;

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.15 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.06 * u.treb);

    return vec4<f32>(rgb * u.fade, u.fade);
}
