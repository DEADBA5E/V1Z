// native/phase-circlemap: the sine circle map's devil's staircase and Arnold
// tongues, colored through the three accent colors.
//
// theta' = theta + Omega - (K / 2pi) sin(2 pi theta): the map of a driven
// oscillator — a heart cell under a pacemaker, a relaxation oscillator under
// a drive. Its rotation number rho(Omega, K) is the ratio the drive locks
// to; at K = 1 the graph of rho against Omega is a devil's staircase, a
// Cantor function whose steps are every rational, and in the (Omega, K)
// plane the locked regions are the Arnold tongues, one for each p/q,
// widening out of the K = 0 axis and filling the line at K = 1.
//
// The picture is that (Omega, K) plane: each pixel runs the map and measures
// the rotation number, colored by which rational it locks to and how fast it
// gets there; the unlocked threads glow. The bass pushes K up: with the drop
// the tongues close over the plane and the staircase is complete.

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
const STEPS: i32 = 22;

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
    // the (Omega, K) plane: Omega across, K up, drifting slowly forever
    var p = in.uv;
    p.x = p.x + 0.012 * u.time * 0.13 + 0.02 * sin(0.007 * u.time);
    let om = fract(p.x);
    let kk = clamp(p.y + 0.04 * sin(0.011 * u.time + 3.0 * p.x), 0.0, 1.0);
    // the kick drives K up from below 1 toward the critical line
    let K = clamp(kk * (0.45 + 0.7 * u.bass), 0.0, 1.15);

    // run the map and measure the rotation number
    var th = 0.31;
    let Kc = K / TAU;
    for (var n = 0; n < 8; n = n + 1) {
        th = th + om - Kc * sin(TAU * th);
    }
    var th0 = th;
    for (var n = 0; n < STEPS; n = n + 1) {
        th = th + om - Kc * sin(TAU * th);
    }
    let rho = fract((th - th0) / f32(STEPS) + 0.5) - 0.5 + om;
    let wr = fract(rho);

    // color by the rotation number: locked to a rational it sits on a tongue
    // and the hue bands the tongues; unlocked threads between them glow
    let num = wr * 12.0;
    let d = abs(fract(num) - 0.5);
    let tongue = smoothstep(0.5, 0.18, d);
    let tcol = wr * 2.0 + 0.08 * u.time;
    var rgb = gradient(tcol);
    rgb = rgb * (0.3 + 0.7 * tongue);
    // the unlocked threads: where rho is far from a low rational, a glow
    rgb = rgb + u.accents[2] * (0.35 * (1.0 - tongue) * kk);

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.68 + 0.52 * kick) + u.accents[1] * (0.13 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
