// native/crystal-hopper: a hopper crystal of salt, the shape halite grows
// when its edges run ahead of its faces. A crystal fed fastest at its
// corners leaves its face centers behind, and the face becomes a staircase
// of square terraces stepping down to a well — the hopper of a salt
// crystal, drawn here from above: nested square frames, each a step of one
// unit cell down, lit on the side the light comes round to.
//
// The crystal turns slowly on an irrational rate; the kick sends a new
// step running out from the heart (growth is fastest there, where the
// brine is freshest); the bass sinks the well deeper; the treble glints
// the treads' edges.

// Chebyshev distance: |p|_inf, the L-inf "circle" — a square, which is why
// the crystal grows in squares at all.
fn cheby(p: vec2<f32>) -> f32 {
    return max(abs(p.x), abs(p.y));
}

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // the crystal turns, never on a whole turn's ratio
    let ang = u.time * 0.033;
    let ca = cos(ang);
    let sa = sin(ang);
    p = vec2<f32>(ca * p.x - sa * p.y, sa * p.x + ca * p.y);

    // the staircase down: Chebyshev rings, one step per unit cell
    let d = cheby(p);
    let step_h = 0.055;
    // the bass deepens the well (steeper steps), never reversing it
    let depth = d / (step_h * (1.0 - 0.25 * u.bass));
    let level = floor(depth);
    let tread = fract(depth);

    // the kick: a new ring runs outward from the heart
    let beat = fract(u.beat);
    let ring = exp(-10.0 * abs(d - beat * 0.85)) * exp(-4.0 * beat);

    // lighting: a lamp from one side; the riser between treads faces round
    // the square, so each side takes the light by its own facing
    let facing = atan2(p.y, p.x);
    let lamp = u.time * 0.061;
    let lit = 0.5 + 0.5 * cos(facing - lamp);
    // the riser's share of the tread
    let riser = smoothstep(0.82, 0.86, tread);
    let face = 1.0 - smoothstep(0.86, 0.90, tread);

    // the salt: the palette darkened into the depths, iced on the treads
    var rgb = gradient(0.23 + level * 0.045);
    let depthshade = exp(-level * 0.22);
    rgb = rgb * (0.16 + 0.62 * depthshade);
    // treads catch the light; risers shade it by their facing
    rgb = rgb * (0.70 + 0.52 * lit);
    rgb = rgb * (1.0 - 0.50 * riser * face * (1.0 - lit));

    // the growth ring and the well's own glow
    rgb = rgb + u.accents[1] * (0.55 * ring * (0.3 + 0.7 * depthshade));
    rgb = rgb + u.accents[0] * (0.05 * depthshade * depthshade);

    // glints along the tread edges, up with the treble
    let edge = smoothstep(0.84, 0.88, tread) * (1.0 - smoothstep(0.90, 0.95, tread));
    rgb = rgb + u.accents[2] * (0.30 * u.treb * edge);

    // beyond the crystal: the dark brine
    let out_ = smoothstep(0.80, 0.86, d);
    rgb = mix(rgb, u.accents[0] * 0.035, out_);

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.88 + 0.22 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
