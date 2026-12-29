// native/lissa-rose: a rhodonea — the rose r = cos(k theta) — as a first-order
// distance field, breathing forever through its petal counts.
//
// Grandi's rose: r = cos(k theta) draws k petals for odd k and 2k for even,
// and between the integers it never closes — a flower forever unfolding. The
// curve is scaled to fill the frame and the field is the radial residual
// F = r - R|cos(k theta)|, divided by its gradient's length,
// |grad F| = sqrt(1 + (R k sin(k theta)/r)^2): a true distance near the
// curve, graceful at the origin where every petal meets. k drifts on a slow
// tide from 0 to 5, so the flower opens through three, four, eight and five
// petals and back, never quite the same twice; the whole rose turns on a
// period incommensurate with the tide. The bass shivers the petal count, the
// kick swells the filaments, and the treble adds a faint sparkle at the rims.

const TAU: f32 = 6.283185307179586;
// The petal tips reach this far from the heart.
const R: f32 = 0.44;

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
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let kick = exp(-6.0 * fract(u.beat));
    let r = length(p);
    // the rose turns on a period incommensurate with the petal tide
    let th = atan2(p.y, p.x) - TAU * fract(u.time / 61.0);
    // k drifts from 0 to 5: the flower opens through its petal counts
    let k = 2.5 + 2.5 * sin(TAU * u.time / 83.0) + 0.08 * (u.bass - 0.55);
    let g = cos(k * th);
    let sg = sin(k * th);
    // first-order distance to r = R|cos(k theta)|
    let rr = max(r, 0.03);
    let dist = abs(r - R * abs(g)) / sqrt(1.0 + (R * R * k * k * sg * sg) / (rr * rr));
    // each petal its own hue, drifting slowly
    let col = gradient(fract(th * k / TAU) + u.time / 47.0);
    let wd = 0.0022 * (1.0 + 0.5 * kick);
    let core = 1.0 - smoothstep(wd * 0.5, wd, dist);
    let halo = exp(-dist / 0.02);
    var rgb = u.accents[0] * (0.05 + 0.04 * (1.0 - r));
    rgb = rgb + col * (core * (0.85 + 0.4 * kick) * 0.95 + halo * 0.38);
    // the treble adds a faint sparkle to the rims
    rgb = rgb + u.accents[2] * (0.08 * u.treb * halo);
    return vec4<f32>(rgb * u.fade, u.fade);
}
