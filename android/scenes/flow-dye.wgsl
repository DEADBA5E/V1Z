// native/flow-dye: dye advected by curl noise. The velocity field is the curl
// of a scalar noise, so it is always divergence-free — an incompressible flow —
// and the dye is a set of broad stripes: each pixel is traced backward through
// the flow to where its dye came from, and the stripe sampled there is the
// dye, smeared along the streamlines into swirls. No state is stored; the
// streaklines are recomputed fresh each frame. The flow field itself drifts on
// irrational ratios, the bass speeds the advection, the kick brightens the
// dye.

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let uf = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, uf.x), mix(c, d, uf.x), uf.y);
}

// the curl of a scalar potential, drifting on irrational ratios: a
// divergence-free, slowly evolving velocity field
fn vel(p: vec2<f32>, t: f32) -> vec2<f32> {
    let q = p + vec2<f32>(sin(t * 0.19) * 1.3, cos(t * 0.13) * 1.3);
    let e = 0.6;
    let dy = noise(q + vec2<f32>(0.0, e)) - noise(q + vec2<f32>(0.0, -e));
    let dx = noise(q + vec2<f32>(e, 0.0)) - noise(q + vec2<f32>(-e, 0.0));
    return vec2<f32>(dy, -dx);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    let speed = 0.5 + 0.85 * u.bass;

    // trace each pixel backward through the flow to where its dye came from
    var q = p * 3.0;
    for (var i = 0; i < 28; i = i + 1) {
        let v = vel(q, u.time);
        q = q - v * (0.07 * speed);
    }

    // the dye: two sets of broad stripes, sampled at the traced-back point
    let dye = 0.5 + 0.5 * cos(q.x * 1.6 + q.y * 1.0);
    let dye2 = 0.5 + 0.5 * cos(q.x * 0.7 - q.y * 1.3 + 1.7);

    let streak = smoothstep(0.22, 0.85, dye);
    var rgb = u.accents[0] * 0.05;
    rgb = mix(rgb, gradient(dye * 1.2 + u.time * 0.006), streak);
    // a second, finer stripe set gives the dye its grain
    rgb = rgb + gradient(dye2 + 0.5) * smoothstep(0.6, 0.92, dye2) * 0.3;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.88 + 0.42 * kick) + u.accents[1] * (0.1 * kick);

    return vec4<f32>(rgb * u.fade, u.fade);
}
