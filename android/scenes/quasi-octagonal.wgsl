// native/quasi-octagonal: the Ammann-Beenker quasicrystal as four plane waves
// in interference, drawn as the contour map of the field: iso-lines of the
// wave sum, banded like a topographic survey of an eight-fold landscape.
//
// Four waves whose wave vectors point at 0, 45, 90 and 135 degrees sum to a
// quasiperiodic field with eight-fold symmetry, locally isomorphic to the
// Ammann-Beenker tiling of squares and 45-degree rhombs (the octagonal
// quasicrystal of Kuo and his co-workers, 1987; Benett's octagrid is its
// dual). Where the contours close, the field has a peak: those are the
// tiling's vertices. The silver ratio 1+sqrt2 plays tau's part here, so a
// faint second shell at 1+sqrt2 times the wavenumber is mixed in.
//
// The phasons, the m=2 mode of the four phases, are the soft mode: the mid
// band kneads them and the contours slip and reconnect. The map drifts and
// turns on irrational periods, so it never ends and never starts over.

const TAU5: f32 = 6.283185307179586;
const SILVER: f32 = 2.4142135623730951;  // 1 + sqrt2
// Waves per screen height at the unit shell.
const CELLS: f32 = 8.0;
// Contour lines per unit of field height.
const LEVELS: f32 = 7.0;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let t = u.time;
    // drift forever on irrational periods
    let drift = vec2<f32>(
        0.58 * cos(TAU5 * t / 43.0) + 0.19 * cos(TAU5 * t / 14.3),
        0.58 * sin(TAU5 * t / 61.0) + 0.19 * sin(TAU5 * t / 18.7));
    let turn = TAU5 * t / 101.0;
    let cr = cos(turn);
    let sr = sin(turn);
    let q = vec2<f32>(cr * p.x - sr * p.y, sr * p.x + cr * p.y) + drift;
    // the phason: the m=2 mode of the four phases, ridden by the mid band
    let pa = 0.5 + 0.5 * u.mid;
    let ps = TAU5 * t / 71.0;
    let k = TAU5 * CELLS;

    // the four-wave field and its slope, for clean contours
    var f = 0.0;
    var slope = vec2<f32>(0.0);
    for (var j = 0; j < 4; j = j + 1) {
        let a = TAU5 * f32(j) / 4.0;
        let dir = vec2<f32>(cos(a), sin(a));
        let ph = pa * cos(2.0 * TAU5 * f32(j) / 4.0 + ps);
        let s1 = k * dot(dir, q) + ph;
        let s2 = SILVER * k * dot(dir, q) - ph;
        f = f + cos(s1) + 0.40 * cos(s2);
        slope = slope - dir * (k * sin(s1) + 0.40 * SILVER * k * sin(s2));
    }
    f = f / 4.0;
    // height: roughly -1..1
    let h = clamp(0.5 + 0.52 * f, 0.0, 1.0);
    // distance to the nearest contour line in pixels, from the slope
    let lv = h * LEVELS;
    let g = length(slope) * LEVELS / 4.0;  // change of lv per unit length
    let px = u.resolution.y;               // pixels per unit length
    let dl = abs(fract(lv) - 0.5) / max(g, 1e-4) * px;
    let line = smoothstep(2.2, 0.9, dl);
    // bands by height
    var rgb = u.accents[0] * (0.05 + 0.30 * h);
    rgb = rgb + gradient2(h, t) * (0.55 * h);
    // the contour lines in the hot accent, the peaks in the third
    rgb = rgb + u.accents[1] * (0.55 * line);
    let peak = smoothstep(0.86, 0.98, h);
    rgb = rgb + u.accents[2] * (0.45 * peak);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the contour lines
    rgb = rgb + u.accents[2] * (0.25 * u.treb * line);
    return vec4<f32>(rgb * u.fade, u.fade);
}

// A smooth color cycling through the three accents, slowly drifting with time.
fn gradient2(h: f32, t: f32) -> vec3<f32> {
    let x = fract(h * 0.9 + t / 157.0) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}
