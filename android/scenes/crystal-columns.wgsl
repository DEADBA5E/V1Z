// native/crystal-columns: a basalt colonnade seen from above, the Giant's
// Causeway pattern. Lava cooling from the top down contracts, and the
// stress fractures it into near-hexagonal columns; here the seeds sit on a
// hexagonal lattice with a small jitter, so the cells are almost hexagons
// and almost never exactly — as they are in the rock.
//
// Each column is a flat top at its own height; where a tall column stands
// next to a short one the border shows the tall one's side, lit toward the
// light on one side of the frame and in shade on the other. The bass rides
// the columns slowly up and down, each by its own amount; the kick rings
// the tops.

fn hash2(p: vec2<i32>) -> vec2<f32> {
    var q = vec2<u32>(bitcast<u32>(p.x), bitcast<u32>(p.y));
    q = q * vec2<u32>(1664525u, 1013904223u) + vec2<u32>(1013904223u, 1664525u);
    q = q ^ (q >> vec2<u32>(16u));
    q = q * vec2<u32>(1664525u, 1013904223u);
    return vec2<f32>(q) * (1.0 / 4294967296.0);
}

fn hash1(p: vec2<i32>) -> f32 {
    let h = hash2(p);
    return fract(h.x * 5.719 + h.y * 2.417);
}

// Hexagonal lattice of seeds, jittered a little: near-hexagonal columns.
const SQ3: f32 = 1.7320508;
fn seeds(p: vec2<f32>) -> vec4<f32> {
    // nearest two rows of the hex lattice
    let ry = floor(p.y / SQ3 - 0.5);
    var f1: f32 = 8.0;
    var f2: f32 = 8.0;
    var id1: vec2<i32> = vec2<i32>(0);
    var id2: vec2<i32> = vec2<i32>(0);
    for (var j = 0; j <= 2; j = j + 1) {
        let row = i32(ry) + j;
        let off = 0.5 * f32(row & 1);
        let col = i32(floor(p.x - off));
        for (var i = 0; i <= 1; i = i + 1) {
            let cell = vec2<i32>(col + i, row);
            let h = hash2(cell);
            let s = vec2<f32>(f32(cell.x) + off, SQ3 * (f32(cell.y) + 0.5))
                + (h - vec2<f32>(0.5)) * 0.42;
            let d = length(p - s);
            if (d < f1) {
                f2 = f1;
                f1 = d;
                id2 = id1;
                id1 = cell;
            } else if (d < f2) {
                f2 = d;
                id2 = cell;
            }
        }
    }
    return vec4<f32>(f1, f2 - f1, hash1(id1), hash1(id2));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p = p + vec2<f32>(u.time * 0.0031, u.time * 0.0053);
    p = p * 5.5;

    let v = seeds(p);
    let f1 = v.x;
    let to_wall = v.y;
    let h_here = v.z;
    let h_next = v.w;

    // Column heights: a few stepped levels, riding the bass, each column by
    // its own amount — a slow swell moving through the rock.
    let bass = u.bass;
    let lift = 0.30 + 0.18 * sin(u.time * 0.31 + h_here * 6.2832) + 0.5 * bass * h_here;
    let lift_n = 0.30 + 0.18 * sin(u.time * 0.31 + h_next * 6.2832) + 0.5 * bass * h_next;
    let top = floor(h_here * 4.0) * 0.25 + lift * 0.3;
    let top_n = floor(h_next * 4.0) * 0.25 + lift_n * 0.3;

    // The wall between columns: on the taller side it shows its face.
    let wall_w = 0.13;
    let wall = 1.0 - smoothstep(wall_w * 0.4, wall_w, to_wall);
    let taller = top - top_n; // > 0: this column shows its side
    // the light comes from one side of the frame; the facing of the wall
    // decides whether the side is lit or in shade
    let facing = sign(taller) * (0.5 + 0.5 * sin(h_next * 6.2832));

    // The top: flat basalt, tinted through the palette by the column's hash,
    // a radial polish toward the middle of the top.
    let tint = fract(h_here * 9.17 + 0.42);
    var rgb = u.accents[0] * (0.30 + 0.25 * fract(h_here * 3.3))
        + u.accents[1] * (0.22 * tint)
        + u.accents[2] * (0.12 * fract(h_here * 5.1));
    let polish = 1.0 - f1 * f1 * 0.30;
    rgb = rgb * (0.68 + 0.42 * polish);

    // The wall: the taller column's face, bright toward the light, dark away.
    let shade = 0.5 + 0.5 * facing;
    let wall_col = u.accents[0] * (0.05 + 0.46 * shade);
    rgb = mix(rgb, wall_col, wall * clamp(abs(taller) * 3.0, 0.4, 0.97));

    // A hairline crack between every column, always dark.
    let crack = 1.0 - smoothstep(0.015, 0.05, to_wall);
    rgb = rgb * (1.0 - 0.90 * crack);

    // the kick rings the tops; the treble puts a glint on the lit walls
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.85 + 0.25 * kick);
    rgb = rgb + u.accents[2] * (0.18 * u.treb * wall * shade);
    return vec4<f32>(rgb * u.fade, u.fade);
}
