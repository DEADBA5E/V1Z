// native/quasi-phason: a dislocation in a quasicrystal, the defect that
// phasons make, seen the way a dark-field electron micrograph sees it: a
// dim lattice of crystal planes and one bright spiral where the order is
// torn.
//
// A quasicrystal's phases are its soft coordinates: wind one phase around a
// point and you have a phason dislocation, the aperiodic cousin of the screw
// dislocation in a crystal. Here the five-fold wave field is threaded with
// the winding phi_0 = theta, phi_1 = -theta (theta the angle around the
// moving core), a Burgers vector that slips the lattice by one spacing as you
// circle it. Near the core the wave fronts spiral; far away they forget, and
// the perfect five-fold order returns — the strain falls as 1/r.
//
// The lattice is drawn as thin contour lines of the field (the wave fronts,
// the crystal planes), faint on the dark; the strain, the 1/r of the core, is
// drawn bright, so the dislocation glows and its spiral arms show against the
// dim order. The core wanders on irrational ratios; the mid band drives the
// winding's strength, the treble the core's glow. It never ends and never
// starts over.

const TAU5: f32 = 6.283185307179586;
// Waves per screen height.
const CELLS: f32 = 7.0;
// Crystal planes per unit of field height.
const LEVELS: f32 = 5.0;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    let t = u.time;
    // the lattice drifts and turns on irrational periods
    let drift = vec2<f32>(
        0.34 * cos(TAU5 * t / 45.0) + 0.11 * cos(TAU5 * t / 14.7),
        0.34 * sin(TAU5 * t / 52.0) + 0.11 * sin(TAU5 * t / 17.9));
    let turn = TAU5 * t / 107.0;
    let cr = cos(turn);
    let sr = sin(turn);
    let q = vec2<f32>(cr * p.x - sr * p.y, sr * p.x + cr * p.y) + drift;
    // the dislocation core wanders on its own irrational path
    let core = vec2<f32>(
        0.30 * sin(TAU5 * t / 61.0) + 0.10 * sin(TAU5 * t / 23.0),
        0.30 * cos(TAU5 * t / 73.0) + 0.10 * cos(TAU5 * t / 29.0));
    let d = q - core;
    let rd = length(d);
    let theta = atan2(d.y, d.x);
    let k = TAU5 * CELLS;
    // the phason base, ridden by the mid band
    let pa = 0.4 + 0.4 * u.mid;
    let ps = TAU5 * t / 59.0;
    // the winding strength: a full Burgers vector at the core
    let wstr = 0.85 + 0.15 * u.mid;

    // the field and its slope, for clean contour lines
    var f = 0.0;
    var slope = vec2<f32>(0.0);
    for (var j = 0; j < 5; j = j + 1) {
        let a = TAU5 * f32(j) / 5.0 + turn;
        let dir = vec2<f32>(cos(a), sin(a));
        // the dislocation: waves 0 and 1 wind oppositely around the core
        let wj = select(0.0, 1.0, j == 0) - select(0.0, 1.0, j == 1);
        let ph = pa * cos(2.0 * TAU5 * f32(j) / 5.0 + ps) + wj * wstr * theta;
        let s = k * dot(dir, q) + ph;
        f = f + cos(s);
        slope = slope - dir * (k * sin(s));
    }
    f = f / 5.0;
    slope = slope / 5.0;
    let h = clamp(0.5 + 0.52 * f, 0.0, 1.0);
    // distance to the nearest crystal plane in pixels, from the slope
    let lv = h * LEVELS;
    let g = length(slope) * LEVELS;
    let dl = abs(fract(lv) - 0.5) / max(g, 1e-4) * u.resolution.y;
    let line = smoothstep(2.0, 0.7, dl);
    // the strain: 1/r near the core, vanishing far away
    let strain = clamp(1.5 / (rd * k + 0.5), 0.0, 1.0);

    // dark field: crystal planes faint on the dark, the dislocation glowing
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + gradient(h * 0.9 + t / 167.0) * (0.45 * line);
    // the spiral: the planes lit by the strain
    rgb = rgb + u.accents[1] * (0.60 * line * strain);
    // the core glows hot
    rgb = rgb + u.accents[2] * (0.40 * strain * strain);
    // a kick on the beat brightens the defect
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.82 + 0.36 * kick) + u.accents[1] * (0.12 * kick * strain);
    // the treble sharpens the core
    rgb = rgb + u.accents[2] * (0.22 * u.treb * strain * strain);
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
