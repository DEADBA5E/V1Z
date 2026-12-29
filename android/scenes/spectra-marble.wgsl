// native/spectra-marble: paper marbling (ebru), the paint a bath of the three
// accents and the music the comb. A marbled sheet is made by dropping pigment
// on a viscous size and drawing a comb through it; the folds come from the
// comb's teeth dragging the colour into long parallel veins that then fold
// back on themselves.
//
// Here the comb's teeth are sine displacements of the coordinate, and each
// band is a different comb: the bass combs wide and slow, the mid finer and
// faster, the treble a fine tooth. Each kick is one more pass of the comb, a
// sharp new fold through the bath. The veins are the contours of the folded
// field, coloured by the accents, so the sheet is the music made visible as a
// marbled page.

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Cheap value noise over the plane, 0..1, for the bath's soft mottling.
fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453123);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));

    // the comb: successive passes fold the sheet, each band a different tooth
    var q = p * 1.6;
    q.x = q.x + (0.5 + 0.5 * u.bass) * sin(q.y * 1.9 + t * 0.31);
    q.y = q.y + (0.35 + 0.35 * u.mid) * sin(q.x * 2.1 + t * 0.23);
    q.x = q.x + (0.25 + 0.4 * u.treb) * sin(q.y * 3.4 - t * 0.17);
    q.x = q.x + kick * 0.9 * sin(q.y * 7.0 + t * 1.3);

    // the veins: the contours of the folded field, a few pixels wide
    let m = sin(q.x * 5.0 + 1.5 * sin(q.y * 0.8 + t * 0.05));
    let vein = 1.0 - smoothstep(0.03, 0.16, abs(m));

    // the bath: a soft wash of the accents, mottled a little by the size
    let mottle = noise(p * 3.0 + vec2<f32>(t * 0.05, t * 0.03));
    let bath = mix(
        mix(u.accents[0], u.accents[1], smoothstep(-0.5, 0.5, p.y + 0.2 * mottle)),
        u.accents[2],
        0.35 * smoothstep(-0.5, 0.5, p.x + 0.2 * (mottle - 0.5)));

    // veins coloured by their place in the fold, deepened toward the hot accent
    let line_col = gradient(0.3 + q.y * 0.8 + m * 0.1);
    var rgb = mix(bath * 0.55, line_col, vein * (0.7 + 0.4 * kick));
    // the bath brightens on the kick and glows a touch with the mid
    rgb = rgb * (0.8 + 0.25 * kick) + u.accents[1] * (0.06 * u.mid);
    return vec4<f32>(rgb * u.fade, u.fade);
}
