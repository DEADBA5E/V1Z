// native/chladni-square: Chladni's figures of the square plate, computed
// analytically, the nodal lines glowing in the palette's accents.
//
// Chladni's law for the square plate of side pi: the standing wave
//     psi = cos(m x) cos(n y) - cos(n x) cos(m y)
// (and its symmetric partner with +) vanishes along the curves sand gathers
// on. Chladni drew these in 1787; the figures with small m, n are the ones in
// every acoustics text. The plate is a biharmonic oscillator, so the mode's
// pitch goes as m^2 + n^2.
//
// Here the figure is never still: the mode numbers (m, n) drift on irrational
// ratios, so the plate slides through one figure after another and never
// comes back to the same one. What is drawn is the distance to the nodal
// line, |psi| / |grad psi|, so the lines keep an even width at every scale.
//
// The music: the kick tightens and brightens the lines (the plate is driven
// harder), the bass swells the figure's amplitude, and the treble adds a
// fine shimmer of high modes over it.

const PI: f32 = 3.141592653589793;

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

// psi and its gradient for the antisymmetric Chladni figure (m, n) at p in
// [0, pi]^2, returned as (psi, dpsi/dx, dpsi/dy).
fn chladni(p: vec2<f32>, m: f32, n: f32) -> vec3<f32> {
    let cmx = cos(m * p.x);
    let smx = sin(m * p.x);
    let cnx = cos(n * p.x);
    let snx = sin(n * p.x);
    let cmy = cos(m * p.y);
    let smy = sin(m * p.y);
    let cny = cos(n * p.y);
    let sny = sin(n * p.y);
    let psi = cmx * cny - cnx * cmy;
    let dx = -m * smx * cny + n * snx * cmy;
    let dy = -n * cmx * sny + m * cnx * smy;
    return vec3<f32>(psi, dx, dy);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the plate turns slowly, riding the mids so the music visibly rotates it
    let turn = u.time * (0.05 + 0.10 * u.mid);
    let ca = cos(turn);
    let sa = sin(turn);
    var q = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    q = vec2<f32>(ca * q.x - sa * q.y, sa * q.x + ca * q.y);
    let p = q * (PI / 0.86) + vec2<f32>(PI * 0.5);

    // two mode pairs drifting on irrational ratios, kept off the diagonal
    // (m = n kills the antisymmetric figure: there is nothing left to see),
    // and far enough apart that the nodal web is always a web
    let t = u.time * 0.11;
    let m1 = 4.6 + 2.3 * sin(t * 1.41421356 + 0.7);
    let n1 = 1.6 + 1.1 * sin(t * 1.73205081 + 2.1);
    let m2 = 5.2 + 2.1 * sin(t * 1.15470054 + 4.0);
    let n2 = 2.2 + 1.3 * sin(t * 1.29099445 + 1.3);

    let c1 = chladni(p, m1, n1);
    let c2 = chladni(p, m2, n2);

    // the two figures fade through each other on a slow irrational ratio
    let blend = 0.5 + 0.5 * sin(u.time * 0.373 + 1.0);
    let psi = mix(c1.x, c2.x, blend);
    let gr = mix(c1.yz, c2.yz, blend);

    // distance to the nodal line, in plate units; even line width everywhere.
    // Where the blend sits between figures the gradient keeps it honest.
    let dist = abs(psi) / (length(gr) + 1e-4);

    // the kick drives the plate: lines tighten and brighten on the beat
    let kick = exp(-6.0 * fract(u.beat));
    let width = 0.028 * (1.0 - 0.35 * kick - 0.2 * u.bass);
    let line = exp(-dist * dist / (width * width));

    // the plate itself: a cool wash of the deep and mid accents across it,
    // brighter at the antinodes where the metal moves most
    let wash = 0.5 + 0.5 * cos(p.x * 0.6 + p.y * 0.4 + turn);
    let field = 0.5 + 0.5 * clamp(psi, -1.0, 1.0);
    var rgb = mix(u.accents[0], u.accents[1], wash) * (0.30 + 0.15 * field);
    // nodal lines glow hot in the light accent: a wide halo and a bright core,
    // brightening on the kick
    let halo = exp(-dist * dist / (width * width * 4.0));
    rgb = rgb + u.accents[2] * (halo * 0.7 + line * 0.9) * (0.9 + 0.4 * kick + 0.3 * u.bass);
    // the antinodes breathe in the mid accent, swelling with the mids
    rgb = rgb + u.accents[1] * (0.10 * field * field * (0.3 + u.mid));
    // treble: a fine shimmer of a high mode, only where the lines aren't
    let shim = cos(13.0 * p.x + u.time * 1.7) * cos(11.0 * p.y - u.time * 1.3);
    rgb = rgb + u.accents[2] * (0.06 * u.treb * (0.5 + 0.5 * shim) * (1.0 - line));

    return vec4<f32>(rgb * u.fade, u.fade);
}
