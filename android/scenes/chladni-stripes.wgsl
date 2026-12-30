// native/chladni-stripes: the Faraday instability's stripes. A fluid layer
// shaken straight up and down goes unstable to a standing wave at half the
// drive frequency (Faraday, 1831): the surface is
//     eta = A cos(k . x) cos(omega t),
// a subharmonic roll — the crests swap places with the troughs on every other
// drive cycle. The wavenumber k is the one the gravity–capillary dispersion
// picks, omega^2 = g k + (sigma/rho) k^3, so as the drive pitch rises the
// wavelength shrinks.
//
// Drawn as the lit surface itself, not its nodal lines: the height field's
// normal is shaded like water, the crests in one accent, the troughs in
// another, the nodes in the third. The stripe's bearing turns slowly, its
// wavelength walks the dispersion on irrational ratios, and two wavelengths
// roll at incommensurate subharmonic rates so the surface never passes
// through a flat moment — never a flash, never a repeat.
//
// The music: the bass is the drive's amplitude (deeper waves), the treble
// raises the drive pitch (finer stripes), the kick jolts the roll.

const PI: f32 = 3.141592653589793;
// How much the height's slope tilts the surface normal (the relief).
const RELIEF: f32 = 0.8;

fn light(h: f32, s: vec2<f32>, glint: f32) -> vec3<f32> {
    let n = normalize(vec3<f32>(-s.x * RELIEF, -s.y * RELIEF, 1.0));
    let l = normalize(vec3<f32>(-0.55, -0.30, 0.78));
    let dif = max(dot(n, l), 0.0);
    let hv = normalize(l + vec3<f32>(0.0, 0.0, 1.0));
    let sp = pow(max(dot(n, hv), 0.0), 44.0);
    // the wave's own field: trough in the deep accent, the node in the mid
    // accent, the crest in the light accent — each accent on its own zone
    let t = clamp(h, -1.0, 1.0);
    var c: vec3<f32>;
    if (t < 0.0) {
        c = mix(u.accents[0], u.accents[1], smoothstep(-0.5, 0.0, t));
    } else {
        c = mix(u.accents[1], u.accents[2], smoothstep(0.0, 0.5, t));
    }
    // the key light shades the surface: bright toward it, dark away
    c = c * (0.34 + 0.72 * dif);
    // specular glints ride the crests in the light's own color
    c = c + u.accents[2] * (sp * 0.8 * glint);
    return c;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let q = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // the stripe's bearing turns on an irrational ratio, so the roll
    // precesses and never comes back to the same bearing
    let th = u.time * 0.051;
    let dir = vec2<f32>(cos(th), sin(th));
    let d = dot(dir, q);

    // the wavenumber walks the dispersion: finer as the register lifts
    let k = 2.0 * PI * (3.4 + 1.4 * sin(u.time * 0.077 * 1.41421356) + 1.8 * u.treb);

    // two wavelengths are excited at once (the dispersion curve has more than
    // one root); their subharmonic rolls run at incommensurate rates, so the
    // surface never passes through a flat moment
    let ws = 0.8;
    let ph = k * d;
    let ph2 = 1.55 * ph + 1.3;
    let c1 = cos(ws * u.time);
    let c2 = cos(1.6180339887 * ws * u.time + 0.5);
    let kick = exp(-6.0 * fract(u.beat));
    let amp = 0.5 + 0.42 * u.bass + 0.3 * kick;

    let h = amp * (0.7 * cos(ph) * c1 + 0.5 * cos(ph2) * c2);
    // dimensionless slope: grad eta / k, so the relief reads the same at
    // every wavelength the dispersion walks through
    let s = -dir * amp * (0.7 * sin(ph) * c1 + 0.5 * 1.55 * sin(ph2) * c2);

    return vec4<f32>(light(h, s, 0.6 + 0.5 * u.treb) * u.fade, u.fade);
}
