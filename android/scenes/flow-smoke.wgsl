// native/flow-smoke: a plume of turbulent smoke rising, drawn as domain-warped
// fbm. The density is a fractal whose sampling coordinate is pushed around by a
// second fractal — the "domain warp" that gives cheap smoke its curls — and a
// third, finer fractal draws the bright filaments. The plume rises forever on
// an irrational ratio (sqrt 2 : the golden ratio against the horizontal sway),
// so it never repeats. The bass churns and widens it, the kick brightens it,
// the treble puts a fine sparkle on the filaments.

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

fn fbm(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i = 0; i < 5; i = i + 1) {
        v = v + a * noise(q);
        q = q * 2.06 + vec2<f32>(13.7, 7.9);
        a = a * 0.55;
    }
    return v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // height up the frame, 0 at the source (bottom) to 1 at the top
    let h = clamp(p.y * aspect + 0.5, 0.0, 1.0);

    // the smoke rises: the world moves down past the fixed frame
    let rise = u.time * 0.045;
    let sway = sin(u.time * 0.17 + h * 3.0) * 0.05;
    var q = vec2<f32>(p.x * 1.6 + sway, p.y * 1.6 + rise);

    // the domain warp: two independent fractals push the sampling point; the
    // bass turns the churn up, and the churn grows as the plume rises
    let warp = (0.4 + 0.5 * u.bass) * (0.6 + 0.8 * h);
    let w1 = fbm(q + vec2<f32>(3.1, 1.7));
    let w2 = fbm(q + vec2<f32>(-2.3, 4.9));
    q = q + vec2<f32>(w1 - 0.5, w2 - 0.5) * warp;

    // the smoke's body and a finer pass for its bright filaments
    let dens = fbm(q);
    let fine = fbm(q * 2.4 + vec2<f32>(9.1, -3.3));

    // the plume: a column that spreads as it rises
    let width = 0.17 + 0.32 * h;
    let plume = exp(-(p.x / width) * (p.x / width));
    let body = smoothstep(0.14, 0.6, dens * plume);
    let filaments = smoothstep(0.65, 0.98, fine) * body;

    // color: an ambient ground, smoke lit through the three accents, and the
    // bright filaments of the densest folds
    let bg = mix(u.accents[0], u.accents[1], 0.35) * 0.14;
    let smoke = gradient(dens * 1.5 + u.time * 0.012);
    var rgb = mix(bg, smoke * (0.55 + 0.9 * body), body);
    rgb = rgb + gradient(fine + 0.4) * filaments * 0.9;

    // the kick brightens and warms the plume; the treble sparkles its filaments
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.9 + 0.45 * kick) + u.accents[1] * (0.1 * kick);
    rgb = rgb + u.accents[2] * (0.12 * u.treb * filaments);

    return vec4<f32>(rgb * u.fade, u.fade);
}
