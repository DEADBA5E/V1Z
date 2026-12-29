// native/optics-kaleidoscope: a two-mirror kaleidoscope — the dihedral cell
// of two plane mirrors meeting at a real angle, 30 degrees, giving twelve
// images of whatever drifts between them.
//
// The geometry is the mirror geometry, not a pattern: a point at polar angle
// th is folded by reflection into the wedge [0, pi/6] (th -> th mod 2a,
// mirrored past a), and what lives in the wedge is drawn once and appears in
// all twelve sectors, mirrored alternately, exactly as a kaleidoscope shows
// one tumble of beads twelve ways. The fold is the dihedral group D6.
//
// What tumbles: a handful of beads, each riding its own incommensurate orbit
// inside the wedge, a faint foil shimmer on the mirrors, and the mirror lines
// themselves catching the treble. The kick sends the beads sliding outward
// along the radius, the bass opens their glow, the treble shimmers the
// mirror lines. The whole cell turns slowly on an irrational rate, so it
// never repeats and never starts over.

const WEDGE: f32 = 0.5235987755982988; // pi/6: two mirrors at 30 degrees

// A cheap hash of a number to 0..1, for bead variety.
fn hash(x: f32) -> f32 {
    return fract(sin(x) * 43758.5453);
}

// One bead in the wedge: a soft point of light.
fn bead(r: f32, th: f32, gr: f32, gth: f32, size: f32) -> f32 {
    let dr = r - gr;
    let da = (th - gth) * r;
    return exp(-(dr * dr + da * da) / (size * size));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0);
    // the cell turns slowly, forever, and the kick rides the beads outward
    let kick = exp(-4.0 * fract(u.beat));
    let rot = u.time * 0.031;
    let c = cos(rot);
    let s = sin(rot);
    let pr = vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
    let r = length(pr);
    var th = atan2(pr.y, pr.x);

    // the mirror fold: wrap into [0, 2*WEDGE), reflect the top half down
    var t2 = fract(th / (2.0 * WEDGE)) * (2.0 * WEDGE);
    if (t2 > WEDGE) {
        t2 = 2.0 * WEDGE - t2;
    }

    // deep ground: the dark tube of the scope, tinted with the cool accent
    var rgb = u.accents[0] * 0.04;

    // the beads: incommensurate orbits, kept inside the wedge
    for (var i = 0; i < 9; i = i + 1) {
        let fi = f32(i);
        let hr = hash(fi * 1.37 + 0.13);
        let ha = hash(fi * 2.71 + 0.77);
        let hc = hash(fi * 3.11 + 0.91);
        let hf1 = hash(fi * 5.03 + 0.31);
        let hf2 = hash(fi * 7.17 + 0.53);
        let gr = 0.16 + 0.50 * hr
            + 0.10 * sin(u.time * (0.21 + 0.30 * hf1) + hf2 * 6.283)
            + 0.07 * kick;
        let gth = WEDGE * (0.5 + 0.72 * (ha - 0.5)
            + 0.22 * sin(u.time * (0.17 + 0.24 * hf2) + hf1 * 6.283));
        let gthc = clamp(gth, 0.03, WEDGE - 0.03);
        let sz = 0.030 + 0.040 * hc + 0.018 * u.bass;
        let b = bead(r, t2, gr, gthc, sz);
        // color walks the three accents by hc
        let col = select(
            mix(u.accents[0], u.accents[1], hc * 2.0),
            mix(u.accents[1], u.accents[2], (hc - 0.5) * 2.0),
            hc > 0.5);
        rgb = rgb + col * b;
        // the bead's light pooled where beads overlap
        rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * (0.05 * b * b);
    }

    // a faint foil shimmer across the whole cell
    let foil = 0.5 + 0.5 * sin(r * 21.0 - u.time * 0.6 + 3.0 * t2);
    rgb = rgb + u.accents[1] * (0.030 * foil * (0.5 + 0.5 * u.treb));

    // the mirror lines themselves catch the treble
    let edge = min(t2, WEDGE - t2);
    rgb = rgb + u.accents[2] * (0.05 * exp(-edge * r * 46.0) * (0.6 + 0.5 * u.treb));

    // the tube's rim: a soft circle falloff
    let rim = 1.0 - smoothstep(0.74, 0.98, r);
    rgb = rgb * rim;
    return vec4<f32>(rgb * u.fade, u.fade);
}
