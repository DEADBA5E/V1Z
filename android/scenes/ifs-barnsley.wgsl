// native/ifs-barnsley: the Barnsley fern as a distance field, colored through
// the three accent colors.
//
// The fern is the attractor of Barnsley's four affine maps; the three frond
// maps (the stem, the leaflet maps) are inverted and inverse-iterated toward
// the base stem, choosing at each step the inverse that lands nearest the
// stem and shrinking the accumulated scale by that map's contraction. The
// residual distance times the accumulated scale is the distance to the fern.
// The bass sways the fronds like a wind and opens the glow, the kick
// brightens it, and the treble shimmers the leaflets. It never repeats.

const LEVELS: i32 = 24;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn aff2(m00: f32, m01: f32, m10: f32, m11: f32, v: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(m00 * v.x + m01 * v.y, m10 * v.x + m11 * v.y);
}

// Distance from q to the base stem: the vertical segment x = 0, y in [0, 1.6].
fn stem_dist(q: vec2<f32>) -> f32 {
    let yc = clamp(q.y, 0.0, 1.6);
    return length(vec2<f32>(q.x, q.y - yc));
}

// Distance from p to the fern.
fn fern_dist(p: vec2<f32>) -> f32 {
    var q = p;
    var s = 1.0;
    var best = s * stem_dist(q);
    for (var i: i32 = 0; i < LEVELS; i = i + 1) {
        let c2 = aff2(1.1738710, -0.05524099, 0.05524099, 1.1738710, q - vec2<f32>(0.0, 1.6));
        let c3 = aff2(2.1194605, 2.5048170, -2.2157996, 1.9267823, q - vec2<f32>(0.0, 1.6));
        let c4 = aff2(-2.2058824, 2.5735294, 2.3897059, 1.3786765, q - vec2<f32>(0.0, 0.44));
        let d2 = stem_dist(c2);
        let d3 = stem_dist(c3);
        let d4 = stem_dist(c4);
        best = min(best, s * 0.85094066 * d2);
        best = min(best, s * 0.32218007 * d3);
        best = min(best, s * 0.32984845 * d4);
        if (d3 < d2 && d3 < d4) {
            q = c3;
            s = s * 0.32218007;
        } else if (d4 < d2) {
            q = c4;
            s = s * 0.32984845;
        } else {
            q = c2;
            s = s * 0.85094066;
        }
    }
    return best;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));
    // the fern in its own coordinates, swayed by the bass like a wind
    var q = vec2<f32>((in.uv.x - 0.5) * 4.0 * aspect, (1.0 - in.uv.y) * 10.0);
    q.x = q.x + 0.14 * u.bass * sin(q.y * 0.31 + t * 1.3);

    let d = fern_dist(q);
    // the fronds glow; the bass opens the glow
    let w = 0.05 + 0.06 * u.bass;
    let line = exp(-d / w);
    let aura = exp(-d / (w * 5.0));
    // the trunk itself, a clean vertical line the fronds hang from
    let trunk = exp(-abs(q.x) / 0.04) * exp(-q.y * 0.04);
    // dark field, tinted by the cool accent
    var rgb = u.accents[0] * 0.06;
    rgb = rgb + gradient(0.12 + d * 1.2 + t * 0.015 + 0.8 * u.mid) * aura * 0.60;
    rgb = rgb + gradient(0.12 + q.y * 0.05 + 0.8 * u.mid) * trunk * 0.40;
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * line * 0.40;
    // the kick brightens the whole fern
    rgb = rgb * (0.82 + 0.38 * kick);
    // the treble shimmers the leaflets
    rgb = rgb + u.accents[2] * (0.20 * line * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
