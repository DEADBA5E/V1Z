// native/weave-knit: stockinette, the face of a knitted jersey, colored
// through the three accent colors.
//
// A knitted stitch is one loop of yarn pulled through the loop below: a
// teardrop. Row on row they stack into the V's of stockinette, each V the
// legs of one loop. The loop is drawn as a parametric curve the knitting
// machine draws: two arcs for the legs, a semicircle for the head, the
// feet tucked under the row above. Every stitch is one evaluation — an
// SDF over three arcs — and the rows interlock truly: each row's feet
// pass through the row below's head.
//
// The fabric is alive: it slides on itself on irrational ratios, the rows
// sway (a knitted fabric is never still on the body), the mid loosens the
// gauge and the kick pulls it snug for a beat. It never ends.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    return mix(u.accents[i % 3u], u.accents[(i + 1u) % 3u], smoothstep(0.0, 1.0, f));
}

fn sd_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-9), 0.0, 1.0);
    return length(pa - ba * h);
}

// One stitch at the origin, legs open downward: two arcs for the legs and
// a small arc for the head where the needle took it. Local units: the
// stitch is 1 wide, ~1.2 tall.
fn stitch(p: vec2<f32>) -> f32 {
    // the legs: from the head (0, 0.25) out and down to the feet at
    // (+-0.42, -0.55), bowed out — an arc is approximated by its chord's
    // distance with a bow term; the true SDF is the min over two segments
    // per leg, a cheap bend.
    let head = vec2<f32>(0.0, 0.28);
    let knee_l = vec2<f32>(-0.30, -0.12);
    let foot_l = vec2<f32>(-0.40, -0.52);
    let knee_r = vec2<f32>(0.30, -0.12);
    let foot_r = vec2<f32>(0.40, -0.52);
    var d = sd_seg(p, head, knee_l);
    d = min(d, sd_seg(p, knee_l, foot_l));
    d = min(d, sd_seg(p, head, knee_r));
    d = min(d, sd_seg(p, knee_r, foot_r));
    // the head's loop: a half-ring under the crown
    d = min(d, abs(length(p - vec2<f32>(0.0, 0.30)) - 0.14));
    return d;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));

    // the fabric slides on itself, irrational
    p = p + vec2<f32>(0.0131 * t, 0.0097 * t);

    // the gauge: stitches across the height; the kick snugs the fabric
    let gauge = 12.0 + 2.5 * u.mid + 1.2 * kick;
    let g = p * gauge;
    let row = floor(g.y);
    // the rows sway, each a little out of phase — the fabric breathes
    let sway = 0.10 * sin(0.9 * t + row * 0.7) * (0.4 + 0.6 * u.bass);
    let gx = g.x + sway + 0.5 * (fract(row * 0.5) * 2.0 - 0.5); // alternate rows offset half a stitch
    let stitch_id = floor(gx);
    let f = vec2<f32>(gx - stitch_id, g.y - row) - vec2<f32>(0.5, 0.45);

    // the stitch and its neighbours above and below (the rows interlock)
    let sc = vec2<f32>(1.0, 1.0 / 1.2);
    var d = stitch(f * sc);
    d = min(d, stitch((f + vec2<f32>(0.0, 1.0)) * sc));
    d = min(d, stitch((f - vec2<f32>(0.0, 1.0)) * sc));
    d = d / gauge;

    // the yarn: a cord with a lit crown and a dark rim
    let w = (0.16 + 0.03 * u.mid) / gauge;
    let aa = 1.7 / u.resolution.y;
    let on = 1.0 - smoothstep(w - aa, w + aa, d);
    let crown = sqrt(clamp(1.0 - (d / w) * (d / w), 0.0, 1.0));
    // colour runs along the row: one yarn across, its colour cycling slowly
    let hue = gradient(row * 0.021 + 0.012 * t + stitch_id * 0.003);
    var rgb = u.accents[2] * 0.04 + vec3<f32>(0.010);
    rgb = rgb + hue * (on * (0.22 + 0.78 * crown));
    // the kick is a tug on the yarn, not a flash
    rgb = rgb * (0.80 + 0.30 * kick);
    rgb = rgb + u.accents[1] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
