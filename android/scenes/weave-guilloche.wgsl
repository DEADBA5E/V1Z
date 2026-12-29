// native/weave-guilloche: the lathe's rosette, colored through the three
// accent colors.
//
// A guilloche is the curve an ornamental lathe cuts: the work turns while a
// rosette (a cam) rocks the tool. In polar coordinates the line is
//     theta = t,  r = R0 + A cos(N t) + B cos(M t),
// one parametric curve winding forever: the N-lobed rosette's wave, with a
// slower M-fold wave on top. N=12 and M=5 are coprime, so the curve closes
// only after a full turn of 2 pi against itself, and the line crosses and
// recrosses into the dense moire a banknote wears.
//
// The line is drawn by its distance: the curve is r = f(theta), so a pixel
// at (rho, phi) is |rho - f(phi)| from it (near enough, away from the
// centre, where the line's slope is small against the radius). The engine
// turns forever (theta = phi - speed * time), so the rose spins without
// end; the bass is the tool's pressure, deepening the cut; the kick rocks
// the rosette harder for a beat.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    return mix(u.accents[i % 3u], u.accents[(i + 1u) % 3u], smoothstep(0.0, 1.0, f));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let rho = length(p);
    let phi = atan2(p.y, p.x);
    let t = u.time;

    let bass = u.bass;
    let kick = exp(-6.0 * fract(u.beat));

    // The engine: the work turns at a steady rate, the pattern counter-
    // rotates slowly so the eye can follow the line.
    let th = phi + 0.11 * t;

    // The rosette: 12 lobes, a 5-fold wave riding them, and the kick adds
    // a beat of extra rock. The centre distance breathes with the bass.
    let R0 = 0.335 + 0.028 * sin(0.019 * t * TAU) + 0.020 * bass;
    let A = 0.052 * (1.0 + 0.35 * bass) * (1.0 + 0.5 * kick);
    let B = 0.021 * (1.0 + 0.3 * u.mid);
    let f = R0 + A * cos(12.0 * th) + B * cos(5.0 * th + 1.7);

    // Two more turns of the same lathe at other speeds: a guilloche is
    // never one line. Each is its own accent.
    let f2 = R0 * 0.72 + A * 0.8 * cos(12.0 * th + 2.1) - B * cos(7.0 * th);
    let f3 = R0 * 1.30 + A * 0.6 * cos(9.0 * th - 0.8) + B * 1.4 * cos(4.0 * th + 0.4);

    // Distance to each line, with the line's slope taken out: away from the
    // centre the curve is nearly a circle, and dr/dtheta folds the radial
    // distance down into the true one.
    let d1 = abs(rho - f);
    let d2 = abs(rho - f2);
    let d3 = abs(rho - f3);
    // the slope correction: |dr/dtheta| large means the radial guess overreads
    let s1 = inverseSqrt(1.0 + pow(12.0 * A * sin(12.0 * th) + 5.0 * B * sin(5.0 * th + 1.7), 2.0) * 4.0);

    // line width: finer at the rim (the lathe's line is even in millimetres,
    // and the rim is more millimetres across)
    let lw = 0.0035 + 0.0015 * u.treb;
    let aa = 1.6 / u.resolution.y;
    let l1 = 1.0 - smoothstep(lw - aa, lw + aa, d1 * s1);
    let l2 = 1.0 - smoothstep(lw - aa, lw + aa, d2 * s1);
    let l3 = 1.0 - smoothstep(lw - aa, lw + aa, d3);

    // the plate: near-black, warmed by the cool accent
    var rgb = u.accents[2] * (0.035 + 0.02 * rho) + vec3<f32>(0.008);
    // the cuts: three passes of the tool, one accent each, brightest at
    // the groove's heart
    rgb = rgb + u.accents[0] * (l1 * (0.55 + 0.35 * kick));
    rgb = rgb + u.accents[1] * (l2 * 0.60);
    rgb = rgb + u.accents[2] * (l3 * 0.42);
    // the whole plate shivers on the kick, felt not flashed
    rgb = rgb * (0.80 + 0.30 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
