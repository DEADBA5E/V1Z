// native/crystal-honeycomb: a honeycomb, the wax cells bees raise — hexagons
// again because that is the shape that tiles the plane with the least wax,
// but here each cell is a deep well, its walls lit on the side the light
// finds, its floor pooled with honey that glows from inside. The cells lean
// up a little (they are built tilted, so the honey does not run), and the
// comb drifts on irrational ratios so it never repeats.
//
// The bass is the hive's hum: the wells' honey swells with it. The kick
// brightens the wax walls' lit rims; the treble glints the honey's skin.

const SQ3: f32 = 1.7320508;

fn hash2(p: vec2<i32>) -> vec2<f32> {
    var q = vec2<u32>(bitcast<u32>(p.x), bitcast<u32>(p.y));
    q = q * vec2<u32>(1664525u, 1013904223u) + vec2<u32>(1013904223u, 1664525u);
    q = q ^ (q >> vec2<u32>(16u));
    q = q * vec2<u32>(1664525u, 1013904223u);
    return vec2<f32>(q) * (1.0 / 4294967296.0);
}

// The hexagonal cell grid: distance to the cell's wall and its id.
fn comb(p: vec2<f32>) -> vec3<f32> {
    let row_f = floor(p.y / SQ3 - 0.5);
    var f1: f32 = 8.0;
    var f2: f32 = 8.0;
    var id: vec2<i32> = vec2<i32>(0);
    for (var j = 0; j <= 2; j = j + 1) {
        let row = i32(row_f) + j;
        let off = 0.5 * f32(row & 1);
        let col = i32(floor(p.x - off));
        for (var i = 0; i <= 1; i = i + 1) {
            let cell = vec2<i32>(col + i, row);
            let c = vec2<f32>(f32(cell.x) + off, SQ3 * (f32(cell.y) + 0.5));
            let d = length(p - c);
            if (d < f1) {
                f2 = f1;
                f1 = d;
                id = cell;
            } else if (d < f2) {
                f2 = d;
            }
        }
    }
    return vec3<f32>(f1, f2 - f1, hash2(id).x);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p = p + vec2<f32>(u.time * 0.0027, u.time * 0.0049);
    // the cells lean up a touch, as the bees build them
    p = p + vec2<f32>(0.0, p.x * 0.06);
    p = p * 8.5;

    let c = comb(p);
    let f1 = c.x;
    let to_wall = c.y;
    let id = c.z;

    // the well: depth runs from the wall (to_wall ~ 0) to the cell's middle
    let depth = 1.0 - smoothstep(0.0, 0.42, to_wall);

    // the wax walls: lit from one side, the comb's own cool dark
    let lamp = 0.5 + 0.5 * sin(u.time * 0.053);
    let kick = exp(-6.0 * fract(u.beat));
    var wax = u.accents[1] * (0.16 + 0.14 * lamp)
        + u.accents[0] * (0.06 + 0.08 * lamp);
    // the wall's rim catches the light
    let rim = 1.0 - smoothstep(0.0, 0.06, to_wall);
    wax = wax + u.accents[2] * (rim * (0.22 + 0.30 * kick));

    // the honey pooled in the well: a golden glow from inside, swelled by the bass
    let pool = depth * depth;
    var honey = u.accents[2] * (0.30 + 0.55 * u.bass * (0.5 + 0.5 * id))
        + u.accents[0] * (0.22 * pool)
        + u.accents[1] * (0.10 * pool);
    // the honey's skin glints
    let skin = smoothstep(0.35, 0.42, f1);
    honey = honey + u.accents[2] * (0.30 * u.treb * skin * pool);
    // some cells are capped: dark wax over the pool
    let capped = step(0.68, id);
    honey = mix(honey, u.accents[1] * (0.10 + 0.08 * pool), capped);

    var rgb = mix(wax, honey, depth);
    // the cell's shadowed side
    rgb = rgb * (0.82 + 0.28 * lamp + 0.16 * pool);
    rgb = rgb * (0.92 + 0.18 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
