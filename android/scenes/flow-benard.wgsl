// native/flow-benard: Rayleigh-Benard convection cells seen from above. A thin
// layer of fluid heated from below and cooled from above breaks into cells:
// hot fluid rises in each cell's middle and cold fluid sinks at its walls,
// which from above is a honeycomb of bright centres. The field is the
// three-wave sum whose maxima form the triangular lattice of cell centres and
// whose minima trace the honeycomb walls — the real first planform of Benard's
// cells (three plane waves at 120 degrees). The cells drift and breathe on
// irrational ratios; the bass heats the rising plumes, the kick sharpens the
// walls.

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

const TAU: f32 = 6.283185307179586;

// three unit waves at 120 degrees: maxima on a triangular lattice (cell
// centres), minima on the honeycomb (cell walls). Returns -1..1.
fn cells(p: vec2<f32>) -> f32 {
    let a = vec2<f32>(1.0, 0.0);
    let b = vec2<f32>(-0.5, 0.8660254);
    let c = vec2<f32>(-0.5, -0.8660254);
    let h = cos(dot(a, p) * TAU) + cos(dot(b, p) * TAU) + cos(dot(c, p) * TAU);
    return h / 3.0;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // the cells drift and slowly breathe, on irrational ratios
    let drift = vec2<f32>(u.time * 0.011, u.time * 0.007);
    let breathe = 1.0 + 0.1 * sin(u.time * 0.27);
    let h = cells((p * 3.2 + drift) * breathe);

    // hot rising plume in each centre, cold sinking walls between
    let hot = smoothstep(0.0, 0.85, h);
    let dark = smoothstep(-0.35, -0.9, h);

    // a cold ground
    var rgb = u.accents[0] * 0.06;
    // the upwelling cores glow, warmed further by the bass; the color drifts
    // slowly across the field so the cells are not monotonous
    let plume = gradient(h * 0.55 + 0.45 + (p.x + p.y) * 0.12);
    rgb = mix(rgb, plume * (0.6 + 1.0 * hot), hot * (0.7 + 0.3 * u.bass));
    // the honeycomb walls sink into the dark
    rgb = mix(rgb, u.accents[0] * 0.02, dark);
    // a bright seam marks the downwelling rims
    let rim = smoothstep(0.05, -0.25, h) * (1.0 - dark);
    rgb = rgb + u.accents[2] * rim * 0.22;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.88 + 0.38 * kick) + u.accents[1] * (0.08 * kick);

    return vec4<f32>(rgb * u.fade, u.fade);
}
