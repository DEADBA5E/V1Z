// native/flow-karman: a Karman vortex street. A cylinder in a steady current
// sheds vortices of alternating sign, which trail behind it in two staggered
// rows — the wake that makes a wire hum in the wind. The stream function of
// the street is a row of point vortices of one sign over a staggered row of
// the other (the exact periodic wake), with a smoothed viscous core so the
// whirls stay clean and never alias; its level curves are the dye threads.
// The wake drifts downstream forever on an irrational ratio. The bass speeds
// the current, the kick pulses the dye from the cylinder.

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// the stream function of one row of vortices (strength +1) along the x-axis,
// its core smoothed so the swirl resolves cleanly at any scale
fn row(x: f32, y: f32) -> f32 {
    let cy = 0.5 * (exp(y) + exp(-y));
    return -0.25 * log(max(cy - cos(x) + 0.16, 1e-5));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // the wake drifts downstream forever (the phase is the distance travelled)
    let drift = u.time * 0.08;
    let x = p.x * 8.0 + drift;
    let y = p.y * 8.0;

    // two staggered rows of opposite sign, the real street, in a steady current
    let b = 0.85;
    let psi = row(x, y - b) - row(x - 3.14159265, y + b)
        + (0.25 + 0.45 * u.bass) * y;

    // the dye threads: the level curves of psi, banded into layers of color
    let band = 0.5 + 0.5 * cos(psi * 4.0);

    var rgb = u.accents[0] * 0.06;
    rgb = mix(rgb, gradient(band * 1.4 + u.time * 0.004), smoothstep(0.08, 0.92, band));
    // the cylinder upstream, shedding the wake
    let c = length(vec2<f32>(p.x + 0.42, p.y)) / 0.05;
    rgb = mix(rgb, u.accents[2] * 0.6, smoothstep(1.0, 0.86, c));

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.9 + 0.4 * kick);

    return vec4<f32>(rgb * u.fade, u.fade);
}
