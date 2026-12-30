// native/ifs-koch: the Koch snowflake as a distance field, colored through
// the three accent colors.
//
// The Koch curve is the attractor of four similitudes that map the unit
// segment to its four third-length pieces (the middle third turned up into a
// peak). A distance to the curve is estimated by inverse-iterating a point
// toward the base segment: each step scale by 3, rotate/translate to the piece
// whose inverse lands nearest the segment, and shrink the accumulated scale by
// 1/3; after LEVELS steps the residual distance times the accumulated scale is
// the distance to the curve. The snowflake is the same curve run along the
// three edges of an equilateral triangle, the nearest of the three. It turns
// slowly on an irrational rate and never repeats.

const LEVELS: i32 = 8;
const C60: f32 = 0.5;
const S60: f32 = 0.8660254037844386;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn rot2(p: vec2<f32>, c: f32, s: f32) -> vec2<f32> {
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}

// Distance from p to the unit segment on the x-axis.
fn seg_dist(p: vec2<f32>) -> f32 {
    return length(vec2<f32>(p.x - clamp(p.x, 0.0, 1.0), p.y));
}

// Distance from p to the Koch curve along the unit segment.
fn koch_dist(p: vec2<f32>) -> f32 {
    var q = p;
    var s = 1.0;
    var best = s * seg_dist(q);
    for (var i: i32 = 0; i < LEVELS; i = i + 1) {
        let c1 = 3.0 * q;
        let c2 = 3.0 * rot2(q - vec2<f32>(1.0 / 3.0, 0.0), C60, -S60);
        let c3 = 3.0 * rot2(q - vec2<f32>(2.0 / 3.0, 0.0), C60, S60);
        let c4 = 3.0 * q - vec2<f32>(2.0, 0.0);
        let d1 = seg_dist(c1);
        let d2 = seg_dist(c2);
        let d3 = seg_dist(c3);
        let d4 = seg_dist(c4);
        let sc = s * (1.0 / 3.0);
        best = min(best, sc * d1);
        best = min(best, sc * d2);
        best = min(best, sc * d3);
        best = min(best, sc * d4);
        if (d2 < d1 && d2 < d3 && d2 < d4) {
            q = c2;
        } else if (d3 < d1 && d3 < d4) {
            q = c3;
        } else if (d4 < d1) {
            q = c4;
        } else {
            q = c1;
        }
        s = sc;
    }
    return best;
}

// Distance to the Koch curve along one edge of the snowflake.
fn edge_koch(p: vec2<f32>, a: vec2<f32>, u: vec2<f32>, n: vec2<f32>, l: f32) -> f32 {
    let q = p - a;
    let local = vec2<f32>(dot(q, u), dot(q, n)) / l;
    return l * koch_dist(local);
}

// Distance to the snowflake boundary (nearest of its three Koch edges).
fn snowflake(p: vec2<f32>) -> f32 {
    let l = 1.7320508075688772;
    let d0 = edge_koch(p, vec2<f32>(-0.8660254, -0.5), vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), l);
    let d1 = edge_koch(p, vec2<f32>(0.8660254, -0.5), vec2<f32>(-0.5, 0.8660254), vec2<f32>(-0.8660254, -0.5), l);
    let d2 = edge_koch(p, vec2<f32>(0.0, 1.0), vec2<f32>(-0.5, -0.8660254), vec2<f32>(0.8660254, -0.5), l);
    return min(min(d0, d1), d2);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));
    // the snowflake turns slowly, forever, on an irrational rate
    let rot = t * 0.11;
    let c = cos(rot);
    let s = sin(rot);
    let p0 = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.4, 2.4 / aspect);
    let p = rot2(p0, c, s);

    let d = snowflake(p);
    // the boundary glows, a soft halo around it; the bass widens it
    let w = 0.014 + 0.014 * u.bass;
    let line = exp(-d / w);
    let aura = exp(-d / (w * 6.0));
    // dark field, tinted by the cool accent
    var rgb = u.accents[0] * 0.04;
    // a slow walk of the accents along the distance gives the glow color, the
    // mids turning it
    rgb = rgb + gradient(0.35 + d * 4.0 + t * 0.03 + 0.7 * u.mid) * aura * 0.55;
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * line * 0.30;
    // the kick brightens the whole flake
    rgb = rgb * (0.82 + 0.35 * kick);
    // the treble shimmers the boundary
    rgb = rgb + u.accents[2] * (0.10 * line * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
