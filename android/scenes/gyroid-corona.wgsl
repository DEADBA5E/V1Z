// native/gyroid-corona: a ball of gyroid hung in fog and orbited — the one
// exterior shot of the set, colored through the three accent colors.
//
// Cut Schoen's gyroid by a sphere and you get what a mining museum would
// keep: a rock whose every face is labyrinth, the surface running through
// the solid like coral through a reef ball. The level set
//     G(p) = sin x cos y + sin y cos z + sin z cos x
// is drawn as the thin shell |G| < w inside the ball |p| < R, so the cut
// face shows the maze in section and the silhouette stays a stone's. The
// camera holds a slow orbit while the rock tumbles on two axes at
// irrational rates; the bass swells the stone a breath at a time, the mids
// drift the section, the kick rims it with the hot accent.
//
// The march steps on max(|p| - R, (|G| - w)/(K*sqrt(3))): both are lower
// bounds on the distance to their own constraint, so their max is a lower
// bound on the distance to the rock — a safe sphere trace.

const TAU: f32 = 6.283185307179586;
// the stone's radius, and the field's scale: about five cells across
const R: f32 = 2.3;
const K: f32 = 6.8;
const WALL: f32 = 0.16;
const FAR: f32 = 9.0;
const STEPS: i32 = 52;
const LIPS: f32 = 1.9;
const FOG: f32 = 0.16;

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
    // the stone breathes with the bass
    let swell = 1.0 + 0.05 * (bass - 0.5);

    // the tumble: two axes, irrational rates
    let a = u.time * TAU / 3600.0;
    let t1 = 14.0 * a;
    let t2 = 9.0 * a + 1.0;
    let c1 = vec2<f32>(cos(t1), sin(t1));
    let c2 = vec2<f32>(cos(t2), sin(t2));

    // the camera's slow orbit
    let oa = 10.0 * a + 0.6;
    let oh = 0.9 * sin(6.7 * a);
    let ro = vec3<f32>(sin(oa) * 3.6, oh, cos(oa) * 3.6);
    let fwd = normalize(-ro);
    let sright = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let up = cross(sright, fwd);
    let px = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.0 * aspect, 2.0);
    let rd = normalize(fwd * 1.5 + sright * px.x + up * px.y);

    var t = 0.0;
    var glow = 0.0;
    var hit = false;
    var p = ro;
    var q = vec3<f32>(0.0);
    for (var i = 0; i < STEPS; i = i + 1) {
        p = ro + rd * t;
        // into the tumbling stone's frame
        let xz = vec2<f32>(p.x * c1.x - p.z * c1.y, p.x * c1.y + p.z * c1.x);
        let yz = vec2<f32>(xz.y * c2.x - p.y * c2.y, xz.y * c2.y + p.y * c2.x);
        q = vec3<f32>(xz.x, yz.y, yz.x);
        let stone = length(p) - R * swell;
        let shell = (abs(gyro(q * K)) - WALL) / (K * LIPS);
        let d = max(stone, shell);
        glow = glow + exp(-2.0 * abs(gyro(q * K))) * max(d, 0.02) * step(stone, 0.3);
        let eps = 0.0008 + 0.0014 * t;
        if (d < eps) {
            hit = true;
            break;
        }
        t = t + min(d * 0.9, 0.5);
        if (t > FAR) {
            break;
        }
    }

    let fog_amt = 1.0 - exp(-FOG * min(t, 5.0));
    let fogc = u.accents[0] * 0.05 + u.accents[1] * 0.02;
    var col = fogc * fog_amt;
    if (hit) {
        var n = normalize(gyro_grad(q * K));
        if (dot(n, rd) > 0.0) {
            n = -n;
        }
        let key = normalize(vec3<f32>(0.6, 0.5, 0.4));
        let dif = pow(0.5 + 0.5 * dot(n, key), 1.4);
        let rim = pow(clamp(1.0 + dot(n, rd), 0.0, 1.0), 2.2);
        let spec = pow(max(dot(reflect(rd, n), key), 0.0), 26.0) * (0.2 + 0.5 * u.treb);
        // coral in the mid accent, its cut rims hot
        var surf = mix(u.accents[0] * 0.6, u.accents[1], dif);
        surf = surf + u.accents[2] * (0.5 * rim + spec);
        col = mix(surf, fogc * 1.6, fog_amt);
    }
    col = col + u.accents[2] * (glow * 0.12);

    let kick = exp(-6.0 * fract(u.beat));
    col = col * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    col = col + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(col * u.fade, u.fade);
}
