// native/tunnel-quasicrystal: a flight down a bore through an Ammann-Beenker
// quasicrystal that never ends and never starts over, colored through the
// three accent colors.
//
// The quasilattice is de Bruijn's multigrid dual of four plane waves at 45
// degrees: q(p) = sum_j cos(k_j . p + phi_j), whose maxima are the vertices
// of an octagonal (Ammann-Beenker) tiling — quasiperiodic, with no
// translational symmetry, but exactly eight-fold symmetric about the origin
// of the lattice. The camera flies down a shaft bored through it at a deep
// minimum of q. Along the shaft the four phases advance — a phason drift,
// the quasicrystal's own degree of freedom: the lattice morphs as you fly,
// and because each phase advances by whole turns over one period of z, the
// zoom-period closes exactly: at the wrap nothing changes. The bass lets the
// walls recede; the mids stir the phason light.
//
// zoom-period: 7.0

const TAU: f32 = 6.283185307179586;
const PERIOD: f32 = 7.0;
const K: f32 = 4.6542113386515454; // 2 pi / 1.35: the waves' number
// the shaft is bored at a deep minimum of q
const P0: vec2<f32> = vec2<f32>(11.45, 4.75);

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The four-wave field and its gradient. m picks the phason winding of each
// wave: over one period every phase advances by whole turns.
fn qfield(p: vec2<f32>, z: f32) -> vec3<f32> {
    var q = 0.0;
    var gx = 0.0;
    var gy = 0.0;
    for (var j = 0; j < 4; j = j + 1) {
        let a = f32(j) * 0.7853981633974483;
        let kj = vec2<f32>(cos(a), sin(a));
        let mj = select(select(1.0, -2.0, j == 1), select(3.0, -1.0, j == 3), j >= 2);
        let phase = K * dot(kj, p) + TAU * mj * z / PERIOD;
        q = q + cos(phase);
        let s = sin(phase);
        gx = gx - K * kj.x * s;
        gy = gy - K * kj.y * s;
    }
    return vec3<f32>(q, gx, gy);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let bass = clamp(u.bass, 0.0, 1.0);

    // the walls recede when the bass hits: the bore opens
    let thr = -0.55 - 0.75 * bass;
    let r0 = 1.05;

    let z0 = u.zoom;
    let sway = vec2<f32>(
        0.24 * sin(0.289 * t + 1.6) + 0.11 * sin(0.613 * t + 3.4),
        0.22 * sin(0.257 * t + 0.2) + 0.10 * sin(0.677 * t + 2.8),
    );
    let ro = vec3<f32>(P0 + sway, z0);
    let sp = (in.uv - vec2<f32>(0.5)) * 2.0 * vec2<f32>(aspect, 1.0);
    var rd = normalize(vec3<f32>(sp.x / 1.30, sp.y / 1.30, 1.0));
    let yaw = 0.09 * sin(0.173 * t + 2.9);
    let pitch = 0.07 * sin(0.211 * t + 1.2);
    let roll = 0.08 * sin(0.107 * t + 0.9);
    let cy = cos(yaw);
    let sy = sin(yaw);
    rd = vec3<f32>(rd.x * cy + rd.z * sy, rd.y, -rd.x * sy + rd.z * cy);
    let cp = cos(pitch);
    let spc = sin(pitch);
    rd = vec3<f32>(rd.x, rd.y * cp - rd.z * spc, rd.y * spc + rd.z * cp);
    let cr = cos(roll);
    let sr = sin(roll);
    rd = vec3<f32>(rd.x * cr - rd.y * sr, rd.x * sr + rd.y * cr, rd.z);

    var dist = 0.0;
    var hit = false;
    var p = ro;
    var q = 0.0;
    for (var i = 0; i < 52; i = i + 1) {
        p = ro + rd * dist;
        let qg = qfield(p.xy, p.z);
        q = qg.x;
        // wall where q >= thr, outside the bore: max of the two, a safe step
        let gl = max(length(qg.yz), 0.4 * K);
        let rods = (thr - q) / gl;
        let bore = r0 - length(p.xy - P0);
        let dd = max(rods, bore);
        if (dd < 0.0018 * (1.0 + dist)) {
            hit = true;
            break;
        }
        dist = dist + dd * 0.85;
        if (dist > 13.0) {
            break;
        }
    }

    var rgb = u.accents[0] * 0.14;
    if (hit) {
        let kick = exp(-6.0 * fract(u.beat));
        let rel = p.xy - P0;
        let rho = length(rel);
        let on_rim = (r0 - rho) > (thr - q) / max(length(qfield(p.xy, p.z).yz), 0.4 * K);
        // the pulse: a ring of light running the bore once a beat, one
        // period long
        let w = abs(fract((p.z - fract(u.beat) * PERIOD) / PERIOD + 0.5) - 0.5) * PERIOD;
        let pulse = exp(-0.7 * w * w) * (0.25 + 0.75 * bass) * (0.35 + 0.65 * kick);
        if (on_rim) {
            // the cut face: the lattice sliced open, glowing
            rgb = u.accents[1] * (0.45 + 1.0 * pulse) + u.accents[2] * 0.18;
        } else {
            // a rod face: color by which waves are up here — the phason's own
            // mixture of the accents
            var w0 = 0.0;
            var w1 = 0.0;
            var w2 = 0.0;
            for (var j = 0; j < 4; j = j + 1) {
                let a = f32(j) * 0.7853981633974483;
                let kj = vec2<f32>(cos(a), sin(a));
                let mj = select(select(1.0, -2.0, j == 1), select(3.0, -1.0, j == 3), j >= 2);
                let phase = K * dot(kj, p.xy) + TAU * mj * p.z / PERIOD;
                let up = pow(max(cos(phase), 0.0), 3.0);
                if (j % 3 == 0) {
                    w0 = w0 + up;
                } else if (j % 3 == 1) {
                    w1 = w1 + up;
                } else {
                    w2 = w2 + up;
                }
            }
            let wsum = max(w0 + w1 + w2, 0.001);
            var rod = (u.accents[0] * w0 + u.accents[1] * w1 + u.accents[2] * w2) / wsum;
            // rod tips (near q's maxima) burn hottest
            let tip = smoothstep(2.2, 3.6, q);
            rgb = rod * (0.30 + 0.25 * tip) + u.accents[2] * (tip * 0.50);
            rgb = rgb + u.accents[1] * (pulse * 0.6);
        }
        rgb = rgb / (1.0 + dist * 0.14);
        let fog = 1.0 - exp(-dist * 0.28);
        rgb = mix(rgb, u.accents[0] * 0.14, fog);
    }

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.85 + 0.40 * kick) + u.accents[1] * (0.12 * kick);
    // the light at the end of the bore
    rgb = rgb + u.accents[1] * (0.15 * exp(-2.5 * dot(sp, sp)));
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.10 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
