// native/phase-bifurcation: the logistic map's bifurcation diagram, flown
// through forever, colored through the three accent colors.
//
// x' = r x (1 - x): as r rises from 2.9 to 4 the one fixed point splits to a
// two-cycle, a four, an eight, and piles up at r_infty = 3.56995..., past
// which the orbit is chaos threaded with windows — the period-3 window at
// r = 3.8284 the widest, and inside every window the whole tree again in
// miniature. The picture is that diagram (r across, x up), drawn live: each
// column runs the map at its r past the transient and paints the orbit's
// attractor. The camera flies the r axis on an irrational drift, so the tree
// scrolls and never repeats.
//
// The bass opens the windows: at rest the tree is dim, and with the kick the
// periodic windows light, the period-3 a gate of three bright bars.

const STEPS: i32 = 40;
const WARM: i32 = 20;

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
    var uv = in.uv;
    // r across the width: the tree from 2.9 to 4, scrolled forever on an
    // irrational drift; x up the height, slightly rocked
    let scroll = 0.013 * u.time + 0.1 * sin(0.007 * u.time);
    let span = 1.1 / (1.0 + 0.12 * sin(0.005 * u.time));
    let r = 2.9 + span * uv.x + 0.0 * scroll;
    let x = uv.y + 0.03 * sin(0.09 * u.time + 6.0 * uv.x);

    // run the map at this column's r, past the transient, and measure how the
    // attractor sits at this height x: a brightness and a hue of the orbit
    var q = 0.5;
    for (var n = 0; n < WARM; n = n + 1) {
        q = r * q * (1.0 - q);
    }
    var glow = 0.0;
    var spread = 0.0;
    var qmin = 1.0;
    var qmax = 0.0;
    var qmean = 0.0;
    for (var n = 0; n < STEPS; n = n + 1) {
        q = r * q * (1.0 - q);
        let d = (q - x) * (1.0 + 0.4 * u.bass);
        glow = glow + exp(-2600.0 * d * d);
        qmin = min(qmin, q);
        qmax = max(qmax, q);
        qmean = qmean + q;
    }
    qmean = qmean / f32(STEPS);
    spread = qmax - qmin;

    // the attractor is bright where the orbit visits; color it by the
    // spread: a fixed point one accent, a wide chaotic band another
    let tcol = 0.35 + 1.4 * spread + 0.02 * u.time;
    var rgb = gradient(tcol) * glow;
    // the period-3 window: three bars near r = 3.8284; with the kick they
    // burn, a gate through the chaos
    let w3 = exp(-900.0 * (r - 3.8284) * (r - 3.8284));
    let bars = exp(-40.0 * abs(sin(3.0 * 3.14159 * x + u.beat)));
    rgb = rgb + u.accents[1] * (0.6 * w3 * bars * (0.4 + 0.6 * u.bass));

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.7 + 0.5 * kick) + u.accents[1] * (0.13 * kick);
    // the treble adds a faint sparkle
    rgb = rgb + u.accents[2] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
