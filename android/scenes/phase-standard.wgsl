// native/phase-standard: the Chirikov standard map's phase portrait, colored
// through the three accent colors.
//
// p' = p + K sin(theta), theta' = theta + p' (mod 2 pi): the kicked rotor,
// the map of a rung kicked once a turn. Below K = K_G = 0.9716354... the
// golden KAM torus survives and the plane is a field of islands and tori;
// above it the last torus breaks and the orbit wanders a chaotic sea. The
// picture is that portrait: each pixel is a start (theta, p), run a short
// while, and colored by how far its orbit drifts in p — near zero on the
// tori (a lattice of closed curves), large in the sea, hottest along the
// cantori and the sticky rims of the islands.
//
// K swells with the bass: the kick is the music. At rest the plane is a
// lattice of tori; on the drop the sea floods in and the islands burn bright
// before they drown.

const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
// The golden critical K: the last KAM torus (rotation the golden mean)
// breaks here.
const KG: f32 = 0.971635406;
const STEPS: i32 = 14;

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
    // the phase cylinder: theta across the width, p across the height,
    // drifting slowly forever on irrational ratios
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p = p * vec2<f32>(TAU, 3.4);
    p.x = p.x + 0.35 * u.time * 0.11 + 0.2 * sin(0.017 * u.time);
    p.y = p.y + 0.6 * sin(0.013 * u.time + 0.7);

    // K rides the bass: the kick drives the rotor
    let K = KG * (0.35 + 1.5 * u.bass);

    // run the map a short while from (theta, p) and watch the drift in p:
    // bounded on a torus, running in the sea
    var th = p.x;
    var pp = p.y;
    var drift = 0.0;
    var stretch = 0.0;
    var vth = 1e-4;
    var vpp = 0.0;
    for (var n = 0; n < STEPS; n = n + 1) {
        let np = pp + K * sin(th);
        let nth = th + np;
        // the tangent map, for a rough finite Lyapunov stretch
        let c = K * cos(th);
        let w0 = vth;
        let w1 = vpp + c * vth;
        vth = w0 + w1;
        vpp = w1;
        let vl = max(length(vec2<f32>(vth, vpp)), 1e-12);
        vth = vth / vl;
        vpp = vpp / vl;
        stretch = stretch + log(vl);
        drift = drift + abs(np - pp);
        th = nth;
        pp = np;
    }
    let lyap = stretch / f32(STEPS);
    let dmean = drift / f32(STEPS);

    // color by the drift: tori dark and banded by the island number, the sea
    // hot, the cantori and sticky rims the brightest
    let sea = smoothstep(0.02, 0.5, dmean);
    let tcol = 0.13 * th + 2.2 * dmean + 0.05 * u.time;
    var rgb = gradient(tcol);
    rgb = mix(u.accents[0] * (0.18 + 0.3 * abs(sin(4.0 * th))), rgb, sea);

    // the sticky rims: a large finite stretch where the drift is small
    let rim = smoothstep(0.35, 1.1, lyap) * (1.0 - sea);
    rgb = rgb + u.accents[1] * (0.55 * rim);

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.66 + 0.55 * kick) + u.accents[1] * (0.14 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
