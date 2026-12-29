// native/optics-pool-caustics: the floor of a sunlit pool, seen from above:
// light through a rippled surface gathers into a web of bright lines.
//
// The physics, honest and cheap: a height field h(x, y) of standing waves is
// the water's skin. Snell at a near-flat surface turns the slope of the skin
// into a shift of where each ray lands on the floor, p' = p + K grad(h)
// (K a scale for depth and the air-water index ratio). Where the map folds —
// the Jacobian of p' going singular — rays pile up and the floor burns bright:
// those folds are the caustics. The brightness is carried by the reciprocal
// stretch of a small pixel footprint, with a cap so a perfect focus flares
// instead of aliasing.
//
// The wave set is two systems of standing waves on irrational frequency
// ratios, so the surface never repeats and the web never starts over. The
// bass moves the water: kicks deepen the swell and the web tightens and
// brightens; the treble shimmers the fine ripples.
//
// It drifts forever on irrational ratios; there is no loop to wrap.


// One wave set: four plane waves with incommensurate directions, wavenumbers
// and speeds. amplitudes and phases drift on irrational ratios.
fn water_h(p: vec2<f32>, t: f32, swell: f32) -> f32 {
    var h = 0.0;
    h = h + 0.55 * sin(dot(p, vec2<f32>(1.0, 0.37)) * 2.1 + t * 0.83);
    h = h + 0.42 * sin(dot(p, vec2<f32>(-0.61, 1.0)) * 2.9 + t * 1.19);
    h = h + 0.31 * sin(dot(p, vec2<f32>(0.83, -0.74)) * 4.3 + t * 1.61);
    h = h + 0.22 * sin(dot(p, vec2<f32>(-0.19, -1.0)) * 6.1 + t * 2.33);
    return h * swell;
}

fn water_g(p: vec2<f32>, t: f32, swell: f32) -> vec2<f32> {
    var g = vec2<f32>(0.0);
    g = g + 0.55 * 2.1 * vec2<f32>(1.0, 0.37) * cos(dot(p, vec2<f32>(1.0, 0.37)) * 2.1 + t * 0.83);
    g = g + 0.42 * 2.9 * vec2<f32>(-0.61, 1.0) * cos(dot(p, vec2<f32>(-0.61, 1.0)) * 2.9 + t * 1.19);
    g = g + 0.31 * 4.3 * vec2<f32>(0.83, -0.74) * cos(dot(p, vec2<f32>(0.83, -0.74)) * 4.3 + t * 1.61);
    g = g + 0.22 * 6.1 * vec2<f32>(-0.19, -1.0) * cos(dot(p, vec2<f32>(-0.19, -1.0)) * 6.1 + t * 2.33);
    return g * swell;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 3.2;
    // slow drift of the whole pool so the web wanders forever
    let t = u.time * 0.35;
    let drift = vec2<f32>(u.time * 0.021, u.time * 0.013);
    let q = p + drift;

    // the kick swells the water; the treble quickens the shimmer
    let kick = exp(-3.5 * fract(u.beat));
    let swell = 0.55 + 0.5 * u.bass + 0.25 * kick;
    let k_ref = 0.16 + 0.10 * kick;

    // Jacobian of the ray map p' = p + K grad h, from the gradient and the
    // Hessian of h (finite difference of the analytic gradient).
    let e = 0.02;
    let g0 = water_g(q, t, swell);
    let gx = water_g(q + vec2<f32>(e, 0.0), t, swell);
    let gy = water_g(q + vec2<f32>(0.0, e), t, swell);
    let jxx = 1.0 + k_ref * (gx.x - g0.x) / e;
    let jxy = k_ref * (gy.x - g0.x) / e;
    let jyy = 1.0 + k_ref * (gy.y - g0.y) / e;
    let det = abs(jxx * jyy - jxy * jxy);
    // brightness carried by reciprocal stretch, capped before it can alias
    let inten = 1.0 / max(det, 0.045);

    // pool depth color: a deep tint of the cool accent, darker where deeper
    let depth = 0.75 + 0.25 * water_h(q * 0.5, t * 0.7, 1.0);
    var rgb = u.accents[0] * 0.10 * depth;
    // refracted sunlight: warm trace of the second accent along the web
    let web = u.accents[1] * inten;
    // a third of the web picks up the hot accent at its brightest folds
    let hot = smoothstep(0.6, 2.2, inten);
    rgb = rgb + web * (0.35 + 0.20 * u.treb) + u.accents[2] * (hot * 0.5);

    // gentle vignette so the corners fall into the water
    let r2 = dot(in.uv - vec2<f32>(0.5), in.uv - vec2<f32>(0.5));
    rgb = rgb * (1.0 - 0.45 * r2);
    return vec4<f32>(rgb * u.fade, u.fade);
}
