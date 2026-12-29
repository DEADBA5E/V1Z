// native/droste-pinwheel: nested squares, each turned 45 degrees inside the
// last — a barber-pole vortex of square frames. A zoom that never ends and
// never starts over, colored through the three accent colors.
//
// A square's edge-midpoints are the next square: half-side 1, then the
// diamond |x|+|y| = 1, then the square of half-side 1/2, in by sqrt(2) and
// 45 degrees each time. The vortex is exactly self-similar about the centre:
// magnify by sqrt(2) and turn 45 degrees and the picture is the same, so the
// picture repeats every ln(sqrt(2)) e-folds and u.zoom is kept inside that
// period: at the wrap nothing changes.
//
// zoom-period: 0.34657359027997265
//
// The pixel is carried as its offset from the centre and folded out level by
// level with w -> (1-i)w, which maps each square onto the one outside it; the
// fold count is the level, and f32 holds it exactly however deep.

const PERIOD: f32 = 0.34657359027997265;
const TURN: f32 = -0.7853981633974483;
const WIDTH: f32 = 1.3;
const ROOT2: f32 = 1.4142135623730951;
const LEVELS: i32 = 24;
// one period deeper every frame is one level finer
const SHIFT: f32 = 1.0;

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

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // how far through the period: 0 to 1
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    var w = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;

    // fold out until w sits in the band between the square |w| = 1 and its
    // parent, |w| = sqrt(2): k levels deep. The fold (1-i)w doubles the
    // square and turns it back axis-aligned every other level.
    var k: i32 = 0;
    for (var i: i32 = 0; i < LEVELS; i = i + 1) {
        if (max(abs(w.x), abs(w.y)) >= 1.0) {
            break;
        }
        w = mul(vec2<f32>(1.0, -1.0), w);
        k = k + 1;
    }
    let boxd = max(abs(w.x), abs(w.y)); // in [1, sqrt2)
    let diamond = abs(w.x) + abs(w.y);  // the diamond inside the parent: sqrt2

    // the pixel's size in w-units (grows a period per level: wrap-clean)
    let pix = WIDTH * exp(PERIOD * (f32(k) - through)) / u.resolution.x;
    // two glowing boundaries: the inner square's edge and the diamond's
    let sq = exp(-(boxd - 1.0) / (3.0 * pix + 0.004));
    let di = exp(-abs(diamond - ROOT2) / (3.0 * pix + 0.004));

    // the band fills, alternating level by level through the accents
    let fk = f32(k) - SHIFT * through;
    var fill = gradient(fk / 4.0 + 0.05 * u.mid) * 0.30;
    // panels between square and diamond, and between diamond and parent
    if (diamond > ROOT2) {
        fill = fill * 0.55 + u.accents[0] * 0.10;
    }
    var rgb = fill;
    rgb = rgb + u.accents[1] * (0.85 * sq);
    rgb = rgb + u.accents[2] * (0.55 * di);

    // frames finer than a couple of pixels melt into the vortex
    let kl = (log(WIDTH * 0.5 * u.resolution.x) ) / PERIOD;
    let melt = 1.0 - smoothstep(kl + through - 3.0, kl + through - 1.0, f32(k));
    rgb = mix(u.accents[0] * 0.10, rgb, melt);

    // a kick on the beat brightens and pushes the frames toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.74 + 0.42 * kick) + u.accents[1] * (0.15 * kick * (sq + di));
    // the treble adds a faint sparkle to the corners
    rgb = rgb + u.accents[2] * (0.07 * u.treb * sq);
    return vec4<f32>(rgb * u.fade, u.fade);
}
