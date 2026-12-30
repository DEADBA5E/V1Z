// native/klein-jewel: the Apollonian gasket on the Riemann sphere — the
// whole limit-set world of klein-gasket carried on one rotating pearl, lit
// and turning slowly, colored through the three accent colors.
//
// Stereographic projection identifies the sphere with the plane, and the
// gasket — the limit set of the inversions in four mutually tangent
// circles — lives on the sphere through it. The fold is the same group
// fold: while a point lies inside one of the four circles it is inverted
// out through that circle's boundary; the fold count is the depth in the
// packing, and the folded point's distance to the circles gives the rims.
// The sphere turns on two incommensurate periods; a key light and a rim
// light model it; the kick lifts the rim light; the mids drift the colors.

const TAU: f32 = 6.283185307179586;
const STEPS: i32 = 28;
// the four mutually tangent circles of the gasket
const C: array<vec2<f32>, 4> = array<vec2<f32>, 4>(
    vec2<f32>(0.0, 1.1547005384),
    vec2<f32>(-1.0, -0.5773502692),
    vec2<f32>(1.0, -0.5773502692),
    vec2<f32>(0.0, 0.0),
);
const R: array<f32, 4> = array<f32, 4>(1.0, 1.0, 1.0, 0.1547005384);

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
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

struct Fold {
    depth: f32,
    de: f32,
    inside: bool,
}

fn gasket(z0: vec2<f32>) -> Fold {
    var w = z0;
    var logscale = 0.0;
    var depth = 0.0;
    var escaped = false;
    for (var n = 0; n < STEPS; n = n + 1) {
        var ci = -1;
        var cc = vec2<f32>(0.0);
        var rr = 1.0;
        for (var i = 0; i < 4; i = i + 1) {
            let dz = w - C[i];
            if (dot(dz, dz) < R[i] * R[i]) {
                ci = i;
                cc = C[i];
                rr = R[i];
                break;
            }
        }
        if (ci < 0) {
            escaped = true;
            depth = f32(n);
            break;
        }
        let dz = w - cc;
        let m = dot(dz, dz);
        w = cc + (rr * rr / m) * dz;
        logscale = logscale + log(rr * rr / m);
        depth = f32(n) + 1.0 - sqrt(m) / rr;
    }
    var f: Fold;
    f.depth = depth;
    f.inside = !escaped;
    var de = 1e9;
    for (var i = 0; i < 4; i = i + 1) {
        de = min(de, abs(length(w - C[i]) - R[i]));
    }
    f.de = de * exp(-logscale);
    return f;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.3, 2.3 / aspect);
    let px = 2.3 / min(u.resolution.x, u.resolution.y);
    let r2 = dot(p, p);

    var rgb = u.accents[0] * (0.05 + 0.08 * exp(-r2));
    if (r2 < 1.0) {
        // the sphere's surface point, turned slowly on two periods
        var s = vec3<f32>(p.x, p.y, sqrt(max(1.0 - r2, 0.0)));
        let a1 = TAU * u.time / 31.0;
        let a2 = TAU * u.time / 47.0 + 1.0;
        s = vec3<f32>(s.x * cos(a1) + s.z * sin(a1), s.y, -s.x * sin(a1) + s.z * cos(a1));
        s = vec3<f32>(s.x, s.y * cos(a2) - s.z * sin(a2), s.y * sin(a2) + s.z * cos(a2));
        // stereographic projection from the north pole
        let zeta = vec2<f32>(s.x, s.y) / max(1.0 - s.z, 0.02);
        let f = gasket(zeta);
        // the gasket as enamel on the sphere
        var en = gradient(f.depth / 6.0 + 0.05 * u.mid);
        if (f.inside) {
            en = u.accents[0] * 0.18;
        } else {
            let rim = exp(-1.2 * f.de / max(px * 4.0, 1e-12));
            en = en * (0.5 + 0.75 * rim) + u.accents[2] * (0.6 * rim);
        }
        // lighting: a key light slowly circling, and a rim light
        let key = normalize(vec3<f32>(cos(TAU * u.time / 67.0), 0.6, sin(TAU * u.time / 67.0)));
        let dif = max(dot(s, key), 0.0);
        let kick = exp(-6.0 * fract(u.beat));
        let rimlight = pow(clamp(1.0 - abs(s.z), 0.0, 1.0), 2.5) * (0.4 + 0.6 * kick);
        rgb = en * (0.45 + 0.75 * dif) + u.accents[2] * (0.6 * rimlight);
    }
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
