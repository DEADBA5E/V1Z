// native/ifs-menger: a 2D slice of the Menger sponge, carried through the
// third dimension as a moving slice, colored through the three accent colors.
//
// The Menger sponge subdivides the cube into 27 and keeps a cube exactly when
// at most one of its three coordinates sits in the middle third: a point is in
// the sponge when, at every base-3 level, at most one of x, y, z has the digit
// 1. A slice z = const is then a Sierpinski-carpet-like pattern that changes as
// the plane passes through the sponge. The slice's height z drifts on an
// irrational ratio, so the cross-section morphs forever and never repeats.

const LEVELS: i32 = 18;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The level at which the point (x, y, z) leaves the sponge: the first base-3
// level where at least two of the three digits are 1. LEVELS when it stays.
fn menger(x: f32, y: f32, z: f32) -> f32 {
    var a = x;
    var b = y;
    var c = z;
    for (var i = 0; i < LEVELS; i = i + 1) {
        let t3a = a * 3.0;
        let t3b = b * 3.0;
        let t3c = c * 3.0;
        let da = floor(t3a);
        let db = floor(t3b);
        let dc = floor(t3c);
        let mids = select(0.0, 1.0, da == 1.0)
            + select(0.0, 1.0, db == 1.0)
            + select(0.0, 1.0, dc == 1.0);
        if (mids >= 2.0) {
            return f32(i) + 0.5;
        }
        a = t3a - da;
        b = t3b - db;
        c = t3c - dc;
    }
    return f32(LEVELS);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    // the view: a window onto the sponge's face, the slice plane drifting
    // through the third dimension on an irrational ratio
    let x = (in.uv.x - 0.5) * aspect + 0.5;
    let y = in.uv.y;
    let z = t * 0.071;

    let m = menger(x, y, z);
    var rgb = gradient(m / 8.0);
    if (m >= f32(LEVELS)) {
        // the sponge itself, dark, tinted by the cool accent
        rgb = u.accents[0] * 0.12;
    }
    // a soft rim on the edge of each removed cube
    let rim = 1.0 - abs(fract(m) - 0.5) * 2.0;
    rgb = rgb * (0.55 + 0.45 * rim);
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the bass opens the slice a touch: a slow breathing of the whole field
    rgb = rgb * (1.0 - 0.12 * u.bass);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
