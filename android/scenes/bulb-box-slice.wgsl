// native/bulb-box-slice: a flat cut through the Mandelbox that glides,
// colored through the three accent colors.
//
// The Mandelbox is the set of c in R^3 for which the orbit of 0 under
// z -> boxfold(z)*2 + c stays bounded, boxfold reflecting each coordinate
// into [-1,1] and the sphere fold pushing the middle out and the rim in.
// This scene is a flat cut through it: each pixel is c = (x, y, w) with w
// the cut plane, and the plane drifts slowly through the box on two
// irrational frequencies. At w = 0 the cut is the box's four-fold cross of
// square holes; as the plane slides the cross folds open and shut into
// lattices of boxes. The mid leans on the plane.
//
// Nothing here is a deep point: the cut stays at the size of the box, and
// f32 holds it exactly.

const STEPS: i32 = 24;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The box fold: reflect each coordinate into [-1,1].
fn boxfold(p: vec3<f32>) -> vec3<f32> {
    return clamp(p, vec3<f32>(-1.0), vec3<f32>(1.0)) * 2.0 - p;
}

// Smooth escape time of c under the Mandelbox map; STEPS when it stays.
fn mandelbox(c: vec3<f32>) -> f32 {
    var z: vec3<f32> = vec3<f32>(0.0);
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        z = boxfold(z);
        let r2 = dot(z, z);
        if (r2 < 0.25) {
            z = z * 4.0;
        } else if (r2 < 1.0) {
            z = z / r2;
        }
        z = z * 2.0 + c;
        if (dot(z, z) > 16.0) {
            return f32(n) + 1.0 - log2(0.5 * log2(dot(z, z))) / 2.0;
        }
    }
    return f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the box's face, centre-cropped so it fills the frame at any aspect
    var p: vec2<f32>;
    if (aspect >= 1.0) {
        p = vec2<f32>(in.uv.x, 0.5 + (in.uv.y - 0.5) / aspect);
    } else {
        p = vec2<f32>(0.5 + (in.uv.x - 0.5) * aspect, in.uv.y);
    }
    let q = (p - vec2<f32>(0.5)) * 2.0;
    // the cut plane drifts through the box on irrational ratios, the mid
    // leaning on it
    let w = 0.62 * sin(u.time * 0.0243) + 0.21 * sin(u.time * 0.0151)
        + 0.12 * (u.mid - 1.0);
    let m = mandelbox(vec3<f32>(q.x, q.y, w));
    var rgb = gradient(m / 6.0);
    if (m >= f32(STEPS)) {
        // the box itself, dark, tinted by the cool accent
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
