// native/crystal-facet: a cut stone tumbling slowly in the dark — an
// octahedron with its point lopped off, the simplest honest gem: flat
// facets, each catching the light by its own normal, sharp edges between
// them. It turns on two axes at irrational rates, so its attitude never
// repeats; the facets are colored through the palette by their facing; the
// kick lights the stone from inside for a breath; the bass leans the
// tumble; the treble glints the edges.
//
// The stone is raymarched from a closed-form distance (an octahedron is a
// ball in the L1 metric), so it stays crisp at 60 frames a second.

fn rot_y(p: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(c * p.x + s * p.z, p.y, -s * p.x + c * p.z);
}

fn rot_x(p: vec3<f32>, a: f32) -> vec3<f32> {
    let c = cos(a);
    let s = sin(a);
    return vec3<f32>(p.x, c * p.y - s * p.z, s * p.y + c * p.z);
}

// A table-cut octahedron: |x|+|y|+|z| = r, its point cut at h.
fn gem(p: vec3<f32>, r: f32, h: f32) -> f32 {
    let octa = (abs(p.x) + abs(p.y) + abs(p.z) - r) * 0.5773503;
    let table = p.y - h;
    return max(octa, table);
}

fn normal_at(p: vec3<f32>, r: f32, h: f32) -> vec3<f32> {
    let e = 0.0015;
    let gx = gem(p + vec3<f32>(e, 0.0, 0.0), r, h) - gem(p - vec3<f32>(e, 0.0, 0.0), r, h);
    let gy = gem(p + vec3<f32>(0.0, e, 0.0), r, h) - gem(p - vec3<f32>(0.0, e, 0.0), r, h);
    let gz = gem(p + vec3<f32>(0.0, 0.0, e), r, h) - gem(p - vec3<f32>(0.0, 0.0, e), r, h);
    return normalize(vec3<f32>(gx, gy, gz));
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
    let uv = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // the camera looks at the stone; the stone tumbles
    let ro = vec3<f32>(0.0, 0.0, -2.6);
    let rd = normalize(vec3<f32>(uv, 1.8));
    let tumble_y = u.time * 0.231 + 0.15 * u.bass;
    let tumble_x = 0.55 + u.time * 0.117;

    // march
    var t: f32 = 0.4;
    var hit: f32 = -1.0;
    var pos = ro;
    for (var i = 0; i < 64; i = i + 1) {
        pos = ro + rd * t;
        var q = rot_x(rot_y(pos, -tumble_y), -tumble_x);
        let d = gem(q, 0.68, 0.30);
        if (d < 0.0012) {
            hit = t;
            break;
        }
        t = t + d * 0.9;
        if (t > 6.0) {
            break;
        }
    }

    let kick = exp(-6.0 * fract(u.beat));
    // the dark behind: the cool accent, nearly gone
    var rgb = u.accents[0] * (0.030 + 0.028 * exp(-length(uv) * 3.0));
    rgb = rgb + u.accents[2] * (0.010 * u.treb);

    if (hit > 0.0) {
        let q = rot_x(rot_y(pos, -tumble_y), -tumble_x);
        let n = normal_at(q, 0.68, 0.30);
        // which facet, in the stone's own frame: color it through the palette
        let face = fract((n.x + 2.0 * n.y + 3.0 * n.z) * 0.45 + 0.35);
        var stone = gradient(face);
        // lighting in the eye's frame: two lamps, one warm side one cool,
        // each flat across a facet so the facet reads as a plane
        let ne = rot_x(rot_y(n, tumble_y), tumble_x);
        let l1 = max(dot(ne, normalize(vec3<f32>(0.6, 0.5, -0.6))), 0.0);
        let l2 = max(dot(ne, normalize(vec3<f32>(-0.5, -0.3, -0.4))), 0.0);
        stone = stone * (0.16 + 0.78 * l1) + u.accents[0] * (0.30 * l2);
        // a flat specular: the one facet that lines up with the lamp flashes
        // whole, the way a cut stone throws fire
        let hv = normalize(normalize(vec3<f32>(0.6, 0.5, -0.6)) - rd);
        let spec = pow(max(dot(ne, hv), 0.0), 26.0);
        stone = stone + u.accents[2] * (0.6 * spec);
        // a thin rim at the silhouette only, so the stone separates from the dark
        let fres = pow(1.0 - max(dot(-rd, ne), 0.0), 4.0);
        stone = stone + u.accents[1] * (0.16 * fres);
        // the kick: a breath of light from inside the stone
        stone = stone + u.accents[1] * (0.40 * kick * (0.4 + 0.6 * l1));
        rgb = stone;
        // a faint glow just off the silhouette
    } else {
        // halo of the cool accent hugging the stone
        let q = rot_x(rot_y(ro + rd * t, -tumble_y), -tumble_x);
        let d = gem(q, 0.68, 0.30);
        let glow = exp(-max(d, 0.0) * 9.0);
        rgb = rgb + u.accents[0] * (0.16 * glow * (0.5 + 0.5 * kick));
    }

    rgb = rgb * (0.90 + 0.18 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
