// native/field-tesla: the arcs streaming off a Tesla coil. The terminal is a
// torus on top of a short coil, wrapped in a wide corona of plasma; from it,
// arcs shoot out in all directions, each a jagged, branching streamer that
// flickers with the AC (the treble) and lengthens and shortens as the coil
// charges and discharges. Streamers brighten and dim continuously, so the
// picture never rests and never replays: each moment's set of arcs is its own.
//
// A streamer is a short radial arc: near its own angle it is a thin channel at
// a radius that wanders with 1/f noise, with a white-hot core and a wide
// colored glow that cycles through the accents round the terminal. The kick
// charges the coil and sends the arcs out further.

const TAU: f32 = 6.283185307179586;

fn hash11(n: f32) -> f32 {
    return fract(sin(n) * 43758.5453);
}

fn vnoise(x: f32) -> f32 {
    let i = floor(x);
    let f = x - i;
    let u = f * f * (3.0 - 2.0 * f);
    return mix(hash11(i), hash11(i + 1.0), u);
}

fn angdiff(a: f32, b: f32) -> f32 {
    return atan2(sin(a - b), cos(a - b));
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

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let xc = (in.uv.x - 0.5) * 2.0 / aspect;
    let yc = (in.uv.y - 0.5) * 2.0;

    // the coil and its terminal
    let term = vec2<f32>(0.0, -0.42);
    let rel = vec2<f32>(xc, yc) - term;
    let r = length(rel);
    let phi = atan2(rel.y, rel.x);

    // the coil: a vertical rod with turns
    let rod = abs(xc) < 0.028 && yc < -0.42 && yc > -0.95;
    let turns = 0.5 + 0.5 * sin(yc * 90.0 + u.time * 6.0);
    let rodglow = (1.0 - abs(xc) / 0.028) * (0.4 + 0.6 * turns);
    // the torus terminal
    let tr = length(vec2<f32>(r - 0.10, rel.y)) - 0.045;

    // streamers: 12 main arcs and 12 branches, brightening and dimming
    var glow = 0.0;
    var core = 0.0;
    let charge = 0.6 + 0.4 * u.bass;
    for (var i = 0; i < 12; i = i + 1) {
        let fi = f32(i);
        let theta = (fi / 12.0) * TAU + (hash11(fi * 3.7) - 0.5) * 0.5;
        // each streamer breathes on its own AC rhythm, never fully out
        let on = 0.55 + 0.45 * smoothstep(0.4, 0.6, hash11(fi * 1.3 + floor(u.time * 2.6) * 0.71));
        let flick = 0.8 + 0.2 * sin(u.time * 38.0 + fi * 2.9) * (0.4 + u.treb);
        let reach = (0.6 + 0.35 * hash11(fi * 5.1)) * charge * flick;
        let dphi = angdiff(phi, theta);
        let lobe = exp(-dphi * dphi * 12.0);
        let rpath = reach * (1.0 + 0.10 * (vnoise(phi * 5.0 + fi) - 0.5) * 4.0);
        let dr = r - rpath;
        let g = exp(-dr * dr / (0.026 * 0.026)) * lobe * on;
        glow = glow + g * 2.0;
        core = core + exp(-dr * dr / (0.007 * 0.007)) * lobe * on;
        // a shorter branch off each main arc
        let th2 = theta + 0.35 * (hash11(fi * 7.3) - 0.5);
        let dphi2 = angdiff(phi, th2);
        let lobe2 = exp(-dphi2 * dphi2 * 18.0);
        let rpath2 = reach * 0.55 * (1.0 + 0.12 * (vnoise(phi * 6.0 + fi + 5.0) - 0.5) * 4.0);
        let dr2 = r - rpath2;
        glow = glow + exp(-dr2 * dr2 / (0.02 * 0.02)) * lobe2 * on * 0.9;
    }

    var rgb = u.accents[0] * 0.05;
    // the wide corona of plasma around the terminal
    rgb += u.accents[1] * exp(-r * r / 0.14) * 0.9 * charge;
    rgb += u.accents[2] * exp(-r * r / 0.05) * 0.4 * charge;
    // the coil and terminal
    rgb += u.accents[1] * rodglow * (0.5 + 0.5 * u.mid);
    rgb += u.accents[2] * exp(-tr * tr / 0.0012) * 1.6;
    rgb += u.accents[1] * exp(-tr * tr / 0.004) * 0.7;

    // the arcs: hot white core, colored glow cycling round the terminal
    let white = (u.accents[0] + u.accents[1] + u.accents[2]) * 0.333;
    let arc_col = gradient(phi / TAU + 0.15);
    rgb += white * core * 3.0;
    rgb += arc_col * glow * 1.2;
    rgb += u.accents[2] * glow * 0.5;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.75 + 0.4 * kick) + u.accents[1] * (0.12 * kick);
    rgb = rgb + u.accents[2] * (0.05 * u.treb);

    return vec4<f32>(rgb * u.fade, u.fade);
}
