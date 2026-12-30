// native/bulb-julia4: a slice through a quaternion Julia set that glides,
// colored through the three accent colors.
//
// A quaternion q -> q^2 + c squares in four dimensions: the scalar part
// w and the three imaginary parts (x,y,z) fold into one another, so a
// Julia set with a vector c is a genuinely four-dimensional solid, not a
// rotated plane set. This scene fixes two of the four axes (z, w) and walks
// the other two (x, y): each pixel is q0 = (w, x, y, z) with (z, w) the
// cut plane, drifting slowly on two irrational frequencies. The two-fold
// point symmetry of the square opens and closes into the folded petals of
// the solid. The mid leans on the plane.
//
// Nothing here is a deep point: the cut stays at the size of the set, and
// f32 holds it exactly.

const STEPS: i32 = 40;
// The fixed quaternion parameter, well inside the main component.
const C: vec4<f32> = vec4<f32>(-0.2, 0.6, 0.3, 0.1);

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Smooth escape time of q0 under q -> q^2 + c; STEPS when the orbit stays.
fn quat(q0: vec4<f32>) -> f32 {
    var q: vec4<f32> = q0;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let w = q.x;
        let x = q.y;
        let y = q.z;
        let z = q.w;
        q = vec4<f32>(
            w * w - x * x - y * y - z * z,
            2.0 * w * x,
            2.0 * w * y,
            2.0 * w * z
        ) + C;
        let r2 = dot(q, q);
        if (r2 > 4.0) {
            return f32(n) + 1.0 - log2(0.5 * log2(r2)) / 2.0;
        }
    }
    return f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the slice plane, centre-cropped so it fills the frame at any aspect
    var p: vec2<f32>;
    if (aspect >= 1.0) {
        p = vec2<f32>(in.uv.x, 0.5 + (in.uv.y - 0.5) / aspect);
    } else {
        p = vec2<f32>(0.5 + (in.uv.x - 0.5) * aspect, in.uv.y);
    }
    let q = (p - vec2<f32>(0.5)) * 3.0;
    // the cut plane drifts through the solid on irrational ratios, the mid
    // leaning on it
    let s1 = 0.42 * sin(u.time * 0.0193) + 0.16 * sin(u.time * 0.0117);
    let s2 = 0.34 * sin(u.time * 0.0149) + 0.15 * sin(u.time * 0.0083)
        + 0.1 * (u.mid - 1.0);
    let m = quat(vec4<f32>(s2, q.x, q.y, s1));
    var rgb = gradient(m / 9.0);
    if (m >= f32(STEPS)) {
        // the set itself, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.14;
    }
    // the rim of each band glows
    let edge = 1.0 - abs(fract(m) - 0.5) * 2.0;
    rgb = rgb * (0.6 + 0.5 * edge) + u.accents[2] * (0.18 * edge);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.16 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
