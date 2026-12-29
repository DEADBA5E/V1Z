// native/gyroid-primitive: Schwarz's Primitive surface, flown straight down
// its simple-cubic tunnel lattice, colored through the three accent colors.
//
// Schwarz P is the level set P = 0 of
//     P(p) = cos x + cos y + cos z,
// the first triply periodic minimal surface ever written down (Schwarz,
// 1865): an endless masonry of square tunnels meeting six to a junction,
// minimal enough that a soap film holds it. On the line (s, 0, 0) the
// potential is cos s + 2, never below 1, so that line is a tunnel axis that
// never comes nearer than a fixed hand's width to any wall: the camera rides
// it, and instead of moving the camera forward (a number that would grow
// past what f32 holds on an hours-long show) the whole lattice slides past
// and slowly turns about the axis. The slide's speed keys the lattice to
// the tempo: two beats a cell.
//
// The kick is a breath in the throat of each tunnel: the level value pumps
// with the bass, so the square arches widen and narrow with the kick drum.
//
// |grad P| <= sqrt(3) (its components are -sin x, -sin y, -sin z), so
// |P|/sqrt(3) bounds the true distance and the march is a safe sphere trace.

const TAU: f32 = 6.283185307179586;
const FAR: f32 = 9.0;
const STEPS: i32 = 44;
const LIPS: f32 = 1.9;
const FOG: f32 = 0.30;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let bass = 1.0 - exp(-1.4 * u.bass);
    // the throat breathes with the bass, inside the range where the lattice
    // stays open (|level| < 3)
    let level = 0.85 * (bass - 0.55);

    // camera on the tunnel axis, swaying inside the proven-clear margin
    let a = u.time * TAU / 3600.0;
    let sway = vec2<f32>(0.55 * sin(9.7 * a), 0.55 * sin(7.3 * a + 1.1));
    let ro = vec3<f32>(0.0, sway.x, sway.y);
    // the lattice slides past: two beats a cell at the track's 128
    let slide = u.beat * 0.5 * TAU;
    // and turns about the axis, slowly, forever
    let spin = a * 21.0;
    let cs = vec2<f32>(cos(spin), sin(spin));

    let fwd = normalize(vec3<f32>(1.0, 0.22 * sin(8.9 * a + 0.6), 0.22 * sin(6.1 * a)));
    let right0 = normalize(cross(fwd, vec3<f32>(0.0, 1.0, 0.0)));
    let up0 = cross(right0, fwd);
    let px = (in.uv - vec2<f32>(0.5)) * vec2<f32>(2.0 * aspect, 2.0);
    let rd = normalize(fwd * 1.35 + right0 * px.x + up0 * px.y);

    var t = 0.0;
    var glow = 0.0;
    var hit = false;
    var p = ro;
    var f = 0.0;
    for (var i = 0; i < STEPS; i = i + 1) {
        p = ro + rd * t;
        // into the lattice frame: slide along x, spin about it
        let yz = vec2<f32>(p.y * cs.x - p.z * cs.y, p.y * cs.y + p.z * cs.x);
        let q = vec3<f32>((p.x + slide) * 1.05, yz * 1.05);
        f = (cos(q.x) + cos(q.y) + cos(q.z)) - level;
        let d = abs(f) / (1.05 * LIPS);
        glow = glow + exp(-1.9 * abs(f)) * max(d, 0.02);
        let eps = 0.0012 + 0.0018 * t;
        if (d < eps) {
            hit = true;
            break;
        }
        t = t + min(d * 0.95, 0.6);
        if (t > FAR) {
            break;
        }
    }

    let fog_amt = 1.0 - exp(-FOG * min(t, 2.4));
    let fogc = u.accents[0] * 0.07 + u.accents[2] * 0.05;
    var col = fogc * fog_amt;
    if (hit) {
        let yz = vec2<f32>(p.y * cs.x - p.z * cs.y, p.y * cs.y + p.z * cs.x);
        let q = vec3<f32>((p.x + slide) * 1.05, yz * 1.05);
        var n = -vec3<f32>(sin(q.x), sin(q.y) * cs.x + sin(q.z) * cs.y, -sin(q.y) * cs.y + sin(q.z) * cs.x);
        n = normalize(n);
        if (dot(n, rd) > 0.0) {
            n = -n;
        }
        let key = normalize(vec3<f32>(0.3, 0.8, 0.5));
        let dif = pow(0.5 + 0.5 * dot(n, key), 1.5);
        let spec = pow(max(dot(reflect(rd, n), key), 0.0), 20.0) * (0.15 + 0.45 * u.treb);
        // far down the tunnel the arches read as ribs: shade by depth along x
        let ribs = 0.5 + 0.5 * sin(q.x * 2.0);
        var surf = mix(u.accents[0] * 0.5, u.accents[2] * 0.9, dif);
        surf = surf * (0.75 + 0.25 * ribs) + u.accents[1] * spec;
        col = mix(surf, fogc * 1.6, fog_amt);
    }
    col = col + u.accents[1] * (glow * 0.13);

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    col = col * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    col = col + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(col * u.fade, u.fade);
}
