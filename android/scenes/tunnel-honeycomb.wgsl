// native/tunnel-honeycomb: a flight down a shaft bored through a honeycomb
// that never ends and never starts over, colored through the three accent
// colors.
//
// The walls are the edges of the hexagonal tiling {6,3}, extruded: three
// families of planes, and each family wears one accent — the three directions
// of a honeycomb's edges. A round shaft is bored through the comb, breathing
// slowly along z, and the cut faces where the bore slices the walls glow.
// The shaft's bore repeats every L of z, so the zoom-period is L and at the
// wrap nothing changes; a ring of light runs the bore once a beat.
//
// The distance to the hexagonal edge network is exact: on a line of family k
// at c = m h (h the inradius), edges are the segments of length s centered at
// t = 1.5 s (1 - |m| mod 2) + 3 s j, so the nearest point on the network is
// found by clamping to the segment, on the two lines bracketing p, of all
// three families.
//
// zoom-period: 2.8

const TAU: f32 = 6.283185307179586;
const HEX_S: f32 = 1.0;                    // hexagon circumradius
const HEX_H: f32 = 0.8660254037844386;     // inradius: s * sqrt(3) / 2
const PERIOD: f32 = 2.8;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Exact distance to the hexagonal tiling's edges, which family owns the
// nearest (0, 1, 2), and how close the nearest point is to a vertex (0 mid
// edge, 1 at the vertex).
fn hexwall(p: vec2<f32>) -> vec3<f32> {
    var best = 1e9;
    var fam = 0.0;
    var vert = 0.0;
    for (var k = 0; k < 3; k = k + 1) {
        let alpha = 0.5235987755982988 + f32(k) * 1.0471975511965976;
        let n = vec2<f32>(cos(alpha), sin(alpha));
        let tt = vec2<f32>(-n.y, n.x);
        let c = dot(p, n);
        let t = dot(p, tt);
        let m0 = floor(c / HEX_H);
        for (var e = 0; e < 2; e = e + 1) {
            let m = m0 + f32(e);
            let mi = i32(m);
            let off = 1.5 * HEX_S * f32(1 - (abs(mi) % 2));
            let j = floor((t - off) / (3.0 * HEX_S) + 0.5);
            let cen = off + 3.0 * HEX_S * j;
            let tc = clamp(t, cen - 0.5 * HEX_S, cen + 0.5 * HEX_S);
            let d = length(vec2<f32>(c - m * HEX_H, t - tc));
            if (d < best) {
                best = d;
                fam = f32(k);
                vert = clamp((abs(t - cen) - 0.28 * HEX_S) / (0.22 * HEX_S), 0.0, 1.0);
            }
        }
    }
    return vec3<f32>(best, fam, vert);
}

// The comb: walls of half-thickness wt, cut by the bore of radius R(z).
fn sdf(p: vec3<f32>) -> vec3<f32> {
    let hw = hexwall(p.xy);
    let wall = hw.x - 0.08;
    let bore = 1.75 - 0.15 * cos(TAU * p.z / PERIOD) - length(p.xy);
    return vec3<f32>(max(wall, bore), hw.y, hw.z);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let t = u.time;
    let bass = clamp(u.bass, 0.0, 1.0);

    let z0 = u.zoom;
    let sway = vec2<f32>(
        0.30 * sin(0.263 * t + 2.0) + 0.13 * sin(0.649 * t + 0.5),
        0.28 * sin(0.307 * t + 4.4) + 0.12 * sin(0.571 * t + 2.6),
    );
    let ro = vec3<f32>(sway, z0);
    let sp = (in.uv - vec2<f32>(0.5)) * 2.0 * vec2<f32>(aspect, 1.0);
    var rd = normalize(vec3<f32>(sp.x / 1.30, sp.y / 1.30, 1.0));
    let yaw = 0.09 * sin(0.179 * t + 1.1);
    let pitch = 0.07 * sin(0.223 * t + 3.3);
    let roll = 0.10 * sin(0.097 * t + 0.2);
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
    var fam = 0.0;
    var vert = 0.0;
    var bore_hit = false;
    for (var i = 0; i < 52; i = i + 1) {
        p = ro + rd * dist;
        let dw = sdf(p);
        if (dw.x < 0.0018 * (1.0 + dist)) {
            hit = true;
            fam = dw.y;
            vert = dw.z;
            bore_hit = (1.75 - 0.15 * cos(TAU * p.z / PERIOD) - length(p.xy)) > (hexwall(p.xy).x - 0.05);
            break;
        }
        dist = dist + dw.x * 0.9;
        if (dist > 12.0) {
            break;
        }
    }

    var rgb = u.accents[0] * 0.14;
    if (hit) {
        let kick = exp(-6.0 * fract(u.beat));
        // the ring of light running the bore, one period long
        let w = abs(fract((p.z - fract(u.beat) * PERIOD) / PERIOD + 0.5) - 0.5) * PERIOD;
        let pulse = exp(-0.9 * w * w) * (0.25 + 0.75 * bass) * (0.35 + 0.65 * kick);
        if (bore_hit) {
            // the cut face where the bore slices a wall: bright, pulsing
            rgb = u.accents[1] * (0.60 + 1.1 * pulse) + u.accents[2] * 0.24;
        } else {
            // a wall face: tinted by its family, pilasters where the tiling's
            // vertices run up the wall
            var wallc = u.accents[u32(fam) % 3u] * 0.42;
            let pilaster = vert * vert;
            // wax glow: the comb's cells breathe with the mid
            let glow = 0.18 * (0.5 + 0.5 * sin(TAU * p.z / PERIOD + f32(u32(fam)) * 2.1)) * (0.5 + 0.5 * u.mid);
            rgb = wallc + u.accents[2] * (pilaster * 0.42) + u.accents[1] * (pulse * 0.8) + u.accents[1] * glow;
        }
        rgb = rgb / (1.0 + dist * 0.15);
        let fog = 1.0 - exp(-dist * 0.30);
        rgb = mix(rgb, u.accents[0] * 0.14, fog);
    }

    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.85 + 0.40 * kick) + u.accents[1] * (0.12 * kick);
    // the light at the end of the bore
    rgb = rgb + u.accents[1] * (0.15 * exp(-2.2 * dot(sp, sp)));
    // the treble adds a faint sparkle to the glow
    rgb = rgb + u.accents[2] * (0.10 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
