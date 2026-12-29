// native/terrain-ice: a glacier's crevasses in translucent ice.
//
// A glacier flows downhill and its brittle top layer splits into crevasses:
// transverse cracks across the flow and a few longitudinal ones along it. The
// field here is a bright ice sheet (snow and melt texture over the cool accent)
// cut by dark fissures, each fissure rimmed by a thread of scattered light —
// sunlight entering the crack and coming back out through the ice. A low sun
// catches a glint on the fresh snow, the bass opens the crevasses wider, a kick
// flashes the sun's glint across the ice, and the treble makes the snow sparkle.

fn hash(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    let q = p3 + dot(p3, p3.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

fn fbm(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i: i32 = 0; i < 4; i = i + 1) {
        v = v + a * vnoise(q);
        q = q * 2.06 + vec2<f32>(2.9, 5.3);
        a = a * 0.5;
    }
    return v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    let p = (uv - 0.5) * vec2<f32>(aspect, 1.0) * 2.6;
    let drift = vec2<f32>(u.time * 0.02, u.time * 0.035);

    // the ice sheet: bright, cold, with the melt-and-snow texture of a glacier
    let tex = fbm(p * 1.7 + drift);
    let ice = mix(vec3<f32>(0.8), u.accents[1], 0.34) * (0.8 + 0.3 * tex);

    // transverse crevasses: wavy cracks across the flow (down the screen)
    let cw = (p.y + drift.y) * 5.0 + 1.4 * vnoise((p + drift) * 1.5 + vec2<f32>(7.0, 0.0));
    let c1 = abs(fract(cw) - 0.5);
    let fissure_w = smoothstep(0.42 - 0.08 * u.bass, 0.5, c1);
    // a few longitudinal crevasses along the flow
    let cw2 = (p.x + drift.x) * 2.6 + 1.2 * vnoise((p + drift) * 1.1 + vec2<f32>(0.0, 9.0));
    let c2 = abs(fract(cw2) - 0.5);
    let fissure_w2 = smoothstep(0.44, 0.5, c2) * 0.45;
    let crevasse = max(fissure_w, fissure_w2);

    // the fissure is deep, dark blue ice; its rim scatters light back bright
    let fissure = u.accents[1] * 0.16;
    let rim = smoothstep(0.26, 0.36, c1) * (1.0 - smoothstep(0.36, 0.46, c1));
    let scatter = u.accents[1] * 1.3 * (rim * 1.4 + fissure_w2 * 0.3);

    var rgb = mix(ice, fissure, crevasse * 0.95);
    rgb += scatter * (0.7 + 0.6 * u.bass);

    // a low sun glints off the fresh snow (the brightest patches)
    let sun = normalize(vec2<f32>(0.7, 0.5));
    let glint = pow(max(tex, 0.0), 4.0) * smoothstep(0.75, 0.95, tex);
    rgb += u.accents[2] * glint * 0.5;

    // a kick flashes the glint, the treble sparks the snow
    let kick = exp(-5.5 * fract(u.beat));
    rgb = rgb * (1.0 + 0.1 * kick) + u.accents[2] * (0.08 * kick * glint);
    rgb += vec3<f32>(0.9) * (0.05 * u.treb * smoothstep(0.7, 0.95, tex));

    let g = pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(g * u.fade, u.fade);
}
