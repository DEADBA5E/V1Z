// native/gyroid-iwp: the IWP surface held near its pinch-off, an endless
// molecular model of glowing nodes and struts, colored through the three
// accent colors.
//
// Schoen's IWP ("I-graph, Wrapped Package") is the level set
//     I(p) = 2 (cos x cos y + cos y cos z + cos z cos x)
//          - (cos 2x + cos 2y + cos 2z) = t.
// At t = 0 it is a balanced minimal surface of body-centred tunnels; as t
// rises the tunnels narrow at their middles and the structure gathers into
// nodes joined by throats — the same pinch-off a diblock copolymer goes
// through when its gyroid phase lets go. This scene holds the level near
// that transition (t ~ 1.4, pumped a little by the bass), so what drifts
// past is a chemistry made of light: cells of struts and nodes, each node
// swelling where the surface's own gradient slackens.
//
// The camera holds the body-centre void (I = -5 there, its deepest) and the
// lattice slides past on irrational cycles, wrapped to [0, 2 pi). The bass
// swells the nodes and thins the throats, the treble glints.
//
// |grad I| stays under 3 sqrt(3) = 5.2, so |I|/5.6 bounds the true distance
// and the march is a safe sphere trace.

const TAU: f32 = 6.283185307179586;
const K: f32 = 2.8;
const FAR: f32 = 6.5;
const STEPS: i32 = 44;
const LIPS: f32 = 5.6;
const FOG: f32 = 0.30;
// the body-centre void, I = -5 there
const RO: vec3<f32> = vec3<f32>(1.1220, 0.0, 0.0);
const FLT: vec3<f32> = vec3<f32>(0.13, 0.17, 0.11);
const SPEED: f32 = 2.0;

fn iwp(q: vec3<f32>) -> f32 {
    let c = cos(q);
    let c2 = cos(2.0 * q);
    return 2.0 * (c.x * c.y + c.y * c.z + c.z * c.x) - (c2.x + c2.y + c2.z);
}

fn iwp_grad(q: vec3<f32>) -> vec3<f32> {
    let s = sin(q);
    let c = cos(q);
    let s2 = sin(2.0 * q);
    return vec3<f32>(
        -2.0 * s.x * (c.y + c.z) + 2.0 * s2.x,
        -2.0 * s.y * (c.z + c.x) + 2.0 * s2.y,
        -2.0 * s.z * (c.x + c.y) + 2.0 * s2.z,
    );
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let bass = 1.0 - exp(-1.4 * u.bass);
    // near the pinch: the bass swells the nodes and thins the throats
    let level = 1.35 + 0.35 * (bass - 0.5);

    let d = u.time * SPEED;
    let fl = vec3<f32>(fract(d * FLT.x) * TAU, fract(d * FLT.y) * TAU, fract(d * FLT.z) * TAU);

    let a = u.time * TAU / 240.0;
    let ro = RO + vec3<f32>(0.16 * sin(a * 1.9), 0.16 * sin(a * 1.4 + 1.0), 0.16 * sin(a * 1.2 + 2.0));
    let fwd = normalize(vec3<f32>(1.0, 1.0, 1.0) + vec3<f32>(0.12 * sin(a * 0.8 + 0.5), 0.12 * sin(a * 0.6 + 2.0), 0.0));
    let roll = 0.22 * sin(a * 0.9);
    let sright = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let right = sright * cos(roll) + cross(fwd, sright) * sin(roll);
    let up = cross(right, fwd);
    let px = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.0 * aspect, 2.0);
    let rd = normalize(fwd * 1.0 + right * px.x + up * px.y);

    var t = 0.0;
    var glow = 0.0;
    var hit = false;
    var p = ro;
    var q = vec3<f32>(0.0);
    for (var i = 0; i < STEPS; i = i + 1) {
        p = ro + rd * t;
        q = p * K - fl;
        let f = iwp(q) - level;
        let d2 = abs(f) / (K * LIPS);
        glow = glow + exp(-1.5 * abs(f)) * max(d2, 0.02);
        let eps = 0.0014 + 0.0018 * t;
        if (d2 < eps) {
            hit = true;
            break;
        }
        t = t + min(d2 * 0.95, 0.6);
        if (t > FAR) {
            break;
        }
    }

    let fog_amt = 1.0 - exp(-FOG * min(t, 2.0));
    let fogc = u.accents[0] * 0.09 + u.accents[2] * 0.04;
    var col = fogc * fog_amt;
    if (hit) {
        let g = iwp_grad(q);
        var n = normalize(g);
        // where the gradient slackens the node swells: it carries the light
        let node = 1.0 - clamp(length(g) / 4.0, 0.0, 1.0);
        if (dot(n, rd) > 0.0) {
            n = -n;
        }
        let key = normalize(vec3<f32>(0.55, 0.65, 0.4));
        let dif = pow(0.5 + 0.5 * dot(n, key), 1.4);
        // struts dark, nodes lit: the gradient magnitude is the emissive map
        var surf = mix(u.accents[0] * 0.5, u.accents[1] * 0.9, dif);
        surf = surf + u.accents[2] * (node * node * (0.55 + 0.35 * u.treb));
        col = mix(surf, fogc * 1.6, fog_amt);
    }
    col = col + u.accents[2] * (glow * 0.10) + u.accents[1] * (glow * 0.07);

    let kick = exp(-6.0 * fract(u.beat));
    col = col * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    col = col + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(col * u.fade, u.fade);
}
