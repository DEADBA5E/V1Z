// native/spectra-lissajous: an oscilloscope, and the music is the two signals
// on its plates. A Lissajous figure is the trace of x = sin(a t) against
// y = sin(b t); the ratio a:b is 3:2 here — the real closed figure — and it
// is drawn whole, as the persistent phosphor would show it, while a hot comet
// rides the beam's current position around the loop. The mid tilts the phase
// between the plates (which reshapes the loop), the bass drives the beam
// harder (a bigger, brighter figure), and the treble draws a second, finer
// 5:4 loop on top. The phase drifts on irrational ratios so the figure morphs
// forever and never lines back up.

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

// Squared point-to-segment distance: the min is taken over squared values
// (the same argmin), and one sqrt at the end recovers the true distance.
fn segdist2(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let tt = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-8), 0.0, 1.0);
    let q = p - (a + ab * tt);
    return dot(q, q);
}

// The main 3:2 figure: x = sin(3t), y = sin(2t + d). The integer ratio is
// what closes the loop; the mid tilts d, the bass the size. d and the scale
// are hoisted: they do not depend on t, so they are computed once a frame,
// not once a sample.
fn point1(t: f32, d: f32, scale: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(sin(3.0 * t), sin(2.0 * t + d)) * scale;
}

// The treble's finer 5:4 figure.
fn point2(t: f32, d: f32) -> vec2<f32> {
    return vec2<f32>(sin(5.0 * t + d), sin(4.0 * t)) * vec2<f32>(0.30, 0.16);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // a faint graticule so the screen reads as the instrument's glass
    let g = fract(p * 8.0);
    let grid = (1.0 - smoothstep(0.0, 0.03, min(g.x, g.y))) * 0.07;

    let wpx = 1.5 / max(u.resolution.x, 1.0);

    // the whole 3:2 figure, sampled densely as a continuous glowing curve.
    // Each endpoint is sampled once and carried to the next segment, so the
    // sin count halves, and the distance runs squared until the one sqrt at
    // the end.
    let d1 = 0.55 + 2.0 * u.mid + u.time * 0.113;
    let scale1 = vec2<f32>(0.44, 0.24) * (0.78 + 0.20 * u.bass);
    var dmin2a = 1e20;
    var prev = point1(0.0, d1, scale1);
    for (var i: i32 = 0; i < 96; i = i + 1) {
        let next = point1(f32(i + 1) / 96.0 * TAU, d1, scale1);
        dmin2a = min(dmin2a, segdist2(p, prev, next));
        prev = next;
    }
    // a crisp core with a soft phosphor halo around it
    let dmin = sqrt(dmin2a);
    let core = 1.0 - smoothstep(0.8 * wpx, 3.0 * wpx, dmin);
    let halo = exp(-dmin2a / (0.030 * 0.030));
    let figure = core * 0.85 + halo * 0.45;

    // the treble's 5:4 figure rides on top, only as bright as the treble
    let d2 = 1.3 + u.time * 0.061;
    var dmin2b = 1e20;
    prev = point2(0.0, d2);
    for (var i: i32 = 0; i < 64; i = i + 1) {
        let next = point2(f32(i + 1) / 64.0 * TAU, d2);
        dmin2b = min(dmin2b, segdist2(p, prev, next));
        prev = next;
    }
    let dmin2 = sqrt(dmin2b);
    let core2 = 1.0 - smoothstep(0.8 * wpx, 3.0 * wpx, dmin2);
    let figure2 = (core2 * 0.85 + exp(-dmin2b / (0.022 * 0.022)) * 0.4) * u.treb;

    // the comet: the beam now, hot and glowing
    let head = point1(u.time, d1, scale1);
    let hd = dot(p - head, p - head);
    let hw = 0.024;
    let comet = exp(-hd / (hw * hw));

    let kick = exp(-6.0 * fract(u.beat));
    // the phosphor glass, dim; the figure glowing and coloured along its curve
    var rgb = u.accents[0] * (0.07 + grid);
    rgb = rgb + gradient(0.3 + p.x * 0.7 + p.y * 0.4) * figure * (0.75 + 0.55 * u.bass);
    rgb = rgb + gradient(0.85 + p.x * 0.5 - p.y * 0.5) * figure2 * 0.8;
    // the comet head is hot toward the warm accent
    rgb = rgb + (gradient(0.4 + u.time * 0.3) * 0.7 + u.accents[1] * 0.5) * comet * (1.0 + 0.6 * kick);
    rgb = rgb * (0.85 + 0.3 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
