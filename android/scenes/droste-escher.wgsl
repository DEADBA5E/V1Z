// native/droste-escher: Escher's Print Gallery grid — a conformal checker of
// squares whirlpooled into the centre, colored through the three accents.
// A zoom that never ends and never starts over.
//
// The Droste twist of de Smit & Lenstra (2003, "Print Gallery"): a picture
// drawn on the torus (ln|z|, arg z) is invariant under z -> 2z turned 135
// degrees. Two families of diagonal lines on that torus fall on the plane as
// two families of logarithmic spirals; where they cross they weave the
// shrinking "squares" of Escher's lithograph, spiralling into the whirlpool
// at the centre forever. The families s1 = 6u + 16v and s2 = -6u + 16v are
// continuous across the wrap because 6 - 16*(135/360) = 0 and the other jump,
// -16, is even too, so the period-2 grid closes on itself.
//
// zoom-period: 0.6931471805599453

const LN: f32 = 0.6931471805599453;
const TAU: f32 = 6.283185307179586;
const PERIOD: f32 = 0.6931471805599453;
const TURN: f32 = 2.356194490192345; // 135 degrees
const WIDTH: f32 = 2.0;
const A: f32 = 6.0;
const B: f32 = 16.0;

fn mul(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(a.x * b.x - a.y * b.y, a.x * b.y + a.y * b.x);
}

// distance to the nearest even integer in units of s (the grid lines)
fn line_dist(s: f32) -> f32 {
    let f = fract(s * 0.5);
    return 2.0 * min(f, 1.0 - f); // 0 on a line, 1 mid-cell
}

// which side of the line: the cell's parity
fn cell_parity(s: f32) -> f32 {
    return f32(i32(floor(s * 0.5 + 0.5)) & 1);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    // how far through the period: 0 to 1
    let through = clamp(u.zoom / PERIOD, 0.0, 1.0);
    let turn = TURN * through;
    let scale = WIDTH * exp(-PERIOD * through);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let d = mul(p, vec2<f32>(cos(-turn), sin(-turn))) * scale;

    let r = max(length(d), 1e-9);
    // e-folds of the period; uu in [0,1), m the ring, vv the turn around it
    let uu0 = log(r) / LN;
    let m = floor(uu0);
    let uu = uu0 - m;
    let vv = fract((atan2(d.y, d.x) - m * TURN) / TAU);
    let s1 = A * uu + B * vv;
    let s2 = -A * uu + B * vv;

    // anti-alias width of the grid lines: the pixel's size in s-units.
    // everything physical is written in (uu0 + through) so the wrap is clean:
    // a point one ring deeper at the end of the period is the same point.
    let phys = uu0 + through;
    let pix = scale / u.resolution.x;
    let sig_u = pix / (r * LN);
    let sig_v = pix / (r * TAU);
    let sig = sqrt((A * sig_u) * (A * sig_u) + (B * sig_v) * (B * sig_v));

    let l1 = 1.0 - smoothstep(0.0, 2.0 * sig, line_dist(s1));
    let l2 = 1.0 - smoothstep(0.0, 2.0 * sig, line_dist(s2));
    let lines = max(l1, l2);

    // the diamond cells, checkered through the cool and warm accents
    let checker = cell_parity(s1) + cell_parity(s2);
    let cf = checker - 2.0 * floor(checker * 0.5);
    var base = mix(u.accents[0], u.accents[2], cf) * 0.62;
    // a pillow shading inside each diamond: Escher's squares are hatched
    let p1 = line_dist(s1) * (1.0 - l1) + l1;
    let p2 = line_dist(s2) * (1.0 - l2) + l2;
    let pillow = sqrt(max(0.0, p1 * p2));
    base = base * (0.42 + 0.85 * pillow);

    // sink into the whirlpool: the physical depth fades and the grid melts
    let shade = clamp(exp(0.22 * phys), 0.0, 1.0);
    let melt = smoothstep(-1.0, -8.5, phys); // lines gone before they alias
    var rgb = mix(base, u.accents[1] * 1.25, lines * melt * 0.85);
    rgb = rgb * shade + u.accents[1] * (0.10 * lines * melt);

    // a kick on the beat brightens and pushes the lines toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.78 + 0.34 * kick) + u.accents[1] * (0.16 * kick * lines);
    // the treble adds a faint sparkle along the grid
    rgb = rgb + u.accents[2] * (0.08 * u.treb * lines);
    return vec4<f32>(rgb * u.fade, u.fade);
}
