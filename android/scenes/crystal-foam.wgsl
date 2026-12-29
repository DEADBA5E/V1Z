// native/crystal-foam: a soap foam, the froth water makes when it tries to
// hold the least surface it can. Three films always meet at 120 degrees
// along a Plateau border, and the borders always join in threes — Plateau's
// rules, drawn here from the Voronoi diagram of a drifting set of seeds,
// with the borders rounded the way surface tension rounds them (the channel
// widens as a junction comes near, which is what (F3 - F2) small means).
//
// The films themselves shimmer with thin-film interference: the palette's
// accents cycle across each bubble by its thickness, which never repeats
// because the whole froth drifts on irrational ratios. The bass presses the
// borders wider (the foam drains faster when the music hits), the kick
// brightens the films' skins, the treble adds glints.

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn hash2(p: vec2<i32>) -> vec2<f32> {
    var q = vec2<u32>(bitcast<u32>(p.x), bitcast<u32>(p.y));
    q = q * vec2<u32>(1664525u, 1013904223u) + vec2<u32>(1013904223u, 1664525u);
    q = q ^ (q >> vec2<u32>(16u));
    q = q * vec2<u32>(1664525u, 1013904223u);
    return vec2<f32>(q) * (1.0 / 4294967296.0);
}

fn hash1(p: vec2<i32>) -> f32 {
    let h = hash2(p);
    return fract(h.x * 7.13 + h.y * 3.71);
}

fn site(cell: vec2<i32>, t: f32) -> vec2<f32> {
    let h = hash2(cell);
    let a = t * (0.0197 + 0.014 * h.x) + h.y * 6.2832;
    let b = t * (0.0271 - 0.011 * h.y) + h.x * 6.2832;
    return vec2<f32>(f32(cell.x), f32(cell.y)) + vec2<f32>(0.5)
        + 0.38 * vec2<f32>(sin(a) + 0.3 * sin(b * 1.419), cos(b) + 0.3 * cos(a * 0.683));
}

// F1, F2-F1, F3-F2, and the film's own hash at p.
fn foam(p: vec2<f32>) -> vec4<f32> {
    let base = vec2<i32>(floor(p));
    var f1: f32 = 8.0;
    var f2: f32 = 8.0;
    var f3: f32 = 8.0;
    var id: f32 = 0.0;
    for (var dy = -1; dy <= 1; dy = dy + 1) {
        for (var dx = -1; dx <= 1; dx = dx + 1) {
            let c = base + vec2<i32>(dx, dy);
            let s = site(c, u.time);
            let d = length(p - s);
            if (d < f1) {
                f3 = f2;
                f2 = f1;
                f1 = d;
                id = hash1(c);
            } else if (d < f2) {
                f2 = d;
            } else if (d < f3) {
                f3 = d;
            }
        }
    }
    return vec4<f32>(f1, f2 - f1, f3 - f2, id);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p = p + vec2<f32>(u.time * 0.0057, u.time * 0.0091);
    // the whole froth breathes with the bass
    p = p * (7.5 * (1.0 - 0.06 * u.bass));

    let f = foam(p);
    let f1 = f.x;
    let to_border = f.y;    // F2 - F1: distance to the film's edge
    let to_junction = f.z;  // F3 - F2: small near a triple point
    let id = f.w;

    // A Plateau border: narrow along the film, swelling where a junction is
    // near — surface tension rounds the channel exactly this way. The bass
    // drains the films and fattens every channel.
    let drain = 1.0 + 0.8 * u.bass;
    let w = (0.030 + 0.10 * exp(-to_junction * 3.5)) * drain;
    let border = 1.0 - smoothstep(w * 0.25, w, to_border);

    // The film's skin: thin-film interference. Thickness varies from bubble
    // to bubble and drifts across each, so the accents cycle and never sit.
    let thick = id * 5.1 + f1 * 1.9 + u.time * 0.043;
    var rgb = gradient(thick * 0.21);
    // a dome of light in the middle of each film
    let dome = clamp(1.0 - f1 * f1 * 0.55, 0.0, 1.0);
    rgb = rgb * (0.14 + 0.78 * dome * dome);

    // The channel is nearly black, with a thin bright line of film light
    // caught where the channel walls turn into it.
    rgb = rgb * (1.0 - 0.93 * border);
    let kick = exp(-6.0 * fract(u.beat));
    let lip = smoothstep(w, w * 1.2, to_border) * (1.0 - smoothstep(w * 1.2, w * 1.9, to_border));
    rgb = rgb + u.accents[0] * (0.28 * lip * (0.4 + 0.6 * kick));

    // the kick tightens the films' skins; the treble glints on the borders
    rgb = rgb * (0.84 + 0.28 * kick);
    rgb = rgb + u.accents[2] * (0.24 * u.treb * border * border);
    return vec4<f32>(rgb * u.fade, u.fade);
}
