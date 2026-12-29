// native/gyroid-neovius: Neovius's surface — an endless architecture of
// walled chambers joined by round portholes, colored through the three
// accent colors.
//
// Neovius's surface (1883, the student of Schwarz who found what Schwarz
// missed) is the level set
//     N(p) = 3 (cos x + cos y + cos z) + 4 cos x cos y cos z = 0.
// Where Schwarz's P opens its tunnels wide, Neovius walls its cells in: a
// cubical honeycomb of chambers, each joining its six neighbours through a
// near-circular porthole. It is the most architectural of the periodic
// minimal surfaces, and it is drawn as architecture: the camera sits in one
// chamber while the walls and their portholes slide past on irrational
// cycles, and the one light — a single orbiting key, the show's one bounce —
// sweeps the vaults; the mids carry the fog from haze to dark.
//
// |grad N| <= 7 (each component is -sin x (3 + 4 cos y cos z)), so the field
// is marched divided by four and |N/4|/1.9 bounds the true distance: a safe
// sphere trace.

const TAU: f32 = 6.283185307179586;
const K: f32 = 2.6;
const FAR: f32 = 6.5;
const STEPS: i32 = 44;
const LIPS: f32 = 1.9;
const FOG: f32 = 0.26;
// the middle of a chamber, N/4 = 13/4 there
const RO: vec3<f32> = vec3<f32>(0.0, 0.0, 0.0);
const FLT: vec3<f32> = vec3<f32>(0.13, 0.17, 0.11);
const SPEED: f32 = 2.0;

fn neo(q: vec3<f32>) -> f32 {
    let c = cos(q);
    return (3.0 * (c.x + c.y + c.z) + 4.0 * c.x * c.y * c.z) * 0.25;
}

fn neo_grad(q: vec3<f32>) -> vec3<f32> {
    let s = sin(q);
    let c = cos(q);
    return -0.25 * vec3<f32>(
        s.x * (3.0 + 4.0 * c.y * c.z),
        s.y * (3.0 + 4.0 * c.z * c.x),
        s.z * (3.0 + 4.0 * c.x * c.y),
    );
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let bass = 1.0 - exp(-1.4 * u.bass);
    let level = 0.22 * (bass - 0.55);

    let d = u.time * SPEED;
    let fl = vec3<f32>(fract(d * FLT.x) * TAU, fract(d * FLT.y) * TAU, fract(d * FLT.z) * TAU);

    let a = u.time * TAU / 240.0;
    let ro = RO + vec3<f32>(0.14 * sin(a * 1.9), 0.14 * sin(a * 1.4 + 1.0), 0.14 * sin(a * 1.2 + 2.0));
    let fwd = normalize(vec3<f32>(1.0, 0.12 * sin(a * 0.9 + 0.5), 0.12 * sin(a * 0.7 + 2.0)));
    let roll = 0.18 * sin(a * 0.7);
    let sright = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let right = sright * cos(roll) + cross(fwd, sright) * sin(roll);
    let up = cross(right, fwd);
    let px = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.0 * aspect, 2.0);
    let rd = normalize(fwd * 1.0 + right * px.x + up * px.y);

    // the one light, orbiting the halls slowly
    let la = u.time * TAU / 180.0;
    let key = normalize(vec3<f32>(sin(la), 0.55 + 0.3 * sin(la * 0.7), cos(la)));
    // the mids carry the air from haze to dark
    let fogd = FOG * (0.6 + 0.8 * clamp(u.mid * 0.55, 0.0, 1.0));

    var t = 0.0;
    var glow = 0.0;
    var hit = false;
    var p = ro;
    for (var i = 0; i < STEPS; i = i + 1) {
        p = ro + rd * t;
        let f = neo(p * K - fl) - level;
        let d2 = abs(f) / (K * LIPS);
        glow = glow + exp(-3.4 * abs(f)) * max(d2, 0.02);
        let eps = 0.0010 + 0.0017 * t;
        if (d2 < eps) {
            hit = true;
            break;
        }
        t = t + min(d2 * 0.95, 0.6);
        if (t > FAR) {
            break;
        }
    }

    let fog_amt = 1.0 - exp(-fogd * min(t, 2.0));
    let fogc = u.accents[0] * 0.08 + u.accents[2] * 0.05;
    var col = fogc * fog_amt;
    if (hit) {
        let q = p * K - fl;
        var n = -normalize(neo_grad(q));
        if (dot(n, rd) > 0.0) {
            n = -n;
        }
        let dif = pow(0.5 + 0.5 * dot(n, key), 1.2);
        let spec = pow(max(dot(reflect(rd, n), key), 0.0), 30.0) * (0.2 + 0.4 * u.treb);
        // the vaults in the mid accent, their shadowed sides in the cool one
        var surf = mix(u.accents[0] * 0.5, u.accents[1] * 0.85, dif);
        surf = surf + u.accents[2] * spec;
        col = mix(surf, fogc * 1.6, fog_amt);
    }
    // the portholes burn a little: the near-wall inscatter
    col = col + u.accents[2] * (glow * 0.22) + u.accents[1] * (glow * 0.06);

    let kick = exp(-6.0 * fract(u.beat));
    col = col * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    col = col + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(col * u.fade, u.fade);
}
