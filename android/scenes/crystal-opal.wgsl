// native/crystal-opal: precious opal, the stone that is a crystal of
// equal-sized silica spheres settled out of water, close-packed in layers.
// Light diffracting off the ordered spheres is what plays color across it:
// each little dome throws a color by the angle its surface makes to the
// eye, and the color slides as the stone or the light moves. Here the
// domes are drawn true — a hexagonal packing of spheres, each shaded as a
// ball — and their color is the palette's three accents pushed through by
// the sphere's own normal, so the play-of-color works whatever the accents
// are. The bass breathes the lattice; the treble puts fire on the rims;
// the kick swells the light.

const SQ3: f32 = 1.7320508;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    var p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    p = p + vec2<f32>(u.time * 0.0049, u.time * 0.0083);
    // the lattice breathes with the bass
    p = p * (9.0 * (1.0 - 0.05 * u.bass));

    // hexagonal packing: find the sphere under this pixel
    let row_f = floor(p.y / SQ3 - 0.5);
    var best: f32 = 8.0;
    var bid: vec2<f32> = vec2<f32>(0.0);
    var local: vec2<f32> = vec2<f32>(0.0);
    for (var j = 0; j <= 2; j = j + 1) {
        let row = i32(row_f) + j;
        let off = 0.5 * f32(row & 1);
        let col = i32(floor(p.x - off));
        for (var i = 0; i <= 1; i = i + 1) {
            let cell = vec2<i32>(col + i, row);
            let c = vec2<f32>(f32(cell.x) + off, SQ3 * (f32(cell.y) + 0.5));
            let d = length(p - c);
            if (d < best) {
                best = d;
                local = p - c;
                bid = vec2<f32>(f32(cell.x), f32(cell.y));
            }
        }
    }

    // the sphere: a ball of radius a little under half the spacing
    let r = 0.52;
    var rgb: vec3<f32>;
    let kick = exp(-6.0 * fract(u.beat));
    if (best < r) {
        // the ball's normal, and its facing to the eye
        let h = sqrt(max(r * r - best * best, 0.0));
        let n = normalize(vec3<f32>(local, h));
        // play-of-color: the palette cycles across each dome by the angle
        // its surface makes to the eye, drifted so it never sits still
        let wander = u.time * 0.19;
        let t = n.x * 0.85 + n.y * 0.65 + n.z * 0.45
            + 0.55 * sin(wander + bid.x * 0.83 + bid.y * 1.29);
        let x = fract(t) * 3.0;
        let i = u32(x);
        let f = x - f32(i);
        let a = u.accents[i % 3u];
        let b = u.accents[(i + 1u) % 3u];
        var col = mix(a, b, smoothstep(0.0, 1.0, f));
        // the ball's own shading: lit from above-left, rimmed with fire
        let lamp = normalize(vec3<f32>(-0.45, 0.6, 0.55));
        let lit = max(dot(n, lamp), 0.0);
        col = col * (0.30 + 1.0 * lit);
        // the rim burns: where the normal turns away the diffracted color flares
        let rim = pow(1.0 - n.z, 2.5);
        col = col + u.accents[1] * (rim * (0.5 + 0.4 * u.treb));
        rgb = col;
    } else {
        // the matrix between the spheres: dark potch, a trace of the cool accent
        let gap = (best - r) / (SQ3 * 0.5 - r);
        rgb = u.accents[0] * (0.035 + 0.05 * clamp(gap, 0.0, 1.0));
    }

    rgb = rgb * (0.88 + 0.24 * kick);
    rgb = rgb + u.accents[2] * (0.06 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
