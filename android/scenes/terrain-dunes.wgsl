// native/terrain-dunes: aeolian sand dunes with wind ripples.
//
// Barchan and transverse dunes form where wind carries sand: the field here is
// smooth low-frequency noise (the big soft dune bodies) warped by the wind so
// each dune grows an asymmetric slip face, and over it a much finer ripple
// scale is stretched along the wind direction — the two scales a real dune
// field keeps. The sun rakes low across the crests, the wind carries the
// ripples forward on the music's bass, a kick throws a gust of sand, and the
// treble sets the sand glinting.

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

// smooth fbm, 0..1
fn fbm(p: vec2<f32>) -> f32 {
    var v = 0.0;
    var a = 0.5;
    var q = p;
    for (var i: i32 = 0; i < 4; i = i + 1) {
        v = v + a * vnoise(q);
        q = q * 2.05 + vec2<f32>(5.3, 1.7);
        a = a * 0.5;
    }
    return v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    let p = (uv - 0.5) * vec2<f32>(aspect, 1.0) * 2.6;

    // the wind: a steady direction that the music leans
    let wind = normalize(vec2<f32>(1.0, 0.18 + 0.3 * u.mid));
    // ripples drift downwind with time; the dune field creeps with the bass
    let drift = u.time * (0.06 + 0.25 * u.bass);

    // the big dune bodies: fbm, domain-warped along the wind so the crests
    // trail off their lee side like a slip face
    let warp = vec2<f32>(dot(wind, p), dot(vec2<f32>(-wind.y, wind.x), p));
    let dune = fbm(warp * 0.85 + vec2<f32>(drift * 0.2, 0.0));

    // the fine ripples, stretched along the wind, carried forward by it
    let rp = vec2<f32>(dot(wind, p) * 14.0 - drift * 2.4, dot(vec2<f32>(-wind.y, wind.x), p) * 2.2);
    let ripple = vnoise(rp);

    let h = dune + ripple * 0.1;

    // slope for a low raking sun
    let e = 0.05;
    let hx = fbm((warp + vec2<f32>(e, 0.0)) * 0.85 + vec2<f32>(drift * 0.2, 0.0));
    let hy = fbm((warp + vec2<f32>(0.0, e)) * 0.85 + vec2<f32>(drift * 0.2, 0.0));
    let n = normalize(vec3<f32>((h - hx) / e, (h - hy) / e, 0.6));
    let sun = normalize(vec3<f32>(0.85, 0.25, 0.5));
    let diff = clamp(dot(n, sun), 0.0, 1.0);

    // warm sand: the gold accent darkened toward the cool accent in shade
    let sand_lit = mix(u.accents[2], u.accents[1], 0.25) * 0.8;
    let sand_shade = u.accents[0] * 0.14;
    var col = mix(sand_shade, sand_lit, diff * 0.9 + 0.1);

    // the ripple crests catch the light, their troughs shade
    col *= 0.62 + 0.85 * ripple;

    // a kick throws a gust: the lit crests flare
    let kick = exp(-5.5 * fract(u.beat));
    col = col * (1.0 + 0.16 * kick) + u.accents[2] * (0.08 * kick);
    // the treble makes the sand glint
    col += u.accents[2] * (0.06 * u.treb * diff);

    let g = pow(max(col, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(g * u.fade, u.fade);
}
