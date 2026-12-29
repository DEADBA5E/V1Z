// native/gyroid-diamond: Schwarz's Diamond surface as a dark cathedral,
// colored through the three accent colors.
//
// Schwarz D is the level set D = 0 of
//     D(p) = sin x sin y sin z + sin x cos y cos z
//          + cos x sin y cos z + cos x cos y sin z,
// the minimal surface of the diamond lattice: two interpenetrating
// tetrahedral networks, the twin of the gyroid (same Bonnet family, turned
// all the way to its flat point). Where the gyroid is all handed spirals,
// the diamond is vaulted halls: this scene keeps the walls near-black and
// lets the fog carry the light, so the structure arrives as silhouette and
// rim, hall after hall out of the dark.
//
// The camera holds the <111> junction (where |D| = sqrt 2, its maximum) and
// the lattice slides past it at an irrational rate, wrapped on the field's
// 2 pi period: the tetrahedral junctions flow toward the camera forever and
// never repeat. The mids breathe the fog's density, the bass deepens the
// halls, the kick is a warmth rising through the fog.
//
// |grad D| <= sqrt(3) (each component is cos x cos(y-z) - sin x sin(y+z),
// bounded by sqrt 2, and the three never peak together), so |D|/(K sqrt 3)
// is a true lower bound and the march is a safe sphere trace.

const TAU: f32 = 6.283185307179586;
const K: f32 = 2.8;
const FAR: f32 = 7.0;
const STEPS: i32 = 44;
const LIPS: f32 = 2.1;
// the camera's place in the <111> junction (|D| = sqrt 2 there)
const RO: vec3<f32> = vec3<f32>(0.2805, 0.2805, 0.2805);
const FLT: vec3<f32> = vec3<f32>(0.13, 0.17, 0.11);
const SPEED: f32 = 2.0;

fn dia(q: vec3<f32>) -> f32 {
    return sin(q.x) * sin(q.y) * sin(q.z) + sin(q.x) * cos(q.y) * cos(q.z)
         + cos(q.x) * sin(q.y) * cos(q.z) + cos(q.x) * cos(q.y) * sin(q.z);
}

fn dia_grad(q: vec3<f32>) -> vec3<f32> {
    return vec3<f32>(
        cos(q.x) * cos(q.y - q.z) - sin(q.x) * sin(q.y + q.z),
        cos(q.y) * cos(q.z - q.x) - sin(q.y) * sin(q.z + q.x),
        cos(q.z) * cos(q.x - q.y) - sin(q.z) * sin(q.x + q.y),
    );
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let bass = 1.0 - exp(-1.4 * u.bass);
    let level = 0.30 * (bass - 0.55);

    let d = u.time * SPEED;
    let fl = vec3<f32>(fract(d * FLT.x) * TAU, fract(d * FLT.y) * TAU, fract(d * FLT.z) * TAU);

    let a = u.time * TAU / 240.0;
    let ro = RO + vec3<f32>(0.16 * sin(a * 1.9), 0.16 * sin(a * 1.4 + 1.0), 0.16 * sin(a * 1.2 + 2.0));
    let fwd = normalize(vec3<f32>(1.0, 1.0, 1.0) + vec3<f32>(0.10 * sin(a * 0.8 + 0.5), 0.10 * sin(a * 0.6 + 2.0), 0.0));
    let roll = 0.22 * sin(a * 0.9);
    let sright = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let right = sright * cos(roll) + cross(fwd, sright) * sin(roll);
    let up = cross(right, fwd);
    let px = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.0 * aspect, 2.0);
    let rd = normalize(fwd * 0.95 + right * px.x + up * px.y);

    // the mids thin and thicken the air itself
    let fogd = 0.22 + 0.18 * clamp(u.mid * 0.55, 0.0, 1.0);

    var t = 0.0;
    var glow = 0.0;
    var hit = false;
    var p = ro;
    for (var i = 0; i < STEPS; i = i + 1) {
        p = ro + rd * t;
        let f = dia(p * K - fl) - level;
        let d2 = abs(f) / (K * LIPS);
        glow = glow + exp(-2.2 * abs(f)) * max(d2, 0.02);
        let eps = 0.0010 + 0.0016 * t;
        if (d2 < eps) {
            hit = true;
            break;
        }
        t = t + min(d2 * 0.95, 0.6);
        if (t > FAR) {
            break;
        }
    }

    // luminous fog, dark structure: the inverse of a lit cave. The airlight
    // is gathered over the hall's own depth, not the march's far plane.
    let fog_amt = 1.0 - exp(-fogd * min(t, 2.2));
    let fogc = u.accents[2] * 0.32 + u.accents[0] * 0.12 + u.accents[1] * 0.08;
    var col = fogc * fog_amt;
    if (hit) {
        var n = normalize(dia_grad(p * K - fl));
        if (dot(n, rd) > 0.0) {
            n = -n;
        }
        // dark stone, but the rim and the vault light read as structure
        let key = normalize(vec3<f32>(0.5, 0.7, 0.4));
        let rim = pow(clamp(1.0 + dot(n, rd), 0.0, 1.0), 2.5);
        let dif = pow(0.5 + 0.5 * dot(n, key), 1.3);
        var surf = u.accents[0] * (0.06 + 0.18 * dif) + u.accents[1] * (0.22 * rim) + u.accents[2] * (0.45 * rim * rim);
        col = mix(surf, fogc * 1.7, fog_amt);
    }
    col = col + u.accents[2] * (glow * 0.20) + u.accents[0] * (glow * 0.06);

    let kick = exp(-6.0 * fract(u.beat));
    col = col * (0.70 + 0.40 * kick) + u.accents[2] * (0.12 * kick);
    col = col + u.accents[1] * (0.10 * u.treb * u.treb);
    return vec4<f32>(col * u.fade, u.fade);
}
