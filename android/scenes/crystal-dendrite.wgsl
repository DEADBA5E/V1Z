// native/crystal-dendrite: a snow crystal grown the way snow grows — a
// six-fold dendrite. Ice's hexagonal symmetry makes every arm the same,
// and the corners of a growing hexagon stick out into the wettest air, so
// they grow fastest and sprout side branches at 60 degrees, which sprout
// their own: a dendrite, drawn here as an exact distance field, the six
// arms laid down explicitly and each given two levels of self-similar side
// branching.
//
// Nothing is simulated: the whole crystal is a closed-form SDF, so it is
// crisp at any size. It turns on an irrational rate so its attitude never
// repeats; the bass grows it a little; the kick sends a bright pulse of
// growth out along the arms; the treble sets frost on the air around it.

const PI: f32 = 3.14159265;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Distance from p to the segment a..b.
fn seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-6), 0.0, 1.0);
    return length(pa - ba * h);
}

// One arm in its own frame: the backbone lies along +x, side branches
// sprout at 60 degrees on both sides, and each side branch sprouts its own
// smaller pair. Widths taper toward the tips, as real dendrites do.
fn one_arm(q: vec2<f32>, L: f32) -> f32 {
    let c = cos(PI / 3.0);
    let s = sin(PI / 3.0);
    // backbone: a rib that thins from the heart to the tip
    let w = mix(0.050 * L, 0.010 * L, clamp(q.x / L, 0.0, 1.0));
    var d = seg(q, vec2<f32>(0.0, 0.0), vec2<f32>(L, 0.0)) - w;
    // side branches, shorter and thinner the further out they sit
    for (var i = 1; i <= 4; i = i + 1) {
        let t = f32(i) / 5.0;
        let bx = L * t;
        let bl = L * (0.30 - 0.13 * t);
        let bw = w * (0.55 - 0.20 * t);
        let at = vec2<f32>(bx, 0.0);
        // the two branches at +60 and -60 degrees
        d = min(d, seg(q, at, at + vec2<f32>(c, s) * bl) - bw);
        d = min(d, seg(q, at, at + vec2<f32>(c, -s) * bl) - bw);
        // each side branch sprouts its own pair, parallel to the backbone
        let t1 = at + vec2<f32>(c, s) * bl * 0.62;
        let t2 = at + vec2<f32>(c, -s) * bl * 0.62;
        let bl2 = bl * 0.5;
        d = min(d, seg(q, t1, t1 + vec2<f32>(1.0, 0.0) * bl2) - bw * 0.8);
        d = min(d, seg(q, t1, t1 + vec2<f32>(c, -s) * bl2) - bw * 0.8);
        d = min(d, seg(q, t2, t2 + vec2<f32>(1.0, 0.0) * bl2) - bw * 0.8);
        d = min(d, seg(q, t2, t2 + vec2<f32>(c, s) * bl2) - bw * 0.8);
    }
    return d;
}

// The full six-armed dendrite, laid down arm by arm.
fn dendrite(p: vec2<f32>, L: f32) -> f32 {
    var d: f32 = 1e9;
    for (var k = 0; k < 6; k = k + 1) {
        let a = f32(k) * PI / 3.0;
        let ca = cos(a);
        let sa = sin(a);
        let q = vec2<f32>(ca * p.x + sa * p.y, -sa * p.x + ca * p.y);
        d = min(d, one_arm(q, L));
    }
    return d;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);

    // the crystal turns slowly on a rate that never repeats
    let ang = u.time * 0.11;
    let ca = cos(ang);
    let sa = sin(ang);
    p = vec2<f32>(ca * p.x - sa * p.y, sa * p.x + ca * p.y);

    // it breathes with the bass, never shrinking back past where it was
    let size = 0.46 * (1.0 + 0.14 * u.bass);
    let d = dendrite(p, size);
    let r = length(p);

    // the air the crystal grows from: a dark field of the cool accent,
    // faintly faceted by the crystal's own six-fold symmetry far out
    let ang_raw = atan2(p.y, p.x);
    let m = ang_raw - (PI / 3.0) * floor(ang_raw / (PI / 3.0));
    let fold_angle = m - PI / 6.0;
    let frost = 0.5 + 0.5 * sin(fold_angle * 12.0 + r * 30.0);
    var rgb = u.accents[0] * (0.030 + 0.035 * frost * exp(-r * 2.5));

    // the crystal's body, iced toward its heart
    let body = 1.0 - smoothstep(-0.006, 0.012, d);
    // a rim of frost at the growing edge
    let rim = exp(-abs(d) * 70.0);

    // the crystal, tinted through the palette from its heart to its tips
    let tint = clamp(r / size, 0.0, 1.0);
    let ice = gradient(0.13 + tint * 0.85);
    rgb = rgb + ice * (body * (0.62 + 0.36 * (1.0 - tint)));

    // the growing edge: a hot rim that the kick sends running outward
    let beat = fract(u.beat);
    let pulse = exp(-9.0 * abs(r / max(size, 0.001) - beat));
    let kick = exp(-5.0 * beat);
    rgb = rgb + u.accents[1] * (rim * (0.30 + 0.90 * pulse * kick));

    // faceted glints on the arms, brought up by the treble
    let facet = body * (0.5 + 0.5 * sin(p.y * 110.0 + p.x * 70.0));
    rgb = rgb + u.accents[2] * (0.18 * u.treb * facet * (1.0 - tint));

    // the whole crystal breathes with the kick, felt not flashed
    rgb = rgb * (0.90 + 0.18 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
