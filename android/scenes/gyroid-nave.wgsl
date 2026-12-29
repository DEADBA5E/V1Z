// native/gyroid-nave: a flight down Schoen's gyroid, colored through the
// three accent colors.
//
// The gyroid is the level set G = 0 of
//     G(p) = sin x cos y + sin y cos z + sin z cos x,
// a triply periodic minimal surface: mean curvature zero everywhere, no
// straight lines, no reflection symmetries. It splits space into two
// interpenetrating labyrinths, one left-handed and one right-handed. Schoen
// found it at NASA in 1970; nature had it first — a diblock copolymer freezes
// into it, and a green butterfly's wing scale is one in chitin.
//
// The camera holds the <111> channel (where G = 3/2, its maximum: a tunnel
// that runs the body diagonal), and the lattice itself slides past it at an
// irrational rate, wrapped on the field's 2 pi period so the flight never
// overflows f32 and never visibly repeats. A slow sway and roll give the
// parallax. The bass thickens the walls (the level value breathes), the kick
// is felt as a warmth in the air, the treble glints on grazing faces.
//
// |grad G| <= sqrt(3) everywhere, so |G|/(K sqrt(3)) is a true lower bound
// for the distance to the surface and the march below is a safe sphere
// trace, kept a further factor 0.95 inside the bound.

const TAU: f32 = 6.283185307179586;
// world units per radian of the field: a cell (2 pi) is 2 pi/K world units
const K: f32 = 3.2;
const FAR: f32 = 7.0;
const STEPS: i32 = 44;
const LIPS: f32 = 1.95;
const FOG: f32 = 0.22;
// the camera's place in the <111> channel (|G| = 3/2 there), in world units
const RO: vec3<f32> = vec3<f32>(0.2454, 0.2454, 0.2454);
// the flight direction: irrational ratios, so it never visibly repeats
const FLT: vec3<f32> = vec3<f32>(0.13, 0.17, 0.11);
// how fast the lattice slides past the camera, field-cycles a second
const SPEED: f32 = 2.0;

fn gyro(p: vec3<f32>) -> f32 {
    return sin(p.x) * cos(p.y) + sin(p.y) * cos(p.z) + sin(p.z) * cos(p.x);
}

fn gyro_grad(q: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        cos(q.x) * cos(q.y) - sin(q.z) * sin(q.x),
        cos(q.y) * cos(q.z) - sin(q.x) * sin(q.y),
        cos(q.z) * cos(q.x) - sin(q.y) * sin(q.z),
    );
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let bass = 1.0 - exp(-1.4 * u.bass);
    let level = 0.3 * (bass - 0.55);

    // the lattice slides past the camera: each axis on its own irrational
    // cycle, wrapped to [0, 2 pi) so the flight never overflows f32 and never
    // visibly starts over (the field is 2 pi periodic in each axis)
    let d = u.time * SPEED;
    let fl = vec3<f32>(fract(d * FLT.x) * TAU, fract(d * FLT.y) * TAU, fract(d * FLT.z) * TAU);

    // a slow sway around the channel's middle, and a slow roll
    let a = u.time * TAU / 240.0;
    let ro = RO + vec3<f32>(0.14 * sin(a * 1.7), 0.14 * sin(a * 1.3 + 1.0), 0.14 * sin(a * 1.1 + 2.0));
    let fwd = normalize(vec3<f32>(1.0, 1.0, 1.0) + vec3<f32>(0.10 * sin(a * 0.9 + 0.5), 0.10 * sin(a * 0.7 + 2.0), 0.0));
    let roll = 0.25 * sin(a * 0.8);
    let sright = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let right = sright * cos(roll) + cross(fwd, sright) * sin(roll);
    let up = cross(right, fwd);
    let px = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.0 * aspect, 2.0);
    let rd = normalize(fwd * 0.9 + right * px.x + up * px.y);

    // sphere trace the zero set; the fog along the ray is gathered only over
    // the channel's own depth (airlight), not to the march's far plane
    var t = 0.0;
    var glow = 0.0;
    var hit = false;
    var p = ro;
    for (var i = 0; i < STEPS; i = i + 1) {
        p = ro + rd * t;
        let f = gyro(p * K - fl) - level;
        let d = abs(f) / (K * LIPS);
        glow = glow + exp(-2.6 * abs(f)) * max(d, 0.02);
        let eps = 0.0006 + 0.0013 * t;
        if (d < eps) {
            hit = true;
            break;
        }
        t = t + min(d * 0.95, 0.55);
        if (t > FAR) {
            break;
        }
    }
    let fog_amt = 1.0 - exp(-FOG * min(t, 1.8));

    let fogc = u.accents[0] * 0.11 + u.accents[1] * 0.05;
    var col = fogc * fog_amt;
    if (hit) {
        var n = normalize(gyro_grad(p * K - fl));
        if (dot(n, rd) > 0.0) {
            n = -n;
        }
        let key = normalize(vec3<f32>(0.45, 0.75, 0.35));
        // half-Lambert wrap: the one bounce, folded into the key
        let dif = pow(0.5 + 0.5 * dot(n, key), 1.4);
        let rim = pow(clamp(1.0 + dot(n, rd), 0.0, 1.0), 2.0);
        let spec = pow(max(dot(reflect(rd, n), key), 0.0), 24.0) * (0.2 + 0.5 * u.treb);
        var surf = mix(u.accents[0] * 0.75, u.accents[1], dif);
        surf = surf + u.accents[2] * (0.45 * rim + spec);
        col = mix(surf, fogc * 1.6, fog_amt);
    }
    col = col + u.accents[2] * (glow * 0.16) + u.accents[1] * (glow * 0.05);

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    col = col * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    // the treble adds a faint sparkle to the glow
    col = col + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(col * u.fade, u.fade);
}
