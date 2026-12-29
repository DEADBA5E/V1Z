// native/crystal-voronoi: a living Voronoi diagram, the physics of how a
// cooling melt parcels itself into cells. Sites drift on irrational orbits
// (no ratio repeats, so the pattern never loops), the cells are tinted
// through the palette's three accents by their hash, and the borders —
// where F2 - F1 vanishes — read as cracks. The kick tightens the cracks
// and pushes them hot; the bass swells the whole pattern; the mids drift
// the light.

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn hash2(p: vec2<i32>) -> vec2<f32> {
    var q = vec2<u32>(bitcast<u32>(p.x), bitcast<u32>(p.y));
    q = q * vec2<u32>(1664525u, 1013904223u) + vec2<u32>(1013904223u, 1664525u);
    q = q ^ (q >> vec2<u32>(16u));
    q = q * vec2<u32>(1664525u, 1013904223u);
    return vec2<f32>(q) * (1.0 / 4294967296.0);
}

fn hash1(p: vec2<i32>) -> f32 {
    let h = hash2(p);
    return h.x * 0.713 + h.y * 0.287;
}

// One site's drift: an orbit whose two frequencies never line up.
fn site(cell: vec2<i32>, t: f32) -> vec2<f32> {
    let h = hash2(cell);
    let a = t * (0.0231 + 0.017 * h.x) + h.y * 6.2832;
    let b = t * (0.0297 - 0.013 * h.y) + h.x * 6.2832;
    return vec2<f32>(f32(cell.x), f32(cell.y)) + vec2<f32>(0.5)
        + 0.36 * vec2<f32>(sin(a) + 0.35 * sin(b * 1.318), cos(b) + 0.35 * cos(a * 0.757));
}

// F1 and F2-F1 of the Voronoi diagram at p, and the winning cell.
fn voronoi(p: vec2<f32>) -> vec4<f32> {
    let base = vec2<i32>(floor(p));
    var f1: f32 = 8.0;
    var f2: f32 = 8.0;
    var id: f32 = 0.0;
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let c = base + vec2<i32>(dx, dy);
            let s = site(c, u.time);
            let d = length(p - s);
            if (d < f1) {
                f2 = f1;
                f1 = d;
                id = hash1(c);
            } else if (d < f2) {
                f2 = d;
            }
        }
    }
    return vec4<f32>(f1, f2 - f1, id, 0.0);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // a slow drift of the whole sheet, on a ratio that never closes
    p = p + vec2<f32>(u.time * 0.0071, u.time * 0.0113);
    // the bass swells the cells a little
    let scale = 6.5 * (1.0 - 0.10 * u.bass);
    p = p * scale;

    let v = voronoi(p);
    let f1 = v.x;
    let edge = v.y;
    let id = v.z;

    // cell body: tinted by its own hash, domed toward its site
    let dome = clamp(1.0 - f1 * f1 * 0.8, 0.0, 1.0);
    var rgb = gradient(id * 2.399 + 0.13) * (0.16 + 0.72 * dome * dome);

    // the crack: a dark seam that the kick opens and heats
    let kick = exp(-6.0 * fract(u.beat));
    let width = 0.045 * (1.0 + 0.9 * kick);
    let seam = 1.0 - smoothstep(0.0, width, edge);
    rgb = rgb * (1.0 - 0.90 * seam);
    // and the seam's lip catches the hot accent when it closes
    let lip = smoothstep(width, width * 1.9, edge) * (1.0 - smoothstep(width * 1.9, width * 3.2, edge));
    rgb = rgb + u.accents[1] * (0.40 * lip * (0.35 + 0.65 * kick));

    // the mids drift a soft light across the sheet
    let light = 0.5 + 0.5 * sin(dot(p, vec2<f32>(0.31, 0.26)) + u.time * (0.35 + 0.4 * u.mid));
    rgb = rgb * (0.74 + 0.34 * light);
    // the treble dusts the domes with a faint sparkle
    rgb = rgb + u.accents[2] * (0.10 * u.treb * dome * dome);
    return vec4<f32>(rgb * u.fade, u.fade);
}
