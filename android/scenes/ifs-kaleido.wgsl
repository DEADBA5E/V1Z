// native/ifs-kaleido: a kaleidoscopic IFS fold, colored through the three
// accent colors.
//
// The classic folded-space iteration: take the absolute value of the point
// (fold the plane into one quadrant by the two mirrors at the axes), then
// scale and translate; repeat. The set of points whose orbit stays near the
// fold's fixed point is a fractal flame, and every pixel is colored by the
// closest its orbit ever comes to that point — an orbit trap. The bass opens
// the fold (the scale), the mids slide the fold's center, and the treble
// pushes its stripes. It turns slowly on an irrational rate and never repeats.

const LEVELS: i32 = 22;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn rot2(p: vec2<f32>, c: f32, s: f32) -> vec2<f32> {
    return vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
}

// The fold's orbit trap: the minimum squared distance to the fixed point, and
// the step that reached it.
fn kaleido(p: vec2<f32>, m: f32, cx: f32, cy: f32) -> vec2<f32> {
    var q = p;
    var trap = 1e9;
    var ti = 0.0;
    for (var i: i32 = 0; i < LEVELS; i = i + 1) {
        q = abs(q);
        q = q * m - vec2<f32>(cx, cy);
        let d2 = dot(q, q);
        if (d2 < trap) {
            trap = d2;
            ti = f32(i);
        }
    }
    return vec2<f32>(trap, ti);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));
    // the fold is played by the music: bass opens the scale, mids and treble
    // slide the center
    let m = 2.0 + 0.35 * u.bass;
    let cx = 1.0 + 0.18 * u.mid;
    let cy = 0.5 + 0.12 * u.treb;
    // the whole fold turns slowly, forever
    let rot = t * 0.05;
    let c = cos(rot);
    let s = sin(rot);
    let p0 = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.6, 2.6 / aspect);
    let p = rot2(p0, c, s);

    let k = kaleido(p, m, cx, cy);
    let trap = k.x;
    let ti = k.y;
    // color by the trap's log distance, striped by the step that reached it
    let v = 0.5 * log2(trap + 1e-9);
    var rgb = gradient(v * 0.8 + ti * 0.37 + t * 0.03);
    // far orbits sink toward the dark, so the flame stands off the field
    let dim = 1.0 / (1.0 + 0.28 * v);
    rgb = rgb * (0.30 + 0.70 * dim);
    // a kick on the beat brightens and pushes toward the hot accent
    rgb = rgb * (0.76 + 0.42 * kick) + u.accents[1] * (0.16 * kick);
    // the treble adds a faint sparkle to the flame
    rgb = rgb + u.accents[2] * (0.06 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
