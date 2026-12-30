// native/field-quadrupole: the electric field of a quadrupole — four point
// charges of alternating sign at the corners of a square, so the field has
// four-fold symmetry and a saddle at the middle. Field lines and equipotentials
// are drawn, and the charges breathe in and out with the mids.
//
// With charges +,-,+,- around the square the potential (2D, logarithmic) is
//     phi = ln r1 - ln r2 + ln r3 - ln r4
// and the stream function
//     psi = arg(p-p1) - arg(p-p2) + arg(p-p3) - arg(p-p4).
// Field lines are psi = const, equipotentials phi = const; the four-fold
// symmetry makes the field lines pinwheel around the central saddle.

const TAU: f32 = 6.283185307179586;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn level(t: f32, w: f32) -> f32 {
    let d = 0.5 - abs(fract(t) - 0.5);
    return exp(-d * d / (w * w));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // The whole quadrupole turns slowly, and the square breathes with the mids.
    let ang = u.time * 0.104;
    let ca = cos(ang);
    let sa = sin(ang);
    let r = 0.21 + 0.05 * u.mid;
    // four charges at the corners of the turning square
    let p1 = vec2<f32>(ca * r, sa * r);
    let p2 = vec2<f32>(-sa * r, ca * r);
    let p3 = vec2<f32>(-ca * r, -sa * r);
    let p4 = vec2<f32>(sa * r, -ca * r);

    let d1 = p - p1;
    let d2 = p - p2;
    let d3 = p - p3;
    let d4 = p - p4;
    let r1 = max(length(d1), 1e-4);
    let r2 = max(length(d2), 1e-4);
    let r3 = max(length(d3), 1e-4);
    let r4 = max(length(d4), 1e-4);

    let phi = log(r1) - log(r2) + log(r3) - log(r4);
    let psi = atan2(d1.y, d1.x) - atan2(d2.y, d2.x)
        + atan2(d3.y, d3.x) - atan2(d4.y, d4.x);

    // field lines and equipotentials as orthogonal level sets
    let field = level(psi / TAU * 20.0 + 0.5, 0.016);
    let equip = level(phi / 0.30, 0.024);

    let e = 1.0 / r1 + 1.0 / r2 + 1.0 / r3 + 1.0 / r4;
    let strong = clamp(e * 0.14, 0.0, 1.0);
    let crowd = smoothstep(1.1, 3.0, e * 0.20);

    var rgb = u.accents[0] * 0.05;
    rgb += gradient(psi / TAU * 1.5 + 0.4) * field * (0.4 + 0.8 * strong) * (1.0 - 0.5 * crowd);
    rgb += u.accents[2] * equip * (0.18 + 0.35 * strong) * (1.0 - 0.45 * crowd);

    let c = exp(-dot(d1, d1) * 240.0) + exp(-dot(d2, d2) * 240.0)
        + exp(-dot(d3, d3) * 240.0) + exp(-dot(d4, d4) * 240.0);
    rgb += u.accents[1] * c * 1.4;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.14 * kick);
    rgb = rgb + u.accents[2] * (0.06 * u.treb);

    return vec4<f32>(rgb * u.fade, u.fade);
}
