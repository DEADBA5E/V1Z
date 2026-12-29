// native/weave-celtic: a Celtic knot woven on the honeycomb lattice, colored
// through the three accent colors.
//
// The knot is Kaplan's A2 weave ("Celtic knotwork with a hexagonal grid"):
// the primal graph is the honeycomb, its edges are the crossings. On one
// triangle of the dual lattice there are six strands: three that turn a
// 120-degree bend around a lattice vertex (the crossing) and three that
// wiggle across a lattice edge with a half-twist. Folded into one triangle,
// all twelve strands of a cell are three quadratic and three cubic Beziers,
// evaluated once each per pixel. Over and under alternate around every
// vertex, so each cord dives and surfaces in turn.
//
// The cords are tubes, lit by a normal from the signed distance: the mid
// swells, the bass widens the cords and the kick flares the gaps between
// them. It never zooms; the sheet drifts on irrational ratios, so no place
// in it is ever seen twice.

const SQ3: f32 = 1.7320508075688772;
const TAU: f32 = 6.283185307179586;
// The dual lattice's basis: cell corners in plane units.
const B1: vec2<f32> = vec2<f32>(0.8660254037844386, 0.5);
const B2: vec2<f32> = vec2<f32>(-0.8660254037844386, 0.5);
const DET: f32 = 0.8660254037844386; // B1.x*B2.y - B1.y*B2.x
const LEG: f32 = 0.20;   // where a cord leaves its lattice edge
const CHAMF: f32 = 0.09; // the across-edge wiggle's amplitude
const SEGS: i32 = 7;     // polyline steps per Bezier leg

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    return mix(u.accents[i % 3u], u.accents[(i + 1u) % 3u], smoothstep(0.0, 1.0, f));
}

fn sd_seg(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
    let pa = p - a;
    let ba = b - a;
    let h = clamp(dot(pa, ba) / max(dot(ba, ba), 1e-9), 0.0, 1.0);
    return length(pa - ba * h);
}

// Quadratic Bezier p0-p1-p2, polyline distance, and the parameter of the
// nearest point (for the cord's long direction, used in the twist shading).
fn sd_bez2(p: vec2<f32>, p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>) -> f32 {
    var d = 1e9;
    var prev = p0;
    for (var i = 1; i <= SEGS; i = i + 1) {
        let t = f32(i) / f32(SEGS);
        let q = (1.0 - t) * (1.0 - t) * p0 + 2.0 * (1.0 - t) * t * p1 + t * t * p2;
        d = min(d, sd_seg(p, prev, q));
        prev = q;
    }
    return d;
}

fn sd_bez3(p: vec2<f32>, p0: vec2<f32>, p1: vec2<f32>, p2: vec2<f32>, p3: vec2<f32>) -> f32 {
    var d = 1e9;
    var prev = p0;
    for (var i = 1; i <= SEGS; i = i + 1) {
        let t = f32(i) / f32(SEGS);
        let s = 1.0 - t;
        let q = s * s * s * p0 + 3.0 * s * s * t * p1 + 3.0 * s * t * t * p2 + t * t * t * p3;
        d = min(d, sd_seg(p, prev, q));
        prev = q;
    }
    return d;
}

struct Knot {
    dv: f32,   // distance to the nearest vertex-turning strand
    da: f32,   // distance to the nearest across-edge strand
    kv: i32,   // which vertex strand (its over/under parity)
    edge_d: f32, // distance to the lattice edge (the groove between cords)
}

