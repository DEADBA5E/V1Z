// native/field-lichtenberg: a Lichtenberg figure — the frozen tree a
// dielectric discharge leaves as it forks and forks through a material.
// The tree is a self-similar branching dendrite (a trunk that splits, at
// each fork, into two thinner children at hashed angles, six levels deep);
// the segments are precomputed, and each pixel walks the tree greedily — at
// each fork it measures the node and its two children and keeps the brighter,
// a handful of squared distances instead of all 127, and no transcendentals.
// It turns slowly and a pulse of discharge runs root to tip with the music.
//
// It never restarts: the turn is a steady rotation, the fork angles are
// fixed, and the pulse is a wave that flows root to tip continuously.

const SEGS: array<vec4<f32>, 63> = array<vec4<f32>, 63>(
    vec4<f32>(0.000000, -0.950000, 0.000000, -0.950000),
    vec4<f32>(0.000000, -0.950000, 0.320533, -0.710713),
    vec4<f32>(0.000000, -0.950000, -0.320533, -0.710713),
    vec4<f32>(0.320533, -0.710713, 0.432279, -0.407010),
    vec4<f32>(0.320533, -0.710713, 0.358945, -0.355978),
    vec4<f32>(-0.320533, -0.710713, -0.358945, -0.355978),
    vec4<f32>(-0.320533, -0.710713, -0.432279, -0.407010),
    vec4<f32>(0.432279, -0.407010, 0.608932, -0.387818),
    vec4<f32>(0.432279, -0.407010, 0.456772, -0.191697),
    vec4<f32>(0.358945, -0.355978, 0.228614, -0.094781),
    vec4<f32>(0.358945, -0.355978, -0.018176, -0.121437),
    vec4<f32>(-0.358945, -0.355978, 0.018176, -0.121437),
    vec4<f32>(-0.358945, -0.355978, -0.228614, -0.094781),
    vec4<f32>(-0.432279, -0.407010, -0.456772, -0.191697),
    vec4<f32>(-0.432279, -0.407010, -0.608932, -0.387818),
    vec4<f32>(0.608932, -0.387818, 0.854838, -0.840881),
    vec4<f32>(0.608932, -0.387818, 0.905283, -0.713493),
    vec4<f32>(0.456772, -0.191697, 0.909067, -0.594854),
    vec4<f32>(0.456772, -0.191697, 0.866843, -0.464510),
    vec4<f32>(0.228614, -0.094781, 0.247447, 0.012230),
    vec4<f32>(0.228614, -0.094781, 0.110638, 0.019686),
    vec4<f32>(-0.018176, -0.121437, -0.003080, -0.014338),
    vec4<f32>(-0.018176, -0.121437, -0.113314, -0.095707),
    vec4<f32>(0.018176, -0.121437, 0.113314, -0.095707),
    vec4<f32>(0.018176, -0.121437, 0.003080, -0.014338),
    vec4<f32>(-0.228614, -0.094781, -0.110638, 0.019686),
    vec4<f32>(-0.228614, -0.094781, -0.247447, 0.012230),
    vec4<f32>(-0.456772, -0.191697, -0.866843, -0.464510),
    vec4<f32>(-0.456772, -0.191697, -0.909067, -0.594854),
    vec4<f32>(-0.608932, -0.387818, -0.905283, -0.713493),
    vec4<f32>(-0.608932, -0.387818, -0.854838, -0.840881),
    vec4<f32>(0.854838, -0.840881, 0.692404, -0.804768),
    vec4<f32>(0.854838, -0.840881, 0.796983, -0.752938),
    vec4<f32>(0.905283, -0.713493, 0.882217, -0.444450),
    vec4<f32>(0.905283, -0.713493, 0.819081, -0.346281),
    vec4<f32>(0.909067, -0.594854, 0.821247, -0.352941),
    vec4<f32>(0.909067, -0.594854, 0.814543, -0.236415),
    vec4<f32>(0.866843, -0.464510, 0.564125, -0.037115),
    vec4<f32>(0.866843, -0.464510, 0.449067, -0.056733),
    vec4<f32>(0.247447, 0.012230, 0.213415, 0.026750),
    vec4<f32>(0.247447, 0.012230, 0.136367, 0.114425),
    vec4<f32>(0.110638, 0.019686, -0.183667, 0.117216),
    vec4<f32>(0.110638, 0.019686, -0.262232, 0.030898),
    vec4<f32>(-0.003080, -0.014338, -0.256356, 0.034709),
    vec4<f32>(-0.003080, -0.014338, -0.367211, -0.001821),
    vec4<f32>(-0.113314, -0.095707, -0.495187, -0.295167),
    vec4<f32>(-0.113314, -0.095707, -0.446559, -0.401274),
    vec4<f32>(0.113314, -0.095707, 0.446559, -0.401274),
    vec4<f32>(0.113314, -0.095707, 0.495187, -0.295167),
    vec4<f32>(0.003080, -0.014338, 0.367211, -0.001821),
    vec4<f32>(0.003080, -0.014338, 0.256356, 0.034709),
    vec4<f32>(-0.110638, 0.019686, 0.262232, 0.030898),
    vec4<f32>(-0.110638, 0.019686, 0.183667, 0.117216),
    vec4<f32>(-0.247447, 0.012230, -0.136367, 0.114425),
    vec4<f32>(-0.247447, 0.012230, -0.213415, 0.026750),
    vec4<f32>(-0.866843, -0.464510, -0.449067, -0.056733),
    vec4<f32>(-0.866843, -0.464510, -0.564125, -0.037115),
    vec4<f32>(-0.909067, -0.594854, -0.814543, -0.236415),
    vec4<f32>(-0.909067, -0.594854, -0.821247, -0.352941),
    vec4<f32>(-0.905283, -0.713493, -0.819081, -0.346281),
    vec4<f32>(-0.905283, -0.713493, -0.882217, -0.444450),
    vec4<f32>(-0.854838, -0.840881, -0.796983, -0.752938),
    vec4<f32>(-0.854838, -0.840881, -0.692404, -0.804768),
);

