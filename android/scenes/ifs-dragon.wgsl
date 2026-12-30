// native/ifs-dragon: the Heighway dragon as a distance field, colored through
// the three accent colors.
//
// The dragon is the attractor of two similitudes:
//   w1(z) = (1+i)/2 z,   w2(z) = (1-i)/2 z + (1+i)/2
// the curve traced by folding a strip of paper in half again and again and
// opening every crease to a right angle. A distance to the curve is estimated
// by inverse-iterating toward the base segment: scale by sqrt(2), rotate by
// the opposite of each map's turn, choose the inverse that lands nearest the
// segment, and shrink the accumulated scale by 1/sqrt(2) each step. The curve
// turns slowly on an irrational rate and never repeats.

const LEVELS: i32 = 16;
const SQRT2: f32 = 1.4142135623730951;
const INV_SQRT2: f32 = 0.7071067811865476;
const C45: f32 = 0.7071067811865476;
const S45: f32 = 0.7071067811865476;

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

// Distance from p to the dragon curve.
fn dragon_dist(p: vec2<f32>) -> f32 {
    var q = p;
    var s = 1.0;
    var best = s * seg_dist(q);
    for (var i: i32 = 0; i < LEVELS; i = i + 1) {
        let c1 = SQRT2 * rot2(q, C45, -S45);
        let c2 = SQRT2 * rot2(q - vec2<f32>(0.5, 0.5), C45, S45);
        let d1 = seg_dist(c1);
        let d2 = seg_dist(c2);
        let sc = s * INV_SQRT2;
        best = min(best, sc * d1);
        best = min(best, sc * d2);
        if (d1 < d2) {
            q = c1;
        } else {
            q = c2;
        }
        s = sc;
    }
    return best;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));
    // the dragon turns slowly, forever, on an irrational rate
    let rot = t * 0.07;
    let c = cos(rot);
    let s = sin(rot);
    let p0 = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.3, 2.3 / aspect);
    let p = rot2(p0, c, s) + vec2<f32>(0.5, 0.0);

    let d = dragon_dist(p);
    // the boundary glows; the bass widens it
    let w = 0.022 + 0.030 * u.bass;
    let line = exp(-d / w);
    let aura = exp(-d / (w * 8.0));
    // dark field, tinted by the cool accent
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + gradient(0.6 + d * 10.0 + t * 0.02 + 0.7 * u.mid) * aura * 0.50;
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * line * 0.28;
    // the kick brightens the curve
    rgb = rgb * (0.80 + 0.38 * kick);
    // the treble shimmers the boundary
    rgb = rgb + u.accents[2] * (0.10 * line * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
