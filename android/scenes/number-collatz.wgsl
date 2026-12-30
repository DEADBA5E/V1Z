// native/number-collatz: the Collatz map, seen whole — the total stopping
// time of each integer (how many steps of n -> n/2 or 3n+1 it takes to reach
// 1), drawn as a skyline over the number line. Every bar is a real, computed
// count; the skyline keeps panning along the infinite integers, never
// repeating, and the kick lifts the ridge.

const W: f32 = 180.0; // integers across the frame
const HMAX: f32 = 180.0; // the tallest bar, in steps

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The total stopping time of n: steps to 1, capped for the frame.
fn stopping(n: i32) -> i32 {
    var x = n;
    var steps = 0;
    for (var i: i32 = 0; i < 360; i = i + 1) {
        if (x <= 1) {
            break;
        }
        if (x % 2 == 0) {
            x = x / 2;
        } else {
            x = 3 * x + 1;
        }
        steps = steps + 1;
    }
    return steps;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    // the number line pans upward forever: a fresh stretch of integers slides by
    let n0 = 1.0 + u.time * 24.0;
    let n_cont = n0 + in.uv.x * W;
    let m = i32(round(n_cont));

    let s = f32(stopping(m));
    let ridge = clamp(s / HMAX, 0.0, 1.0);
    // y from 0 (the number line) up to 1 (the top of the frame)
    let yy = 1.0 - in.uv.y;

    // the sky: a cool gradient, darker above
    var rgb = u.accents[0] * (0.03 + 0.05 * yy);
    let col = gradient(s / 130.0);
    if (yy < ridge) {
        let h = yy / max(ridge, 0.001);
        // the body of the bar, lit from its foot to its crest
        rgb = col * (0.22 + 0.55 * h);
        // a bright cap at the crest
        let cap = exp(-(yy - ridge) * (yy - ridge) * 7000.0);
        rgb = rgb + col * (0.7 * cap) + u.accents[1] * (0.3 * cap);
        // a hairline between neighbouring bars
        let sep = smoothstep(0.47, 0.5, abs(n_cont - f32(m)));
        rgb = rgb * (1.0 - 0.55 * sep);
    }
    // a faint horizon line along the number line itself
    rgb = rgb + u.accents[0] * (0.08 * exp(-abs(yy) * 60.0));

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the crests
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