// 1 / |segment|^2 (for the projection) and 1 / (half-thickness)^2 (for the
// glow), both precomputed so the distance loop has no division or sqrt.
const AB2I: array<f32, 63> = array<f32, 63>(
    1000000000.000000,
    6.250000,
    6.250000,
    9.549025,
    7.854692,
    7.854692,
    9.549025,
    31.671151,
    21.295001,
    11.735751,
    5.070233,
    5.070233,
    11.735751,
    21.295001,
    31.671151,
    3.763134,
    5.157617,
    2.724009,
    4.122265,
    84.701513,
    37.008058,
    85.483930,
    102.952690,
    102.952690,
    85.483930,
    37.008058,
    84.701513,
    4.122265,
    2.724009,
    5.157617,
    3.763134,
    36.115223,
    90.243835,
    13.714430,
    7.028645,
    15.097972,
    7.277324,
    3.645579,
    2.934111,
    730.448436,
    43.893290,
    10.402853,
    7.186085,
    15.025328,
    7.533068,
    5.387600,
    4.891822,
    4.891822,
    5.387600,
    7.533068,
    15.025328,
    7.186085,
    10.402853,
    43.893290,
    730.448436,
    2.934111,
    3.645579,
    7.277324,
    15.097972,
    7.028645,
    13.714430,
    90.243835,
    36.115223,
);
const GLOW: array<f32, 63> = array<f32, 63>(
    2770.08,
    5990.66,
    5990.66,
    11943.18,
    11943.18,
    11943.18,
    11943.18,
    21542.28,
    21542.28,
    21542.28,
    21542.28,
    21542.28,
    21542.28,
    21542.28,
    21542.28,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    34752.64,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
    50141.70,
);

fn rot(v: vec2<f32>, a: f32) -> vec2<f32> {
    let ca = cos(a);
    let sa = sin(a);
    return vec2<f32>(ca * v.x - sa * v.y, sa * v.x + ca * v.y);
}

// Squared distance from pp to the segment at `idx`, precomputed 1/|ab|^2 in AB2I.
fn segd2(pp: vec2<f32>, idx: i32) -> f32 {
    let seg = SEGS[idx];
    let ab = seg.zw - seg.xy;
    let t = clamp(dot(pp - seg.xy, ab) * AB2I[idx], 0.0, 1.0);
    let q = seg.xy + ab * t;
    return dot(pp - q, pp - q);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let xc = (in.uv.x - 0.5) * 2.0 / aspect;
    let yc = (in.uv.y - 0.5) * 2.0;

    // rotate the whole figure slowly, breathe its size with the bass
    let ang = u.time * 0.055;
    let scale = 1.0 / (1.0 + 0.06 * u.bass);
    let pp = rot(vec2<f32>(xc, yc), -ang) * scale;

    // a pulse of discharge travelling root to tip (a speed incommensurate
    // with the shot times, so a still never catches it only at the root)
    let wave = fract(u.time * 0.1318);

    // A greedy walk down the tree: at each fork keep the nearer child and
    // track the least squared distance so far. A handful of segments a pixel
    // instead of 127, and on a tree whose branches keep diverging the walk
    // stays on the branch a pixel is really on.
    var best_d2 = 1e9;
    var best_depth = 0.0;
    var node = 0;
    for (var level = 0; level < 6; level = level + 1) {
        let dd = segd2(pp, node);
        if (dd < best_d2) {
            best_d2 = dd;
            best_depth = f32(node) / 63.0;
        }
        let l = 2 * node + 1;
        if (l >= 63) {
            break;
        }
        let dl = segd2(pp, l);
        let dr = segd2(pp, l + 1);
        if (dl < dr) {
            if (dl < best_d2) {
                best_d2 = dl;
                best_depth = f32(l) / 63.0;
            }
            node = l;
        } else {
            if (dr < best_d2) {
                best_d2 = dr;
                best_depth = f32(l + 1) / 63.0;
            }
            node = l + 1;
        }
    }

    // a bright tapered line with a wide soft glow around it: the discharge
    // lights the branch it is on and spills over the nearby dark
    let thick2 = mix(0.0005, 0.00007, best_depth);
    let halo2 = mix(0.008, 0.002, best_depth);
    let line = exp(-best_d2 / thick2);
    let halo = exp(-best_d2 / halo2);
    let pulse = 1.0 - clamp(abs(best_depth - wave) * 5.0, 0.0, 1.0);
    let b = 0.6 + 1.0 * pulse;

    var rgb = u.accents[0] * 0.045;
    rgb += (u.accents[0] * 0.5 + u.accents[1] * 0.8) * (line * b + halo * 0.22);
    let white = (u.accents[0] + u.accents[1] + u.accents[2]) * 0.333;
    rgb += white * line * b * 0.35;
    rgb += white * line * best_depth * 0.5;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.14 * kick);
    rgb = rgb + u.accents[2] * (0.05 * u.treb);

    return vec4<f32>(rgb * u.fade, u.fade);
}
