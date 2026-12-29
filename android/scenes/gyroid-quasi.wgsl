// native/gyroid-quasi: a quasiperiodic minimal foam — six plane waves
// standing at the golden angle's angles, colored through the three accent
// colors.
//
// Four waves at tetrahedral angles standing in phase give the gyroid; the
// sum here is the next case, the six fivefold directions of the icosahedron,
// (0, ±1, ±τ), (±1, ±τ, 0), (±τ, 0, ±1) with τ the golden ratio:
//     Q(p) = sum_i cos(k_i . p)
// Because τ is irrational the six waves never agree twice: the sum is a
// quasiperiodic function and its zero set is an aperiodic bicontinuous
// foam — the diffraction physics of an icosahedral quasicrystal made into
// country. It is the one scene here that is not periodic: no cell, no
// repeat, forever, by construction.
//
// The camera holds the centre of one pore (Q = 6 there, its maximum) and
// the foam slides past on irrational cycles; because the field is not
// periodic, the wrap never lands on the same foam twice. The fog closes off
// a few wavelengths in, and the near faces are tinted in strata by how far
// along the ray they were met, so the foam reads as an infinite mineral
// section. The bass opens and closes the pores (the level breathes), the
// kick warms the deep fog.
//
// The six k_i are unit vectors, so |grad Q| <= 6, and in fact the waves
// never align past about 2.7; |Q|/3.5 bounds the true distance and the
// march is a safe sphere trace.

const TAU: f32 = 6.283185307179586;
// the golden ratio and the icosahedral wavevectors' normalizer
const PHI: f32 = 1.618033988749895;
const W: f32 = 0.5257311121191336; // 1/sqrt(1+phi^2)
const K: f32 = 2.6;
const FAR: f32 = 6.5;
const STEPS: i32 = 44;
const LIPS: f32 = 3.5;
const FOG: f32 = 0.36;
// the centre of a pore, Q = 6 there
const RO: vec3<f32> = vec3<f32>(0.0, 0.0, 0.0);
const FLT: vec3<f32> = vec3<f32>(0.13, 0.17, 0.11);
const SPEED: f32 = 2.0;

fn quasi(q: vec3<f32>) -> f32 {
    return cos((q.y + PHI * q.z) * W) + cos((q.y - PHI * q.z) * W)
         + cos((q.z + PHI * q.x) * W) + cos((q.z - PHI * q.x) * W)
         + cos((q.x + PHI * q.y) * W) + cos((q.x - PHI * q.y) * W);
}

fn quasi_grad(q: vec3<f32>) -> vec3<f32> {
    let e = 0.015;
    return vec3<f32>(
        quasi(q + vec3<f32>(e, 0.0, 0.0)) - quasi(q - vec3<f32>(e, 0.0, 0.0)),
        quasi(q + vec3<f32>(0.0, e, 0.0)) - quasi(q - vec3<f32>(0.0, e, 0.0)),
        quasi(q + vec3<f32>(0.0, 0.0, e)) - quasi(q - vec3<f32>(0.0, 0.0, e)),
    ) / (2.0 * e);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let bass = 1.0 - exp(-1.4 * u.bass);
    let level = 0.55 * (bass - 0.5);

    let d = u.time * SPEED;
    let fl = vec3<f32>(fract(d * FLT.x) * TAU, fract(d * FLT.y) * TAU, fract(d * FLT.z) * TAU);

    let a = u.time * TAU / 240.0;
    let ro = RO + vec3<f32>(0.18 * sin(a * 1.9), 0.18 * sin(a * 1.4 + 1.0), 0.18 * sin(a * 1.2 + 2.0));
    let fwd = normalize(vec3<f32>(1.0, 0.12 * sin(a * 0.8 + 0.5), 0.12 * sin(a * 0.6 + 2.0)));
    let roll = 0.22 * sin(a * 0.7);
    let sright = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let right = sright * cos(roll) + cross(fwd, sright) * sin(roll);
    let up = cross(right, fwd);
    let px = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.0 * aspect, 2.0);
    let rd = normalize(fwd * 1.0 + right * px.x + up * px.y);

    var t = 0.0;
    var hit = false;
    var p = ro;
    for (var i = 0; i < STEPS; i = i + 1) {
        p = ro + rd * t;
        let f = quasi(p * K - fl) - level;
        let d2 = abs(f) / (K * LIPS);
        let eps = 0.0012 + 0.0019 * t;
        if (d2 < eps) {
            hit = true;
            break;
        }
        t = t + min(d2 * 0.95, 0.7);
        if (t > FAR) {
            break;
        }
    }

    // strata through the three accents, fading into a warm dark; the
    // airlight is gathered over the pores' own depth
    let fog_amt = 1.0 - exp(-FOG * min(t, 2.2));
    let fogc = u.accents[0] * 0.06 + u.accents[2] * 0.03;
    var col = fogc * fog_amt;
    if (hit) {
        var n = normalize(quasi_grad(p * K - fl));
        if (dot(n, rd) > 0.0) {
            n = -n;
        }
        let key = normalize(vec3<f32>(0.5, 0.7, 0.4));
        let dif = pow(0.5 + 0.5 * dot(n, key), 1.3);
        // the stratum a face lies on: hue drifts with depth along the ray
        let x = fract(t * 0.42) * 3.0;
        let i = u32(x);
        let fr = smoothstep(0.0, 1.0, x - f32(i));
        let stratum = mix(u.accents[i % 3u], u.accents[(i + 1u) % 3u], fr);
        var surf = stratum * (0.18 + 0.9 * dif);
        let spec = pow(max(dot(reflect(rd, n), key), 0.0), 26.0) * (0.15 + 0.4 * u.treb);
        surf = surf + stratum * spec;
        col = mix(surf, fogc * 1.6, fog_amt);
    }

    let kick = exp(-6.0 * fract(u.beat));
    col = col * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    col = col + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(col * u.fade, u.fade);
}
