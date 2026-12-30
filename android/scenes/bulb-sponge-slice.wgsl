// native/bulb-sponge-slice: a flat cut through the Menger sponge that slides,
// colored through the three accent colors.
//
// The Menger sponge is the points of the cube [0,1]^3 that, at no ternary
// level, have two or more coordinates with digit 1. A cut at a fixed depth
// w is the plane's own fractal: where w's digit is 0 or 2 the cut is a
// Sierpinski-carpet square of holes, and where it is 1 the cut is a cross of
// holes. As the plane glides through the sponge on two irrational
// frequencies the carpet blooms into crosses and back, the whole family of
// the sponge's sections. The bass leans on the plane.
//
// Nothing here is a deep point: the cut stays at the size of the cube, and
// f32 holds it exactly.

const STEPS: i32 = 16;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The level at which the point first lands with two digits at 1 (a removed
// sub-cube), smoothed by how far in it is; the sponge itself reads STEPS.
fn sponge_slice(p: vec2<f32>, w: f32) -> f32 {
    var x = p.x;
    var y = p.y;
    var z = w;
    for (var i: i32 = 0; i < STEPS; i = i + 1) {
        let x3 = 3.0 * x;
        let y3 = 3.0 * y;
        let z3 = 3.0 * z;
        let dx = i32(floor(x3));
        let dy = i32(floor(y3));
        let dz = i32(floor(z3));
        var ones: i32 = 0;
        if (dx == 1) {
            ones = ones + 1;
        }
        if (dy == 1) {
            ones = ones + 1;
        }
        if (dz == 1) {
            ones = ones + 1;
        }
        if (ones >= 2) {
            // distance into the removed cross, smooth across the hole
            var d = 1.0;
            if (dx == 1) {
                d = min(d, min(x3, 2.0 - x3));
            }
            if (dy == 1) {
                d = min(d, min(y3, 2.0 - y3));
            }
            if (dz == 1) {
                d = min(d, min(z3, 2.0 - z3));
            }
            return f32(i) + clamp(d, 0.0, 1.0);
        }
        x = x3 - f32(dx);
        y = y3 - f32(dy);
        z = z3 - f32(dz);
    }
    return f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // the cube's front face, centre-cropped so it fills the frame at any aspect
    var p: vec2<f32>;
    if (aspect >= 1.0) {
        p = vec2<f32>(in.uv.x, 0.5 + (in.uv.y - 0.5) / aspect);
    } else {
        p = vec2<f32>(0.5 + (in.uv.x - 0.5) * aspect, in.uv.y);
    }
    // the cut plane glides through the cube on irrational ratios, the bass
    // leaning on it
    var w = 0.5 + 0.5 * sin(u.time * 0.0217) + 0.18 * sin(u.time * 0.0133)
        + 0.12 * (u.bass - 0.6);
    w = clamp(w, 0.0, 1.0);
    let m = sponge_slice(p, w);
    var rgb = gradient(m / 4.0);
    if (m >= f32(STEPS)) {
        // the sponge itself, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.15;
    }
    // the rim of each hole glows
    let edge = 1.0 - abs(fract(m) - 0.5) * 2.0;
    rgb = rgb * (0.55 + 0.55 * edge) + u.accents[2] * (0.2 * edge);
    // holes smaller than a couple of pixels fade into the sponge
    let finest = log(u.resolution.x) / log(3.0);
    let seen = 1.0 - smoothstep(finest - 0.5, finest + 0.5, m);
    rgb = mix(u.accents[0] * 0.15, rgb, seen);
    // depth: the deeper holes sink toward the dark cube
    rgb = rgb * (1.0 - 0.28 * smoothstep(0.0, f32(STEPS), m));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.16 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
