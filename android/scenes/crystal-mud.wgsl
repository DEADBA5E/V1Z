// native/crystal-mud: a dried mud flat, the pattern a shrinking sheet of
// clay cracks into when water leaves it — the same mathematics as the
// Voronoi diagram, and the same cracks as basalt, read small. Each plate is
// a little dome of curled clay; between plates the crack is a deep V that
// swallows the light.
//
// The plates drift and settle on orbits that never repeat; the cracks
// breathe with the bass (a dry flat splits further when it is stressed);
// the kick lifts the plates' lit rims.

fn hash2(p: vec2<i32>) -> vec2<f32> {
    var q = vec2<u32>(bitcast<u32>(p.x), bitcast<u32>(p.y));
    q = q * vec2<u32>(1664525u, 1013904223u) + vec2<u32>(1013904223u, 1664525u);
    q = q ^ (q >> vec2<u32>(16u));
    q = q * vec2<u32>(1664525u, 1013904223u);
    return vec2<f32>(q) * (1.0 / 4294967296.0);
}

// One site's slow wander: irrational frequencies, so the flat never repeats.
fn site(cell: vec2<i32>, t: f32) -> vec2<f32> {
    let h = hash2(cell);
    let a = t * (0.0161 + 0.012 * h.x) + h.y * 6.2832;
    let b = t * (0.0227 - 0.010 * h.y) + h.x * 6.2832;
    return vec2<f32>(f32(cell.x), f32(cell.y)) + vec2<f32>(0.5)
        + 0.33 * vec2<f32>(sin(a) + 0.3 * sin(b * 1.377), cos(b) + 0.3 * cos(a * 0.721));
}

// F1, F2-F1, and the plate's hash at p.
fn mud(p: vec2<f32>) -> vec4<f32> {
    let base = vec2<i32>(floor(p));
    var f1: f32 = 8.0;
    var f2: f32 = 8.0;
    var id: vec2<f32> = vec2<f32>(0.0);
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let c = base + vec2<i32>(dx, dy);
            let s = site(c, u.time);
            let d = length(p - s);
            if (d < f1) {
                f2 = f1;
                f1 = d;
                id = hash2(c);
            } else if (d < f2) {
                f2 = d;
            }
        }
    }
    return vec4<f32>(f1, f2 - f1, id.x, id.y);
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

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p = p + vec2<f32>(u.time * 0.0041, u.time * 0.0073);
    p = p * 6.0;

    let v = mud(p);
    let f1 = v.x;
    let to_crack = v.y;
    let ha = v.z;
    let hb = v.w;

    // The bass opens the cracks wider.
    let gap = 0.13 * (1.0 + 0.5 * u.bass);
    let inside = smoothstep(gap * 0.7, gap, to_crack);

    // A plate is a curled dome: highest in its middle, dipping into the
    // crack. Height gives the light; each plate leans its own way.
    let h = sqrt(clamp(to_crack / (gap * 2.6), 0.0, 1.0));
    let lean = (ha - 0.5) * 0.16 * p.x + (hb - 0.5) * 0.16 * p.y;
    let lit = clamp(0.06 + 0.92 * h + lean, 0.0, 1.05);

    // clay, tinted through the palette by the plate's hash
    var rgb = gradient(ha * 3.7 + 0.31) * lit;
    // sun-bleached middle
    rgb = rgb + u.accents[2] * (0.12 * h * h);

    // the crack: a V of darkness with a thin lit lip where the plate curls
    rgb = rgb * (1.0 - 0.92 * (1.0 - inside));
    let lip = smoothstep(gap, gap * 1.12, to_crack) * (1.0 - smoothstep(gap * 1.12, gap * 1.7, to_crack));
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb + u.accents[1] * (lip * (0.20 + 0.35 * kick));

    // a whisper of silt settling in the deepest cracks, moved by the mids
    let dust = (1.0 - inside) * (1.0 - inside) * (0.5 + 0.5 * sin(f1 * 21.0 + u.time * (0.5 + u.mid)));
    rgb = rgb + u.accents[0] * (0.04 * dust);

    rgb = rgb * (0.80 + 0.26 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
