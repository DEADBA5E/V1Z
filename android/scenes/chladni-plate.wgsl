// native/chladni-plate: a square Chladni plate seen as sand. The plate's
// standing wave is Chladni's own law,
//     psi = cos(m x) cos(n y) - cos(n x) cos(m y),
// and the grains feel it the way sand does: where the plate moves they are
// thrown off, where it is still they settle. So the grain field is dense on
// the nodal lines and thin at the antinodes, and on the kick it jumps.
//
// The figure drifts through the mode numbers on irrational ratios, so the
// sand's web never repeats. The grains are a hash field jittered toward the
// nearest nodal line along -grad psi (the way a grain walks downhill of the
// vibration), settled by how still the plate is under it.
//
// The music: the kick shakes the antinodes (the sand there hops and
// scatters), the bass sets how hard the plate is driven, the treble adds a
// fine spray over everything.

const PI: f32 = 3.141592653589793;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Chladni's figure (m, n): psi and grad psi at p in [0, pi]^2.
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

// A small integer hash -> [0, 1): the grain's identity. pcg2d, cheap and
// stable in f32 when the cell is kept small (the uv here is < 2^13).
fn hash2(v: vec2<f32>) -> vec2<f32> {
    var w = vec2<u32>(bitcast<u32>(v.x), bitcast<u32>(v.y));
    w = w * 1664525u + 1013904223u;
    w.x = w.x + w.y * 1664525u;
    w.y = w.y + w.x * 1664525u;
    w = w ^ (w >> vec2<u32>(16u));
    w.x = w.x + w.y * 1664525u;
    w.y = w.y + w.x * 1664525u;
    w = w ^ (w >> vec2<u32>(16u));
    return vec2<f32>(f32(w.x & 0x00FFFFFFu) / 16777216.0, f32(w.y & 0x00FFFFFFu) / 16777216.0);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var q = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // the plate turns slowly, riding the mids so the music rotates the figure
    let turn = u.time * (0.04 + 0.08 * u.mid);
    let ca = cos(turn);
    let sa = sin(turn);
    q = vec2<f32>(ca * q.x - sa * q.y, sa * q.x + ca * q.y);
    let p = q * (PI / 0.86) + vec2<f32>(PI * 0.5);

    // the figure: two mode pairs drifting on irrational ratios
    let t = u.time * 0.13;
    let m1 = 3.0 + 2.3 * sin(t * 1.41421356 + 1.1);
    let n1 = 2.5 + 2.0 * sin(t * 1.73205081 + 3.7);
    let m2 = 4.0 + 2.5 * sin(t * 1.15470054 + 5.2);
    let n2 = 3.5 + 2.1 * sin(t * 1.29099445 + 0.4);
    let blend = 0.5 + 0.5 * sin(u.time * 0.29 + 2.0);

    let c1 = chladni(p, m1, n1);
    let c2 = chladni(p, m2, n2);
    let psi = mix(c1.x, c2.x, blend);
    let gr = mix(c1.yz, c2.yz, blend);

    let kick = exp(-6.0 * fract(u.beat));
    // stillness of the plate here: 1 on the nodal line, 0 at the antinodes
    let g2 = length(gr) + 1e-4;
    let dist = abs(psi) / g2;
    let width = 0.10 + 0.06 * kick;
    let still = exp(-dist * dist / (width * width));

    // grains walk toward the nodal line by a fraction of the distance, the
    // walk broken into cell-sized steps so the field stays grainy
    let cells = vec2<f32>(u.resolution.x, u.resolution.y) / 3.0;
    let uv = in.uv * cells;
    // jitter the lookup downhill of the vibration, more when the plate is
    // driven hard: sand migrates onto the lines. One plate unit is this many
    // cells (the plate spans the frame height, PI/0.86 units tall).
    let cells_per_unit = (u.resolution.y / 3.0) * (0.86 / PI);
    let push = (0.5 + 0.5 * u.bass) * 0.06;
    let juv = uv - (gr / g2) * (dist * push * cells_per_unit);
    // on the kick the moving sand hops: its cells get a random displacement
    let hop = hash2(floor(juv) + floor(u.beat * 7.0)) - vec2<f32>(0.5);
    let juv2 = juv + hop * (1.0 - still) * (kick * 4.0 + u.treb * 1.5);
    let id = floor(juv2);
    let rnd = hash2(id);

    // a grain exists where its hash lands in the settled density
    let density = 0.10 + 0.85 * still * (0.6 + 0.4 * u.bass);
    let grain = step(1.0 - density, rnd.x);
    // grain shading: a tiny parabola so each speck reads as a grain, not a dot
    let local = fract(juv2) - vec2<f32>(0.5);
    let body = 1.0 - smoothstep(0.18, 0.5, length(local));
    let sand = f32(grain) * (0.55 + 0.45 * body);

    // the plate under the sand: a cool wash of the deep and mid accents,
    // brighter where the metal moves
    let field = 0.5 + 0.5 * clamp(psi, -1.0, 1.0);
    let wash = 0.5 + 0.5 * cos(p.x * 0.6 + p.y * 0.4 + turn);
    var rgb = mix(u.accents[0], u.accents[1], wash) * (0.26 + 0.12 * field);
    // the sand takes the hot accent, lit harder where it piles deep
    let heap = sand * (0.55 + 0.45 * still);
    rgb = rgb + mix(u.accents[1], u.accents[2], 0.35 + 0.3 * rnd.y) * heap;
    // kick light on the moving sand only: the antinodes flash their grains
    rgb = rgb + u.accents[2] * (sand * (1.0 - still) * kick * 0.5);
    // the settled sand glows along the true nodal line
    rgb = rgb + u.accents[2] * (still * still * 0.25);

    return vec4<f32>(rgb * u.fade, u.fade);
}
