// native/flow-vortex: a spiral vortex — a bathtub drain, a spiral galaxy. A
// point vortex with a viscous core (the Lamb-Oseen vortex) plus a sink makes
// fluid spiral inward; its stream function is
// psi = (Gamma/4 pi) ln(r^2 + rc^2) + (Q/2 pi) theta, whose level curves are
// logarithmic spirals. The core radius breathes with the mids, the sink
// strength with the bass, so the arms wind and unwind forever without ever
// starting over. The kick brightens the core.

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

const PI: f32 = 3.14159265358979;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    let r = length(p);
    let theta = atan2(p.y, p.x);

    // the viscous core breathes with the mids; the drain strengthens with the bass
    let rc = 0.08 + 0.05 * u.mid;
    let sink = 0.6 + 0.9 * u.bass;
    // vortex + sink: the stream function whose level curves are spirals
    let psi = 0.24 * log(r * r + rc * rc) + sink * theta / (2.0 * PI);

    // three arms: the level curves of psi wound into logarithmic spirals
    let d = abs(fract(psi * 3.0) - 0.5);
    let arm = 1.0 - smoothstep(0.07, 0.38, d);
    // the core glows, warmed by the bass
    let core = smoothstep(0.16, 0.0, r);

    var rgb = u.accents[0] * 0.04;
    rgb = mix(rgb, gradient(psi * 0.7 + u.time * 0.008), arm * 0.9);
    rgb = rgb + u.accents[1] * core * (0.5 + 0.5 * u.bass);
    // the arms fade with distance from the core, and a faint halo surrounds all
    rgb = rgb * (1.0 - smoothstep(0.2, 0.6, r));
    rgb = rgb + u.accents[2] * smoothstep(0.6, 0.28, r) * 0.1;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.88 + 0.42 * kick);

    return vec4<f32>(rgb * u.fade, u.fade);
}
