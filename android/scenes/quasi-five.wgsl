// native/quasi-five: the Penrose quasicrystal as five plane waves in
// interference, with a second shell of five tau times finer, drifting and
// turning on irrational ratios, its phason mode kneaded by the music.
//
// Sum five plane waves whose wave vectors point at the vertices of a regular
// pentagon and the intensity is quasiperiodic with five-fold symmetry: the
// dual of the de Bruijn pentagrid, locally isomorphic to the Penrose tiling
// (de Bruijn, 1981). The physical quasicrystal's diffraction puts its bright
// peaks on decagrams whose radii stand in ratios of tau = (1+sqrt5)/2, so a
// second shell of waves at tau times the wavenumber is mixed in, fainter: the
// same structure one inflation deeper.
//
// The phasons are the soft modes of a quasicrystal: the phases of the five
// waves in the m=2 Fourier mode, phi_j = A cos(4 pi j / 5 + psi), cost no
// energy and flip tiles locally. The mid band drives them. The whole pattern
// turns and drifts on irrational periods, so it never ends and never starts
// over: this is a drift, not a zoom, so no zoom-period is named.

const TAU5: f32 = 6.283185307179586;
const PHI: f32 = 1.6180339887498949;
// Wave vectors at the five pentagon directions, one shell at unit wavenumber,
// one at tau times it. Waves per screen height: CELLS at the unit shell.
const CELLS: f32 = 9.0;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The five-wave field at x, turned by `turn`, with phason amplitude pa and
// angle ps on the m=2 mode, and a faint second shell at tau. Roughly -1..1.
fn field(x: vec2<f32>, k: f32, turn: f32, pa: f32, ps: f32) -> f32 {
    var f = 0.0;
    for (var j = 0; j < 5; j = j + 1) {
        let a = TAU5 * f32(j) / 5.0 + turn;
        let dir = vec2<f32>(cos(a), sin(a));
        // phason: the m=2 mode of the five phases, the soft mode that flips tiles
        let ph = pa * cos(2.0 * TAU5 * f32(j) / 5.0 + ps);
        f = f + cos(k * dot(dir, x) + ph)
            + 0.45 * cos(PHI * k * dot(dir, x) - ph);
    }
    return f / 5.0;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    // drift forever on irrational periods, never repeating
    let t = u.time;
    let drift = vec2<f32>(
        0.63 * cos(TAU5 * t / 41.0) + 0.21 * cos(TAU5 * t / 13.7),
        0.63 * sin(TAU5 * t / 53.0) + 0.21 * sin(TAU5 * t / 17.3));
    // one turn every 97 seconds: irrational against the drift
    let turn = TAU5 * t / 97.0;
    // the phason mode rides the mid, breathing round its slow circle
    let pa = 0.55 + 0.45 * u.mid;
    let ps = TAU5 * t / 61.0;
    let k = TAU5 * CELLS;
    let f = field(p + drift, k, turn, pa, ps);
    // ridges of the interference: the field rescaled so its peaks reach 1,
    // then a sharp ridge and a hot core at each cell's centre
    let i = clamp(0.5 + 0.62 * f, 0.0, 1.0);
    let ridge = smoothstep(0.20, 0.80, i);
    let core = smoothstep(0.64, 0.94, i);
    var rgb = gradient(i * 1.35 + t / 131.0) * (0.34 + 0.66 * ridge);
    rgb = rgb + u.accents[2] * (0.40 * core);
    // the deep cells sink to a dark tint of the cool accent
    rgb = rgb + u.accents[0] * (0.16 * (1.0 - ridge));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.84 + 0.36 * kick) + u.accents[1] * (0.16 * kick);
    // the treble lights the sharpest ridges
    rgb = rgb + u.accents[2] * (0.20 * u.treb * pow(ridge, 6.0));
    return vec4<f32>(rgb * u.fade, u.fade);
}