// The knot in the base triangle: three vertex turns, three across-edge
// wiggles. Sides: 0: V0->B1, 1: B1->B2, 2: B2->V0, each with its normal
// into the triangle.
fn knot(w: vec2<f32>) -> Knot {
    let V = array<vec2<f32>, 3>(vec2<f32>(0.0), B1, B2);
    var A: array<vec2<f32>, 3>;
    var Bb: array<vec2<f32>, 3>;
    var NN: array<vec2<f32>, 3>;
    var CR: array<vec2<f32>, 3>;
    let S0 = array<i32, 3>(0, 1, 2);
    let S1 = array<i32, 3>(1, 2, 0);
    let ctr = (V[0] + V[1] + V[2]) / 3.0;
    for (var k = 0; k < 3; k = k + 1) {
        let P = V[S0[k]];
        let Q = V[S1[k]];
        let e = normalize(Q - P);
        var n = vec2<f32>(e.y, -e.x);
        if (dot(n, ctr - 0.5 * (P + Q)) < 0.0) {
            n = -n;
        }
        A[k] = P + (Q - P) / 3.0;
        Bb[k] = P + (Q - P) * (2.0 / 3.0);
        NN[k] = n;
        CR[k] = Q;
    }
    var CA: array<vec2<f32>, 3>;
    var CB: array<vec2<f32>, 3>;
    for (var k = 0; k < 3; k = k + 1) {
        CA[k] = A[k] + NN[k] * LEG;
        CB[k] = Bb[k] + NN[k] * LEG;
    }
    var out: Knot;
    out.dv = 1e9;
    out.da = 1e9;
    out.edge_d = 1e9;
    for (var k = 0; k < 3; k = k + 1) {
        let d = sd_bez2(w, CB[k], CR[k], CA[(k + 1) % 3]);
        if (d < out.dv) {
            out.dv = d;
            out.kv = k;
        }
        let dd = CB[k] - CA[k];
        let e = normalize(dd);
        let n = vec2<f32>(-e.y, e.x);
        let q1 = CA[k] + dd / 3.0 + n * CHAMF;
        let q2 = CA[k] + dd * (2.0 / 3.0) - n * CHAMF;
        out.da = min(out.da, sd_bez3(w, CA[k], q1, q2, CB[k]));
        out.edge_d = min(out.edge_d, sd_seg(w, A[k], Bb[k]));
    }
    return out;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    // the sheet drifts, slow, on irrational ratios: nowhere is seen twice
    let t = u.time;
    p = p + vec2<f32>(0.0213 * t, 0.0137 * t) + 0.22 * vec2<f32>(sin(0.031 * t * TAU / 3.0), cos(0.0223 * t * TAU / 3.0));
    // a slow global breathe, half a percent
    p = p * (2.05 + 0.05 * sin(0.016 * t * TAU));

    // fold the plane into the base triangle
    let ij = vec2<f32>((p.x * B2.y - B2.x * p.y) / DET, (B1.x * p.y - p.x * B1.y) / DET);
    let cell = floor(ij);
    var uv = ij - cell;
    var flipped = false;
    if (uv.x + uv.y > 1.0) {
        uv = vec2<f32>(1.0) - uv;
        flipped = true;
    }
    let w = uv.x * B1 + uv.y * B2;
    let cellpar = (i32(cell.x) + i32(cell.y)) % 2 != 0;

    let k = knot(w);
    // cord width: the mid swells the weave, the treb tightens it
    let cw = 0.062 + 0.016 * u.mid;
    var over = (k.kv % 2) == 0;
    if (cellpar) { over = !over; }
    if (flipped) { over = !over; }
    let gap = 0.012 + 0.02 * u.bass; // the kick opens the crossings
    var d_v = k.dv - cw;
    var d_a = k.da - cw;
    if (over) { d_a = d_a + gap; } else { d_v = d_v + gap; }
    let d = min(d_v, d_a);

    // light the cord as a tube: a normal from the distance field
    let epx = 1.6 / u.resolution.y;
    let kx = knot(w + vec2<f32>(epx, 0.0));
    let ky = knot(w + vec2<f32>(0.0, epx));
    let grad = vec2<f32>(min(kx.dv, kx.da) - min(k.dv, k.da), min(ky.dv, ky.da) - min(k.dv, k.da)) / epx;

    let kick = exp(-6.0 * fract(u.beat));
    var rgb: vec3<f32>;
    if (d < 0.0) {
        // which cord: vertex turns one accent, edge wiggles the next
        let base = select(u.accents[1], u.accents[0], d_v < d_a);
        // the tube's roundness: dark rim, lit crown, lit from above-left
        let crown = sqrt(clamp(1.0 - (d / cw) * (d / cw), 0.0, 1.0));
        let lit = 0.45 + 0.55 * crown + 0.2 * clamp(dot(grad, vec2<f32>(-0.6, 0.8)), -1.0, 1.0);
        // the twist of the cord: a fine thread runs along it
        let thread = 0.92 + 0.08 * sin((k.dv + k.da) * 90.0);
        rgb = base * lit * thread;
    } else {
        // the dark the knot floats on, warmed by the cool accent
        rgb = u.accents[2] * 0.05 + vec3<f32>(0.012);
        // the grooves between cords catch a little light on the kick
        let groove = exp(-d * 26.0);
        rgb = rgb + u.accents[1] * (groove * (0.10 + 0.22 * kick));
    }
    // the kick swells the whole knot, felt not flashed
    rgb = rgb * (0.78 + 0.34 * kick);
    rgb = rgb + u.accents[2] * (0.05 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
