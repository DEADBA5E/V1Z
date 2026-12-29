// native/spectra-quasicrystal: a decagonal quasicrystal, drawn as its
// diffraction — a sum of five plane waves whose directions are a fifth of a
// turn apart. Five cosine waves at pentagonal angles are the real low-order
// Fourier model of a 10-fold (decagonal) quasicrystal's reciprocal lattice:
// incommensurate periods, no unit cell, and a pattern that never repeats,
// however far you travel.
//
// The two lattices (one at scale 1, one at the golden ratio) are incommensurate
// with each other too, so the fine structure is genuine: the bass drives the
// coarse lattice's brightness, the treble the fine lattice's, and the mid
// slides each wave's phase on its own irrational rate, so the crystal turns
// and reshuffles forever without ever coming back. A kick draws a bright,
// short-lived flash through the peaks (never a full-frame flash).

const TAU: f32 = 6.283185307179586;
const PHI: f32 = 1.618033988749895; // the golden ratio: the two scales never meet
const SCALE: f32 = 150.0;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The sum of five cosines at pentagonal wavevectors, scaled by `s`, each wave
// phase-shifted by its own entry of `ph`; returned in -1..1.
fn waves(p: vec2<f32>, s: f32, ph: array<f32, 5>) -> f32 {
    var sum = 0.0;
    for (var j: u32 = 0u; j < 5u; j = j + 1u) {
        let a = f32(j) * TAU / 5.0;
        let k = vec2<f32>(cos(a), sin(a));
        sum = sum + cos(s * dot(k, p) + ph[j]);
    }
    return sum / 5.0;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // each wave's phase slides on its own irrational rate: the pattern turns
    // and reshuffles forever, and never repeats
    let t = u.time;
    let ph_coarse = array<f32, 5>(t * 0.071, t * 0.113, t * 0.187, t * 0.293, t * 0.461);
    let ph_fine = array<f32, 5>(t * 0.061 + 2.1, t * 0.097 + 1.3, t * 0.149 + 0.4, t * 0.223 + 2.8, t * 0.337 + 1.9);

    // a slow rotation of the whole lattice on an incommensurate angle, so the
    // 10-fold symmetry never lines the picture back up with itself
    let rot = t * 0.043;
    let c = cos(rot);
    let s = sin(rot);
    let q = vec2<f32>(c * p.x + s * p.y, -s * p.x + c * p.y);

    let coarse = waves(q, SCALE, ph_coarse);
    // the fine lattice rides the treble and sits at the golden ratio
    let fine = waves(q, SCALE * PHI, ph_fine);
    let v = coarse + u.treb * 0.8 * fine; // roughly -1.8..1.8

    // the Bragg peaks: where the waves all align, the field is bright and sharp
    let intensity = clamp(v * 0.35 + 0.5, 0.0, 1.0);
    let dots = smoothstep(0.66, 0.85, intensity);
    let lattice = smoothstep(0.30, 0.66, intensity);

    // a kick lights the peaks from within
    let kick = exp(-6.0 * fract(u.beat));

    // dark field in the cool accent, and the peaks — the diffraction spots —
    // bright and cycling through the accents as they run across the crystal
    var rgb = u.accents[0] * (0.05 + 0.32 * lattice);
    rgb = rgb + u.accents[1] * (0.12 * lattice);
    let dotcol = gradient(0.5 + q.x * 1.3 + q.y * 0.7 + 0.3 * v);
    rgb = rgb + dotcol * dots * (0.95 + 0.45 * kick);
    // the mid warms the field as it rises
    rgb = mix(rgb, rgb + u.accents[2] * (0.05 * u.mid * lattice), 0.5);
    return vec4<f32>(rgb * u.fade, u.fade);
}
