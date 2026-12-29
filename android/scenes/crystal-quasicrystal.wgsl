// native/crystal-quasicrystal: a quasicrystal, matter that is ordered and
// never repeats — drawn as its own electron diffraction. Five plane waves
// point at the vertices of a pentagon; their squared magnitude |Σ exp(i k·r)|²
// is exactly the sharp Bragg pattern a real 5-fold quasicrystal throws, and
// because a quasicrystal has no unit cell the spots fall with five-fold
// symmetry and self-similarity at every scale, so the picture is new at
// every size and never loops.
//
// Real quasicrystals also slide their waves past one another (phasons),
// which is the slow drift here. The bass breathes the wavenumber; the kick
// lights the coincidence sites — the spots where all five waves agree,
// which are the atoms of the quasicrystal; the treble shimmers the bars.

const PI: f32 = 3.14159265;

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
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // a slow drift of the whole lattice, on a ratio that never closes
    p = p + vec2<f32>(u.time * 0.0041, u.time * 0.0067);

    // the bass breathes the wavenumber; the lattice turns on no ratio
    let k = 18.0 * (1.0 - 0.12 * u.bass);
    let rot = u.time * 0.021;
    let cr = cos(rot);
    let sr = sin(rot);
    let q = vec2<f32>(cr * p.x - sr * p.y, sr * p.x + cr * p.y);

    // five plane waves at 72 degrees, each with its own phason drift
    var c: f32 = 0.0;
    var sn: f32 = 0.0;
    for (var j = 0; j < 5; j = j + 1) {
        let a = f32(j) * 2.0 * PI / 5.0;
        let ph = u.time * (0.09 + 0.05 * f32(j) * 0.618);
        let d = k * (cos(a) * q.x + sin(a) * q.y) + ph;
        c = c + cos(d);
        sn = sn + sin(d);
    }

    // the diffraction intensity: |Σ exp(i k·r)|², sharp where the waves agree
    let i = (c * c + sn * sn) / 25.0;
    // the atoms of the quasicrystal: the Bragg spots
    let atom = smoothstep(0.08, 0.40, i);
    // the soft skirt around each spot, its own halo
    let halo = smoothstep(0.03, 0.12, i) * (1.0 - atom);

    // the waves' own sum is the potential whose contours are the Ammann bars
    let s = c / 5.0;
    let bars = 0.5 + 0.5 * cos(s * 14.0);

    let kick = exp(-6.0 * fract(u.beat));
    // a dark cool field, faintly banded by the Ammann bars
    var rgb = u.accents[0] * (0.020 + 0.05 * bars);
    // every spot is tinted through the palette by its place in the potential
    let tint = gradient(0.25 + s * 1.3 + u.time * 0.006);
    rgb = rgb + tint * (atom * 0.75 + halo * 0.22);
    // the kick makes every coincidence flash hot
    rgb = rgb + u.accents[1] * (atom * 0.25 * kick);
    // the treble shimmers the finest bars
    rgb = rgb + u.accents[2] * (0.06 * u.treb * bars * bars);

    rgb = rgb * (0.88 + 0.22 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
