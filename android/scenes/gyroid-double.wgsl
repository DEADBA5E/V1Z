// native/gyroid-double: the double gyroid — Schoen's gyroid's two
// interpenetrating labyrinths, each in its own accent, colored through the
// three accent colors.
//
// The gyroid's level set G = 0 is a wall that splits space into two
// congruent channel systems, one left-handed and one right-handed, each the
// other's mirror twin, intertwined and nowhere touching: the phase that
// diblock copolymers and butterfly wing scales freeze into, one polymer in
// each labyrinth. Drawn here at |G| = 0.55 the wall is gone and the two
// labyrinths themselves stand as tube networks; every tube is tinted by
// which labyrinth it belongs to, so the weave of the twins is the picture.
//
// The camera rides the matrix — the thin slab |G| < 0.55 left where the wall
// stood — wandering the plane tangent to the surface (where G stays near 0:
// the two tangent directions hold |G| < 0.2), so the tubes of both twins
// flank it at arm's length and the twin network shows through every opening.
// The frequencies are irrational: it never repeats. The bass breathes the
// tubes' calibre, the mids drift the field, the treble glints.
//
// |grad G| <= sqrt(3), so |G|/sqrt(3) bounds the true distance and the
// march is a safe sphere trace.

const TAU: f32 = 6.283185307179586;
const K: f32 = 2.8;
const FAR: f32 = 6.0;
const STEPS: i32 = 44;
const LIPS: f32 = 1.95;
const FOG: f32 = 0.30;
// the two tangent directions at the origin (grad G = (1,1,1) there)
const T1: vec3<f32> = vec3<f32>(0.7071, -0.7071, 0.0);
const T2: vec3<f32> = vec3<f32>(0.4082, 0.4082, -0.8165);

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
    // the tubes' calibre breathes with the bass
    let level = 0.55 + 0.13 * (bass - 0.5);

    // the camera wanders the matrix plane, irrational ratios
    let a = u.time * TAU / 300.0;
    let ro = T1 * (0.30 * sin(a * 2.3)) + T2 * (0.30 * sin(a * 1.7 + 1.0));
    let fwd = normalize(T1 + T2 * (0.40 * sin(a * 0.9)) + vec3<f32>(0.0, 0.0, 0.18 * sin(a * 0.7 + 2.0)));
    let roll = 0.3 * sin(a * 0.6);
    let sright = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let right = sright * cos(roll) + cross(fwd, sright) * sin(roll);
    let up = cross(right, fwd);
    let px = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.0 * aspect, 2.0);
    let rd = normalize(fwd * 1.1 + right * px.x + up * px.y);

    var t = 0.0;
    var glow = 0.0;
    var hit = false;
    var p = ro;
    var f = 0.0;
    for (var i = 0; i < STEPS; i = i + 1) {
        p = ro + rd * t;
        f = gyro(p * K);
        // the tube walls stand at |G| = level; the camera rides the matrix
        // between them (|G| < level), so the distance is level - |G|
        let d = (level - abs(f)) / (K * LIPS);
        glow = glow + exp(-1.8 * abs(abs(f) - level)) * max(d, 0.02);
        let eps = 0.0007 + 0.0015 * t;
        if (d < eps) {
            hit = true;
            break;
        }
        t = t + min(max(d, 0.012) * 0.95, 0.55);
        if (t > FAR) {
            break;
        }
    }

    let fog_amt = 1.0 - exp(-FOG * min(t, 1.8));
    let fogc = u.accents[0] * 0.10 + u.accents[1] * 0.04;
    var col = fogc * fog_amt;
    if (hit) {
        var n = normalize(gyro_grad(p * K));
        // the twin each tube belongs to: the sign of the field on it
        let twin = 0.5 + 0.5 * sign(f);
        if (dot(n, rd) > 0.0) {
            n = -n;
        }
        let key = normalize(vec3<f32>(0.4, 0.75, 0.4));
        let dif = pow(0.5 + 0.5 * dot(n, key), 1.4);
        let spec = pow(max(dot(reflect(rd, n), key), 0.0), 22.0) * (0.15 + 0.45 * u.treb);
        let own = mix(u.accents[2], u.accents[1], twin);
        var surf = own * (0.25 + 0.85 * dif) + u.accents[0] * (0.15 * (1.0 - dif));
        surf = surf + own * spec;
        col = mix(surf, fogc * 1.6, fog_amt);
    }
    col = col + u.accents[2] * (glow * 0.10) + u.accents[1] * (glow * 0.10);

    let kick = exp(-6.0 * fract(u.beat));
    col = col * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    col = col + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(col * u.fade, u.fade);
}
