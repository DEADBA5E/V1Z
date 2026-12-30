// native/fourd-hopf: the Hopf fibration of the 3-sphere seen stereographically
// as nested tori, each wrapped in a family of circles (the fibers).
//
// The 3-sphere is fibred by great circles: each point (a, b) in C^2 with
// |a|^2 + |b|^2 = 1 lies on the circle (a e^{it}, b e^{it}), and the circles
// are laid out on nested tori T_a = { |a| = cos a, |b| = sin a }. The
// stereographic projection turns this into a foliation of R^3 by nested tori
// of revolution, each swept by a family of circles. Here five such tori are
// drawn — distance to the nearest is the chord
//     sqrt( (|a| - cos a)^2 + (|b| - sin a)^2 ),
// and the fibers are the lines of constant (arg a - arg b), a family of
// circles on each torus; times the conformal scale (1 + |P|^2)/2 it is the
// true distance in R^3, so the ray is marched by it.
//
// The music: the bass swells the tori, the mids slide the fibers around their
// torus, the kick brightens the circles.

const TAU: f32 = 6.283185307179586;

// A smooth color cycling through the three accents.
fn grad(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The inverse stereographic projection R^3 -> S^3.
fn lift(p: vec3<f32>) -> vec4<f32> {
    let r2 = dot(p, p);
    let d = 1.0 / (1.0 + r2);
    return vec4<f32>(2.0 * p * d, (r2 - 1.0) * d);
}

// 1 on the lattice lines of period n in [0,1], 0 between.
fn gridline(x: f32, n: f32) -> f32 {
    let f = fract(x * n);
    let d = min(f, 1.0 - f);
    return 1.0 - smoothstep(0.0, 0.04, d);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let scale = 0.95 * (1.0 + 0.06 * (u.bass - 0.5));
    let px = (in.uv.x - 0.5) * 2.0 * aspect * scale;
    let py = (in.uv.y - 0.5) * 2.0 * scale;
    let a1 = TAU * fract(u.time * 0.0241);
    let a2 = TAU * fract(u.time * 0.0367);
    let c1 = cos(a1); let s1 = sin(a1);
    let c2 = cos(a2); let s2 = sin(a2);

    let px_per_unit = u.resolution.y / (2.0 * scale);
    var t = -2.6;
    var surf = 0.0;
    var fib = 0.0;
    var hue = 0.0;
    for (var i = 0; i < 48; i = i + 1) {
        let p = vec3<f32>(px, py, t);
        var s = lift(p);
        s = vec4<f32>(c1 * s.x - s1 * s.w, s.y, s.z, s1 * s.x + c1 * s.w);
        s = vec4<f32>(s.x, c2 * s.y - s2 * s.w, s.z, s2 * s.y + c2 * s.w);
        let la = length(vec2<f32>(s.x, s.y));
        let lb = length(vec2<f32>(s.z, s.w));
        // distance to the nearest of five nested tori
        var d4 = length(vec2<f32>(la - 0.9659258263, lb - 0.2588190451));
        d4 = min(d4, length(vec2<f32>(la - 0.8660254038, lb - 0.5)));
        d4 = min(d4, length(vec2<f32>(la - 0.7071067812, lb - 0.7071067812)));
        d4 = min(d4, length(vec2<f32>(la - 0.5, lb - 0.8660254038)));
        d4 = min(d4, length(vec2<f32>(la - 0.2588190451, lb - 0.9659258263)));
        let r2 = dot(p, p);
        let conf = (1.0 + r2) * 0.5;
        let pxd = d4 * conf * px_per_unit;
        let g = exp(-pxd * pxd / 12.0);
        let th = atan2(s.y, s.x) / TAU;
        let ph = atan2(s.w, s.z) / TAU;
        // the fibers: circles of constant arg a - arg b
        let fl = gridline(th - ph + u.mid * 0.3, 14.0);
        if (g > surf) {
            surf = g;
            hue = th * 0.5 + ph * 0.3 + u.time * 0.003;
        }
        fib = max(fib, g * fl);
        t = t + max(d4 * 0.5, 0.005);
        if (t > 2.6) { break; }
    }

    var rgb = u.accents[0] * 0.05;
    rgb = rgb + grad(hue) * (0.28 * surf);
    rgb = rgb + u.accents[1] * (0.75 * fib);
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.8 + 0.3 * kick);
    rgb = rgb + u.accents[2] * (0.1 * u.treb * fib);
    return vec4<f32>(rgb * u.fade, u.fade);
}
