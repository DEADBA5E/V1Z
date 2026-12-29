// native/weave-truchet: Smith's quarter-circle Truchet tiles at three
// scales, colored through the three accent colors.
//
// Each square tile carries two quarter-circle arcs, each joining the
// midpoints of two adjacent sides; a diagonal coin-flip per tile (a hash
// that never changes) decides which diagonal the arcs face. Whatever the
// flips, arcs meet arcs across every edge, so the whole plane is one
// tangle of smooth cords — the pattern Truchet published in 1704, made of
// circles by Smith in 1987. The same tangle is drawn again at a third and
// a ninth of the scale, dimmer, so the wall reads at every distance.
//
// The weave reads as motion: the kick travels out from the centre as a
// brightening of the cords (a ring a beat wide), the mid swells the cords,
// and the tile grid itself breathes a few percent. It never ends: the
// grid drifts on irrational ratios.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    return mix(u.accents[i % 3u], u.accents[(i + 1u) % 3u], smoothstep(0.0, 1.0, f));
}

// A stable hash of the tile's address: the coin-flip. Cheap integer-free
// hash (a GPU's fast math keeps enough of sin's tail at these sizes).
fn flip(cell: vec2<f32>) -> f32 {
    let h = sin(dot(cell, vec2<f32>(127.1, 311.7))) * 43758.5453;
    return step(0.0, fract(h) - 0.5);
}

// Distance to the two arcs of the tile at local coordinates f (0..1),
// diagonal chosen by m.
fn arcs(f: vec2<f32>, m: f32) -> f32 {
    // diagonal m=0: arcs about (0,0) and (1,1); m=1: about (0,1) and (1,0)
    let c0 = vec2<f32>(0.0, m);
    let c1 = vec2<f32>(1.0, 1.0 - m);
    return min(abs(length(f - c0) - 0.5), abs(length(f - c1) - 0.5));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));
    // the drift, irrational; and the breathe
    p = p + vec2<f32>(0.0191 * t, 0.0127 * t);
    let breathe = 1.0 + 0.04 * sin(0.013 * t * TAU) + 0.02 * kick;
    p = p * breathe;

    var rgb = u.accents[2] * 0.04 + vec3<f32>(0.010);

    // three scales of the same tangle
    for (var level = 0; level < 3; level = level + 1) {
        let sc = 7.0 * pow(3.0, f32(level)) * 0.33334; // ~2.33, 7, 21 tiles a screen-height
        let g = p * sc;
        let cell = floor(g);
        let f = g - cell;
        let m = flip(cell + f32(level) * 57.0);
        let d = arcs(f, m) / sc; // back to screen units
        // cord half-width swells with the mid
        let w = (0.16 + 0.05 * u.mid) / sc;
        let aa = 1.8 / u.resolution.y;
        let on = 1.0 - smoothstep(w - aa, w + aa, d);
        // the ring the kick sends out: cords brighten as it passes
        let r = length(p);
        let ring = exp(-30.0 * abs(r - 0.55 * fract(u.beat * 0.5)));
        let hue = gradient(0.16 * (cell.x + cell.y) / sc + 0.13 * f32(level) + 0.011 * t);
        let glow = 0.30 + 0.55 * ring * kick + 0.10 * u.treb;
        rgb = rgb + hue * (on * glow * (0.9 - 0.25 * f32(level)));
        // the cord's roundness: a dark rim inside the cord
        let rim = 1.0 - smoothstep(w * 0.2, w, d);
        rgb = rgb * (1.0 - 0.18 * rim * on);
    }
    rgb = rgb * (0.82 + 0.26 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
