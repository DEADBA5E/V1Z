// native/bulb-tetrix: a zoom into the face of a Sierpinski tetrahedron (the
// tetrix) that never ends and never starts over, colored through the three
// accent colors.
//
// A face of the tetrix is the Sierpinski gasket: the points of the triangle
// x>=0, y>=0, x+y<=1 whose three half-size copies f0 x/2, f1 (x+(1,0))/2,
// f2 (x+(0,1))/2 keep it exactly. Zoom into P = (2/7, 1/7), whose address
// under the maps repeats 0,1,2; the three maps composed, g(x) = (x+(2,1))/8,
// fix P and, near P, are a pure scale by 1/8. So the picture repeats every
// ln 8 = 3 ln 2 e-folds with no turn, and u.zoom is kept inside that period:
// at the wrap nothing changes.
//
// zoom-period: 2.0794415416798357
//
// f32 cannot hold a point this deep, so nothing here is a point of the
// plane: a pixel is its offset w from P, and the fold below carries only
// that offset (it doubles each level, staying around the size of the
// picture), so the gasket is exact in f32 at any depth however deep.

const PERIOD: f32 = 2.0794415416798357;
const TURN: f32 = 0.0;
// The plane's width across the screen at the start of a period: deep
// enough that the repeat is exact to a small part of a pixel.
const WIDTH: f32 = 0.001;
// The levels of the gasket resolved at the start of a period.
const STEPS: i32 = 26;
// A period deeper every hole is three levels smaller.
const SHIFT: f32 = 3.0;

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

// P's orbit under the fold, doubled: the position 2*P_i the pixel is
// classified against at each level of the cycle 0,1,2.
const TWO_P: array<vec2<f32>, 3> = array<vec2<f32>, 3>(
    vec2<f32>(0.5714285714, 0.2857142857),
    vec2<f32>(1.1428571429, 0.5714285714),
    vec2<f32>(0.2857142857, 1.1428571429),
);

// The fold x -> 2x - off for the three cells: off is 0, (1,0), (0,1).
fn cell_off(c: i32) -> vec2<f32> {
    if (c == 0) {
        return vec2<f32>(0.0);
    }
    if (c == 1) {
        return vec2<f32>(1.0, 0.0);
    }
    return vec2<f32>(0.0, 1.0);
}

// The level at which the pixel's offset first falls into the removed middle
// triangle, smoothed by its place within it; the gasket itself reads STEPS.
//
// The fold always doubles the offset; only the cell it lands in changes the
// offset by the difference of the cell origins, so the offset alone says
// when a pixel reaches the removed triangle, however deep the zoom.
fn gasket(w0: vec2<f32>) -> f32 {
    var w: vec2<f32> = w0;
    var cycle: i32 = 0;
    for (var i: i32 = 0; i < STEPS; i = i + 1) {
        let t = 2.0 * w;
        let r = TWO_P[cycle] + t;
        var cp: i32;
        if (r.x + r.y <= 1.0) {
            cp = 0;
        } else if (r.x <= 1.0 && r.y <= 1.0) {
            // the removed middle triangle: smooth the level by how far in
            let dd = min(min(1.0 - r.x, 1.0 - r.y), r.x + r.y - 1.0);
            return f32(i) + clamp(dd * 3.0, 0.0, 1.0);
        } else if (r.x >= 1.0) {
            cp = 1;
        } else {
            cp = 2;
        }
        w = t + cell_off(cycle) - cell_off(cp);
        cycle = (cycle + 1) % 3;
    }
    return f32(STEPS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // how far through the period: 0 to 1
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // a slow sway of the whole face, and a slow drift of the look-at across
    // the corner's neighbourhood on irrational ratios: it never repeats
    let sway = 0.22 * sin(u.time * 0.11) + 0.1 * sin(u.time * 0.067);
    p = mul(p, vec2<f32>(cos(sway), sin(sway)));
    let drift = vec2<f32>(
        sin(u.time * 0.0831) + 0.6 * sin(u.time * 0.0377),
        sin(u.time * 0.0613) + 0.6 * sin(u.time * 0.0433)
    ) * 0.14;
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale + drift * scale;
    let m = gasket(d);
    // taking the period's extra levels off as it goes keeps the colors
    // whole across the wrap
    let shifted = m - SHIFT * through;
    var rgb = gradient(shifted / 4.0);
    // the gasket itself: dark, tinted by the cool accent
    if (m >= f32(STEPS)) {
        rgb = u.accents[0] * 0.15;
    }
    // holes smaller than a couple of pixels fade into the gasket: below
    // that they are noise, and a different noise at each end of the period.
    let finest = log(u.resolution.x / (2.0 * WIDTH)) / log(2.0) - 1.0 + SHIFT * through;
    let seen = 1.0 - smoothstep(finest - 1.5, finest, m);
    // the rim of each removed triangle glows, sinking into the tetrahedron
    let edge = 1.0 - abs(fract(shifted) - 0.5) * 2.0;
    rgb = rgb * (0.5 + 0.6 * edge) + u.accents[1] * (0.2 * edge * edge);
    rgb = mix(u.accents[0] * 0.15, rgb, seen);
    // depth: the deeper holes sink toward the dark face
    rgb = rgb * (1.0 - 0.3 * smoothstep(0.0, f32(STEPS), shifted));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.16 * kick);
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.07 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
