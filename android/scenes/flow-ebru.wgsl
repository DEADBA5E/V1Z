// native/flow-ebru: marbling (ebru) combs. Paint floated on a size is combed:
// a comb's tines, dragged through the paint, shear its colors into fine,
// closely spaced parallel waves (the "gel-git" pattern). Here broad color
// fields laid on a light ground are combed first along one axis, then the
// tray is turned and combed along another; the two combs are dragged onward
// forever on incommensurate ratios, so the pattern never repeats. The kick
// pulls the teeth fine and bright, the bass swells the wave's amplitude.

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// one comb pass: a smooth periodic teeth profile (triangle wave), 0..1
fn comb(phase: f32) -> f32 {
    return abs(fract(phase) - 0.5) * 2.0;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // two combs dragged forever, on irrational ratios so they never meet
    let t1 = u.time * 0.017;
    let t2 = u.time * 0.029;

    // a light ground, and broad color fields laid across the tray
    let ground = mix(u.accents[1], u.accents[2], 0.45) * 0.5;
    let fields = gradient(p.y * 2.4 + p.x * 0.5 + 0.15) * 0.75;

    // first comb, teeth along y, displacing x (a horizontal drag)
    let teeth1 = comb(p.y * 9.0 + t1) - 0.5;
    let x = p.x + teeth1 * (0.1 + 0.06 * u.bass);
    // second comb, teeth along the (now bent) x, displacing y (the tray turned)
    let teeth2 = comb(x * 6.0 + t2) - 0.5;
    let y = p.y + teeth2 * 0.09;

    // the fine parallel lines the combs leave behind: level sets of the bent
    // coordinates, so they read as the teeth dragging paint
    let l1 = 1.0 - smoothstep(0.0, 0.1, abs(fract(y * 9.0 + t1) - 0.5) * 2.0 - 0.82);
    let l2 = 1.0 - smoothstep(0.0, 0.1, abs(fract(x * 6.0 + t2) - 0.5) * 2.0 - 0.82);

    var rgb = mix(ground, fields, 0.45);
    // the teeth drag color through: the lines carry the accent gradient
    rgb = mix(rgb, gradient(y * 1.6 + x * 0.7 + u.time * 0.004), l1 * 0.85);
    rgb = mix(rgb, gradient(x * 1.3 - y * 0.8 + 0.6), l2 * 0.6);

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.95 + 0.2 * kick);

    return vec4<f32>(rgb * u.fade, u.fade);
}
