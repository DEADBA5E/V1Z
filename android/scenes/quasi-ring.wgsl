// native/quasi-ring: seven coherent sources on a ring, all in step — the
// Huygens construction played as a quasicrystal. Seven is the smallest fold
// with no ordinary crystal, and seven waves from seven points on a circle
// weave a field with seven-fold symmetry: concentric rings in the middle,
// where the waves arrive together, breaking into seven-fold lobes and arcs
// toward the outside, and never repeating anywhere.
//
// Each pixel sums the seven spherical waves cos(k |x - s_j|): the distance
// to each source is the classic two-point cosine rule, no approximation. The
// ring of sources turns slowly on an irrational period; the bass breathes the
// ring's radius (the whole fringe pattern swells and relaxes); the mid band
// rides the phason — the seven phases in their m=2 mode — and the fringes
// slip past one another. It never ends and never starts over.

const TAU5: f32 = 6.283185307179586;
// Waves per screen height.
const CELLS: f32 = 16.0;
// Sources on the ring.
const N: i32 = 7;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let t = u.time;
    // the ring turns forever on an irrational period
    let rot = TAU5 * t / 83.0;
    // the ring's radius breathes with the bass, and sways with the mid
    let rad = 0.20 + 0.13 * u.bass + 0.04 * u.mid;
    let k = TAU5 * CELLS;
    let r = length(p);
    let th = atan2(p.y, p.x);
    // the phason: the m=2 mode of the seven phases
    let pa = 0.55 + 0.45 * u.mid;
    let ps = TAU5 * t / 61.0;

    var f = 0.0;
    for (var j = 0; j < N; j = j + 1) {
        let sj = TAU5 * f32(j) / f32(N) + rot;
        let d = sqrt(r * r + rad * rad - 2.0 * r * rad * cos(th - sj));
        let ph = pa * cos(2.0 * TAU5 * f32(j) / f32(N) + ps);
        f = f + cos(k * d + ph);
    }
    f = f / f32(N);
    let n = clamp(0.5 + 0.55 * f, 0.0, 1.0);
    // broad bright fringes, hot cores where they crest
    let bright = smoothstep(0.25, 0.85, n);
    let core = smoothstep(0.72, 0.97, n);
    var rgb = gradient(n * 1.3 + t / 137.0) * (0.14 + 0.62 * bright);
    rgb = rgb + u.accents[2] * (0.38 * core);
    // the nodes sink to a dark tint of the cool accent
    rgb = rgb + u.accents[0] * (0.10 * (1.0 - bright));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.74 + 0.44 * kick) + u.accents[1] * (0.16 * kick);
    // the treble lights the crests
    rgb = rgb + u.accents[2] * (0.22 * u.treb * pow(core, 4.0));
    return vec4<f32>(rgb * u.fade, u.fade);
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
