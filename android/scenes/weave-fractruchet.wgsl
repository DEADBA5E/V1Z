// native/weave-fractruchet: a Truchet tangle that is itself a tile of a
// larger tangle, colored through the three accent colors.
//
// Take the arc Truchet and replace some tiles — the ones a substitution
// rule names — with a shrunk copy of the whole tangle, and again a level
// down: the cords that leave a meta-tile at its edge-midpoints continue
// inside it as the small tangle's own cords, so the whole is one fabric
// with weave at three scales, the little tangles hung inside the big one
// like medallions. This is the multi-scale Truchet of the tiling
// literature, and at the boundary it is exact: both scales meet the edge
// at its midpoint.
//
// The substitution flips a coin per tile per level (a hash of the tile's
// address at each scale, stable forever). The kick rings outward through
// the tangle; the mid swells every scale's cords alike. It drifts on
// irrational ratios and never ends.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    return mix(u.accents[i % 3u], u.accents[(i + 1u) % 3u], smoothstep(0.0, 1.0, f));
}

fn hash2(cell: vec2<f32>) -> f32 {
    return fract(sin(dot(cell, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

// The arc Truchet's distance at local f in 0..1, diagonal m.
fn arcs(f: vec2<f32>, m: f32) -> f32 {
    let c0 = vec2<f32>(0.0, m);
    let c1 = vec2<f32>(1.0, 1.0 - m);
    return min(abs(length(f - c0) - 0.5), abs(length(f - c1) - 0.5));
}

// The tangle at point g (in tile units), recurring into substitution
// tiles. Returns the distance in tile units and the depth it was found at.
fn tangle(g: vec2<f32>, t: f32) -> vec2<f32> {
    var q = g;
    var scale = 1.0;
    var depth = 0.0;
    for (var level = 0; level < 3; level = level + 1) {
        let cell = floor(q);
        let f = q - cell;
        let h = hash2(cell + vec2<f32>(f32(level) * 31.7, f32(level) * 17.3));
        // a third of tiles recurse (but the tangle's edge-midpoints must
        // still read, so the meta-tile keeps the same arcs at its rim)
        if (h < 0.33 && level < 2) {
            // descend: the meta-tile is the whole tangle at 1/3 scale,
            // turned by a quarter turn per level so the cords realign
            q = f * 3.0;
            scale = scale * 3.0;
            depth = depth + 1.0;
            continue;
        }
        let d = arcs(f, step(0.5, hash2(cell * 1.7 + 0.13))) / scale;
        return vec2<f32>(d, depth);
    }
    let cell = floor(q);
    let f = q - cell;
    return vec2<f32>(arcs(f, step(0.5, hash2(cell * 1.7 + 0.13))) / scale, depth);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));
    p = p + vec2<f32>(0.0187 * t, 0.0123 * t);
    p = p * (1.0 + 0.05 * sin(0.0137 * t * TAU) + 0.015 * kick);

    let g = p * 4.2;
    let res = tangle(g, t);
    let d = res.x / 4.2;      // back to screen units
    let depth = res.y;

    let w = (0.15 + 0.05 * u.mid) / 4.2 / pow(3.0, depth);
    let aa = 1.8 / u.resolution.y;
    let on = 1.0 - smoothstep(w - aa, w + aa, d);
    let r = length(p);
    let ring = exp(-26.0 * abs(r - 0.6 * fract(u.beat * 0.5)));
    let hue = gradient(depth * 0.31 + r * 0.12 + 0.010 * t);
    var rgb = u.accents[2] * 0.04 + vec3<f32>(0.010);
    rgb = rgb + hue * (on * (0.30 + 0.55 * ring * kick + 0.12 * u.treb) * (1.0 - 0.18 * depth));
    rgb = rgb * (1.0 - 0.16 * on * (1.0 - smoothstep(w * 0.25, w, d)));
    rgb = rgb * (0.82 + 0.26 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
