// native/terrain-chladni: a Chladni plate's nodal lines, risen as sand dunes.
//
// A square plate bowed at a resonant frequency does not move along the lines
// where the two standing-wave modes cancel — the nodal lines — and sand thrown
// on the plate collects there: the Chladni figures. The mode here is
// A = cos(n π x) cos(m π y) − cos(m π x) cos(n π y), the classic square-plate
// solution, and the sand is drawn as dunes of light piled on every nodal line,
// lit from one side. The plate re-tunes: every twelve beats the mode steps to
// the next of eight and the two figures cross-fade through the accents, so the
// dunes keep re-forming, never a jump. The bass widens the dunes, the mids bow
// the plate, and the treble makes the sand glint.

const PI: f32 = 3.14159265;
const NS: array<i32, 8> = array<i32, 8>(2, 3, 4, 3, 5, 4, 5, 6);
const MS: array<i32, 8> = array<i32, 8>(1, 1, 2, 3, 3, 4, 4, 5);

fn chladni(p: vec2<f32>, n: i32, m: i32) -> f32 {
    let a = PI * f32(n);
    let b = PI * f32(m);
    return cos(p.x * a) * cos(p.y * b) - cos(p.x * b) * cos(p.y * a);
}

// the bowed plate's amplitude at p: the current mode, cross-faded into the next
fn field(p: vec2<f32>) -> f32 {
    let seg = u.beat / 12.0;
    let idx = i32(floor(seg)) % 8;
    let f = fract(seg);
    let n0 = NS[idx];
    let m0 = MS[idx];
    let n1 = NS[(idx + 1) % 8];
    let m1 = MS[(idx + 1) % 8];
    let a0 = chladni(p, n0, m0);
    let a1 = chladni(p, n1, m1);
    let ss = smoothstep(0.1, 0.9, f);
    // the mids bow the plate: a larger amplitude sharpens the dunes
    return mix(a0, a1, ss) * (0.7 + 0.8 * u.mid);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    // the plate fills the frame (stretched to the frame's aspect)
    let p = uv;

    let a = field(p);
    // sand gathers on the nodal lines: bright where the plate is still
    let width = 0.14 + 0.1 * u.bass;
    let dune = 1.0 - smoothstep(0.0, width, abs(a));

    // the dune crests catch the light on one side, the plate shadows the other
    let e = 0.004;
    let gx = field(p + vec2<f32>(e, 0.0)) - a;
    let gy = field(p + vec2<f32>(0.0, e)) - a;
    let sun = normalize(vec2<f32>(0.55, -0.6));
    let lit = clamp(dot(vec2<f32>(gx, gy), sun) * 50.0, -1.0, 1.0);

    let sand = mix(u.accents[2], vec3<f32>(1.0), 0.35);
    let plate = u.accents[0] * 0.05;
    let crest = mix(plate, sand * 1.25, 0.5 + 0.5 * lit);
    var rgb = mix(plate, crest, dune);

    // the treble makes the sand glint
    rgb += sand * (0.18 * u.treb * dune);
    // a kick brightens the plate for an instant
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (1.0 + 0.12 * kick);

    let g = pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(g * u.fade, u.fade);
}
