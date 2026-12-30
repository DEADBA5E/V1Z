// native/ifs-trap: an orbit trap of z^2 + c, colored through the three accent
// colors.
//
// The Julia set of z^2 + c, c = -0.8 + 0.156 i, is rendered by the orbit trap:
// each pixel iterates the map and remembers the closest its orbit ever comes
// to a circle of radius r and to a drifting point. The trap distance is
// colored smoothly, so the filled Julia set and its surrounding rings read as
// concentric shells of the palette. The bass swells the circle's radius, the
// mids carry the drifting point, and the treble pushes the shell colors. The
// point drifts on an irrational ratio and never repeats.

const STEPS: i32 = 60;
const C: vec2<f32> = vec2<f32>(-0.8, 0.156);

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

// The orbit trap: the closest the orbit of p comes to the circle radius r or
// the point tp, whichever is nearer.
fn orbit_trap(p: vec2<f32>, r: f32, tp: vec2<f32>) -> f32 {
    var z = p;
    var t = 1e9;
    for (var i: i32 = 0; i < STEPS; i = i + 1) {
        z = mul(z, z) + C;
        let m = dot(z, z);
        if (m > 16.0) {
            break;
        }
        t = min(t, abs(length(z) - r));
        t = min(t, length(z - tp));
    }
    return t;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));
    // the trap shapes are played by the music
    let r = 0.55 + 0.30 * u.bass;
    let tp = vec2<f32>(
        0.42 * cos(t * 0.37) * (0.6 + 0.4 * u.mid),
        0.42 * sin(t * 0.53) * (0.6 + 0.4 * u.treb));
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(3.2, 3.2 / aspect);

    let tr = orbit_trap(p, r, tp);
    // color by the log of the trap distance
    let v = log2(tr + 1e-9);
    var rgb = gradient(v * 1.1 + t * 0.02);
    // shells far from the trap sink toward the dark
    let dim = 1.0 / (1.0 + 0.22 * max(v + 2.0, 0.0));
    rgb = rgb * (0.45 + 0.55 * dim);
    // a kick on the beat brightens and pushes toward the hot accent
    rgb = rgb * (0.76 + 0.42 * kick) + u.accents[1] * (0.16 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.06 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
