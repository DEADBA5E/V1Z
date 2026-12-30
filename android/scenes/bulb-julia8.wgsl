// native/bulb-julia8: a zoom into the boundary of the power-8 Mandelbulb
// Julia set, colored through the three accent colors.
//
// For one fixed c inside the bulb's main component the Julia set is the
// connected, seven-fold folded solid of the z0 that never escape. The
// escape z -> z^8 is so violent that the whole interest of the set is on
// its boundary: the folded filigree where the petals meet the void. This
// scene holds a patch of that boundary, zoomed in so the petals fill the
// frame, and walks the cut plane through the sections on two irrational
// frequencies: the petals open and close, fold into rings, and part to
// show the core. The mid leans on the plane, and a slow sway of the
// look-at on two more keeps it from ever repeating.
//
// Nothing here is a deep point: the patch stays at the size of the set,
// and f32 holds it exactly.

const STEPS: i32 = 40;
// How many steps one turn of the colors takes.
const CYCLE: f32 = 3.0;
// The fixed parameter, well inside the main component: the Julia set is
// connected and full.
const C: vec3<f32> = vec3<f32>(0.3, 0.15, 0.1);

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Smooth escape time of z0 under z -> z^8 + c, the power taken in the
// bulb's spherical coordinates; STEPS when the orbit stays.
fn bulb(z0: vec3<f32>) -> f32 {
    var z: vec3<f32> = z0;
    for (var n: i32 = 0; n < STEPS; n = n + 1) {
        let r2 = dot(z, z);
        if (r2 > 4.0) {
            return f32(n) + 1.0 - log2(0.5 * log2(r2)) / 3.0;
        }
        let r = sqrt(r2);
        let rho = sqrt(z.x * z.x + z.y * z.y);
        let theta = atan2(rho, z.z) * 8.0;
        let phi = atan2(z.y, z.x) * 8.0;
        let r8 = r2 * r2 * r2 * r2;
        z = r8 * vec3<f32>(sin(theta) * cos(phi), sin(theta) * sin(phi), cos(theta)) + C;
    }
    return f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // a patch of the boundary at the top of the flower, zoomed in so the
    // petals fill the frame; a slow sway of the look-at on two irrational
    // ratios keeps it from ever repeating
    let sway = 0.13 * sin(u.time * 0.0137) + 0.08 * sin(u.time * 0.0229);
    let ang = 1.5707963 + sway;
    let cx = cos(ang);
    let cy = sin(ang);
    // centre-crop to a square window, side 0.4 in world space
    var p: vec2<f32>;
    if (aspect >= 1.0) {
        p = vec2<f32>(in.uv.x, 0.5 + (in.uv.y - 0.5) / aspect);
    } else {
        p = vec2<f32>(0.5 + (in.uv.x - 0.5) * aspect, in.uv.y);
    }
    let q = (p - vec2<f32>(0.5)) * 0.4;
    // the cut plane drifts through the sections on irrational ratios, the
    // mid leaning on it
    let w = 0.22 * sin(u.time * 0.031) + 0.1 * sin(u.time * 0.0121)
        + 0.1 * (u.mid - 1.0);
    let m = bulb(vec3<f32>(cx + q.x, cy + q.y, w));
    var rgb = gradient(m / CYCLE);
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
