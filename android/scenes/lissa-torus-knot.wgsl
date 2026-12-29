// native/lissa-torus-knot: a comet winding a torus — the torus's own
// Lissajous figure — tumbling slowly in space, crossing the trefoil twice a
// minute.
//
// A point on a torus driven by two oscillators: one around the ring at p
// turns, one around the tube at q:
//     X = (R + r cos(q phi)) cos(p phi)
//     Y = (R + r cos(q phi)) sin(p phi)
//     Z = r sin(q phi)
// With p = 2 fixed and q drifting 2.5..3.5 the coil closes only at q = 3,
// where it is the trefoil knot; either side it is the open torus coil the
// trefoil is born from. The scene draws the last two windings of phi as a
// comet — head hot, tail faded — so the open ends never show, and tumbles the
// solid slowly on two incommensurate tilts. The in-plane spin is an isometry
// (the pixel is unspun once); per sample only the tilt is applied, and the two
// oscillators are complex recurrences: no trig in the loop. The kick swells
// the tube and flares the head; the bass swells the whole torus and the mids
// bend q around the trefoil.

const TAU: f32 = 6.283185307179586;
const SEG: i32 = 120;
// Two windings of phi are drawn.
const WIND: f32 = 2.0;
// The torus: ring radius R, tube radius r; p turns around the ring.
const R: f32 = 0.17;
const TUBER: f32 = 0.088;
const P: f32 = 2.0;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// Distance from p to the segment ab.
fn segd(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let ab = b - a;
    let t = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-9), 0.0, 1.0);
    return length(p - a - ab * t);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var px = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let kick = exp(-6.0 * fract(u.beat));
    // the bass swells the torus; the mids bend q around the trefoil
    let en = 0.80 + 0.25 * clamp(u.bass, 0.0, 1.0);
    let q = 3.0 + 0.5 * sin(TAU * u.time / 53.0) + 1.0 * (u.mid - 0.9);
    // the head of the comet, one radian of phi every 9 / TAU seconds
    let head = TAU * u.time / 9.0;
    let tail = head - WIND * TAU;
    let dphi = WIND * TAU / f32(SEG);
    // the tumble: an in-plane spin (undone on the pixel) and a tilt
    let bz = TAU * fract(u.time / 61.0);
    px = mul(px, vec2<f32>(cos(-bz), sin(-bz)));
    let ax = TAU * fract(u.time / 37.0);
    let ca = cos(ax);
    let sa = sin(ax);
    // the two oscillators, as recurrences from the tail
    var cth = vec2<f32>(cos(P * tail), sin(P * tail));
    let sth = vec2<f32>(cos(P * dphi), sin(P * dphi));
    var cps = vec2<f32>(cos(q * tail), sin(q * tail));
    let sps = vec2<f32>(cos(q * dphi), sin(q * dphi));
    var prev = vec2<f32>(0.0);
    var best = 1e9;
    var bestw = 0.0;
    var bestd = 0.0;
    var bestphi = 0.0;
    var phi = tail;
    for (var i = 0; i <= SEG; i = i + 1) {
        let ring = en * (R + TUBER * cps.x);
        let x = ring * cth.x;
        let y = ring * cth.y;
        let z = en * TUBER * cps.y;
        // the tilt about the x axis; the depth is what the tilt lifts
        let sy = y * ca - z * sa;
        let depth = y * sa + z * ca;
        let cur = vec2<f32>(x, sy);
        if (i > 0) {
            let dd = segd(px, prev, cur);
            if (dd < best) {
                best = dd;
                bestw = (phi - tail) / (WIND * TAU);
                bestd = depth;
                bestphi = phi;
            }
        }
        prev = cur;
        cth = mul(cth, sth);
        cps = mul(cps, sps);
        phi = phi + dphi;
    }
    // depth shading: the far side of the torus sinks
    let sh = clamp(0.5 + 0.5 * bestd / (R + TUBER), 0.0, 1.0);
    let bright = (0.15 + 0.85 * bestw) * (0.35 + 0.65 * sh);
    let col = gradient(bestphi / TAU * 0.5 + u.time / 41.0);
    let wd = 0.0075 * (1.0 + 0.25 * kick + 0.30 * clamp(u.bass, 0.0, 1.0));
    let core = 1.0 - smoothstep(wd * 0.55, wd, best);
    let halo = exp(-best / 0.02);
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + col * (core * bright * (0.9 + 0.3 * kick) + halo * bright * 0.35);
    // the head flares on the kick
    rgb = rgb + u.accents[2] * (kick * bestw * bestw * core * 0.25);
    // the treble adds a faint sparkle to the halo
    rgb = rgb + u.accents[2] * (0.05 * u.treb * halo);
    return vec4<f32>(rgb * u.fade, u.fade);
}
