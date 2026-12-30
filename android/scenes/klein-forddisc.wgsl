// native/klein-forddisc: the Farey circle packing of the unit disc — Ford
// circles mapped from the upper half-plane by the Cayley transform, one
// circle tangent to the boundary at every rational point, radius
// 1/(p^2+q^2+1) at the image of p/q — flowing forever under a hyperbolic
// boost of the disc, colored through the three accent colors.
//
// A pixel z of the disc is mapped to the upper half-plane by the inverse
// Cayley transform w = i(1+z)/(1-z); there the Ford circle at p/q has
// centre (p/q, 1/(2q^2)) and radius 1/(2q^2), and the nearest one is found
// by walking the Stern-Brocot tree toward Re(w): the Farey interval holding
// x narrows by mediants until the point stands inside a bounding circle
// ((x-p/q)^2 + y^2 <= y/q^2) or the walk outruns the pixel size. Outside
// the disc the mirror packing shows: the lower half-plane's own circles.
//
// The flow is a Mobius isometry of the disc — a boost on a slow beat, with
// a still slower turn, the periods incommensurate — so the packing streams
// past forever and never repeats. The kick lights the rims; the mids drift
// the color cycle; the treble sparkles on the smallest pearls.

const TAU: f32 = 6.283185307179586;
const STEPS: i32 = 30;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

fn cdiv(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    let m = dot(b, b);
    return vec2<f32>(a.x * b.x + a.y * b.y, a.y * b.x - a.x * b.y) / m;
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

struct Ford {
    de: f32,    // signed distance to the circle's curve, disc units
    rad: f32,   // the circle's radius, disc units
    q: f32,     // its denominator
    inside: bool,
}

// The nearest Ford circle to half-plane point (x, y), walked on the
// Stern-Brocot tree, distances returned in disc units (conf = |dw/dz|).
fn ford(x0: f32, y0: f32, conf: f32) -> Ford {
    let x = fract(x0);
    let y = y0;
    // the Farey interval [a/b, c/d] holding x
    var a = 0.0;
    var b = 1.0;
    var c = 1.0;
    var d = 1.0;
    var hit = false;
    var pq = vec2<f32>(0.0, 1.0);
    for (var n = 0; n < STEPS; n = n + 1) {
        // inside a bounding circle? (x - p/q)^2 + y^2 <= y / q^2
        let dl = x - a / b;
        let dr = x - c / d;
        if (dl * dl + y * y <= y / (b * b)) {
            pq = vec2<f32>(a, b);
            hit = true;
            break;
        }
        if (dr * dr + y * y <= y / (d * d)) {
            pq = vec2<f32>(c, d);
            hit = true;
            break;
        }
        let mn = a + c;
        let md = b + d;
        if (x < mn / md) {
            c = mn;
            d = md;
        } else {
            a = mn;
            b = md;
        }
    }
    if (!hit) {
        pq = vec2<f32>(a, b);
    }
    // the circle in the half-plane; distance to its curve
    let u = pq.x / pq.y;
    let r = 0.5 / (pq.y * pq.y);
    let dc = sqrt((x - u) * (x - u) + (y - r) * (y - r));
    var f: Ford;
    f.de = (dc - r) / conf;
    // the same circle in the disc: exact radius 1/(p^2+q^2+1)
    f.rad = 1.0 / (pq.x * pq.x + pq.y * pq.y + 1.0);
    f.q = pq.y;
    f.inside = hit;
    return f;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.35, 2.35 / aspect);
    let px = 2.35 / min(u.resolution.x, u.resolution.y);
    // the flow: a slow turn and a boost on incommensurate periods
    let turn = TAU * u.time / 97.0;
    var z = mul(p, vec2<f32>(cos(turn), sin(turn)));
    let b = 0.55 * sin(TAU * u.time / 53.0) + 0.2 * sin(TAU * u.time / 13.7 + 2.0);
    z = cdiv(z - vec2<f32>(b, 0.0), vec2<f32>(1.0, 0.0) - b * z);
    // into the half-plane: w = i(1+z)/(1-z); the mirror image outside
    let one = vec2<f32>(1.0, 0.0);
    var w = cdiv(mul(vec2<f32>(0.0, 1.0), one + z), one - z);
    w.y = abs(w.y);
    let conf = 2.0 / dot(one - z, one - z);
    let f = ford(w.x, w.y, conf);

    // color by the circle's place in the packing: q cycles the accents
    var rgb = gradient(log(f.q) / 2.2 + 0.08 * u.mid);
    let rim = exp(-2.5 * abs(f.de) / max(px, 1e-12));
    let core = 1.0 - smoothstep(-0.7 * f.rad, 0.0, f.de);
    if (f.inside) {
        // pearl body: a bright rim, a darker heart
        rgb = rgb * (0.3 + 0.3 * core) + u.accents[2] * (0.55 * rim);
    } else {
        // the sea between the pearls: dark, the nearest rims glowing
        rgb = rgb * (0.12 + 0.2 * clamp(f.de / (6.0 * px), 0.0, 1.0));
        rgb = rgb + u.accents[2] * (0.5 * rim) + u.accents[0] * (0.1 * rim);
    }
    // pearls finer than a couple of pixels dissolve into the boundary glow
    let sizefade = clamp(f.rad / (2.5 * px), 0.0, 1.0);
    let horizon = mix(u.accents[0] * 0.16, u.accents[2] * 0.10, 0.5 + 0.5 * sin(atan2(z.y, z.x) * 3.0));
    rgb = mix(horizon, rgb, sizefade);
    // vignette: the far outside falls away
    rgb = rgb * (1.0 - 0.35 * smoothstep(1.6, 2.4, length(p)));
    // a kick on the beat lights the rims and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.22 * kick * rim);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
