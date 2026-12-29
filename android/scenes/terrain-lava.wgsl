// native/terrain-lava: a cooling lava lake, crusted over and glowing at its cracks.
//
// A lava flow skins over: the surface cools into polygonal plates (a Voronoi
// tessellation, the same cells basalt columns and mud cracks take), and the
// still-molten rock below glows through the gaps between them. The plates are
// near-black with a faint dome of heat rising in each, the cracks run hot, and
// the air above shimmers — a small time-varying warp of the crack lattice, the
// heat haze. The bass opens the cracks and pours more light through, a kick
// surges the whole lake brighter, and the treble makes the glow flicker.

fn hash2(p: vec2<f32>) -> vec2<f32> {
    let p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    let q = p3 + dot(p3, p3.yzx + 33.33);
    return fract(vec2<f32>((q.x + q.y) * q.z, (q.x + q.z) * q.y));
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash2(i).x;
    let b = hash2(i + vec2<f32>(1.0, 0.0)).x;
    let c = hash2(i + vec2<f32>(0.0, 1.0)).x;
    let d = hash2(i + vec2<f32>(1.0, 1.0)).x;
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Voronoi: nearest and second-nearest distance (the crack is their gap), and
// a per-cell id.
fn voronoi(p: vec2<f32>) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    var m1 = 8.0;
    var m2 = 8.0;
    var id = 0.0;
    for (var gy: i32 = -1; gy <= 1; gy = gy + 1) {
        for (var gx: i32 = -1; gx <= 1; gx = gx + 1) {
            let o = hash2(i + vec2<f32>(f32(gx), f32(gy)));
            let r = vec2<f32>(f32(gx), f32(gy)) + o - f;
            let dd = dot(r, r);
            if (dd < m1) {
                m2 = m1;
                m1 = dd;
                id = o.x;
            } else if (dd < m2) {
                m2 = dd;
            }
        }
    }
    return vec3<f32>(sqrt(m1), sqrt(m2), id);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    let p = (uv - 0.5) * vec2<f32>(aspect, 1.0) * 3.2;
    // a slow irrational creep so the plates never come back to where they were
    let drift = vec2<f32>(u.time * 0.008, u.time * 0.019);

    // heat haze: a small time-varying warp of the lattice
    let haze = 0.03 + 0.02 * u.bass;
    let sh = vec2<f32>(
        vnoise(p * 4.0 + vec2<f32>(u.time * 0.7, 0.0)),
        vnoise(p * 4.0 + vec2<f32>(0.0, u.time * 0.9))
    ) - 0.5;
    let v = voronoi(p + drift + sh * haze);

    let crack = v.y - v.x;
    // glow through the cracks: hotter where the gap is narrowest
    let glow = 1.0 - smoothstep(0.0, 0.09, crack);

    // the crust: near-black, a faint heat dome brightening each plate's centre
    let dome = 1.0 - smoothstep(0.0, 0.7, v.x);
    let plate = (u.accents[0] * 0.05 + u.accents[1] * 0.03) * (0.7 + 0.5 * dome);
    // per-plate variation so the crust is not uniform
    let tint = mix(0.85, 1.15, hash2(vec2<f32>(v.z, v.z * 1.7)).y);
    let crust = plate * tint;

    // the molten rock under the cracks: the hot end of the palette
    let hot = mix(u.accents[2], u.accents[0], 0.55);
    // flicker rides the treble
    let flicker = 0.85 + 0.3 * sin(u.time * 7.0 + v.z * 90.0) * (0.5 + u.treb);
    let molten = hot * glow * (0.9 + 0.7 * u.bass) * flicker;

    var rgb = crust + molten;
    // the glow bleeds a little into the plate edges
    rgb += hot * (0.12 * glow * (0.5 + u.bass));

    // a kick surges the whole lake
    let kick = exp(-5.0 * fract(u.beat));
    rgb = rgb * (1.0 + 0.18 * kick) + u.accents[2] * (0.06 * kick);

    let g = pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(g * u.fade, u.fade);
}
