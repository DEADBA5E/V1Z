// native/field-spiral: the electric field lines of a charge in circular orbit.
// The field at each point points from where the charge WAS when the light left
// it, and that retarded position lags further and further behind the farther
// out you look. A field line that leaves the orbit as a radial ray therefore
// bends into a spiral: the retarded phase along it is
//     s = arg(p) + (omega / c) * |p|,
// constant on each field line. That is an Archimedean spiral, and the whole
// picture turns with the charge (the field is carried round the orbit). The
// charge itself is the bright point riding on its own spiral.
//
// The scene never restarts: it is a steadily rotating field, and the treble
// tightens the spiral (the phase lag), the bass speeds the turn.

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

fn level(t: f32, w: f32) -> f32 {
    let d = 0.5 - abs(fract(t) - 0.5);
    return exp(-d * d / (w * w));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // The orbit. omega is the turn's angular speed (the picture rotates with
    // it); k = omega / c is how many radians of lag one world unit of radius
    // costs, the spiral's tightness. The treble tightens it.
    let omega = 0.22 + 0.10 * u.bass;
    let k = 9.0 + 6.0 * u.treb;

    let r = max(length(p), 1e-4);
    let arg = atan2(p.y, p.x);
    // retarded phase: the picture rotates with the charge and lags with radius
    let s = arg + k * r - omega * u.time;

    // field lines are level sets of s; they crowd and thin near the center
    // (the phase there changes fastest), so fade them there.
    let field = level(s / TAU * 10.0 + 0.5, 0.014);
    // field strength ~ 1/r^2: the filaments are bright near the orbit, dim far
    let strong = clamp(0.09 / (r * r), 0.0, 1.0);

    var rgb = u.accents[0] * 0.05;
    rgb += gradient(s / TAU * 1.6 + 0.1) * field * (0.28 + 0.9 * strong);

    // the orbiting charge, bright and small, on its spiral
    let orbit_r = 0.22;
    let charge = vec2<f32>(cos(omega * u.time), sin(omega * u.time)) * orbit_r;
    let dq = p - charge;
    rgb += u.accents[1] * exp(-dot(dq, dq) * 320.0) * 1.6;
    rgb += u.accents[2] * exp(-dot(dq, dq) * 90.0) * 0.35;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.14 * kick);
    rgb = rgb + u.accents[2] * (0.05 * u.treb);

    return vec4<f32>(rgb * u.fade, u.fade);
}
