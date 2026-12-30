// native/number-coprime: Euclid's orchard from above — the lattice of integer
// points, where a point is lit exactly when its coordinates are coprime
// (gcd = 1): it is the point visible from the origin, no nearer tree hiding
// it. About 6/pi^2 of the points stay lit, and the hidden ones line up along
// rays from the origin: real number theory (the Farey structure of visible
// slopes), turning slowly as a star field with dark spokes.

const CELLS: f32 = 40.0;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn gcd(a: i32, b: i32) -> i32 {
    var x = abs(a);
    var y = abs(b);
    for (var i: i32 = 0; i < 64; i = i + 1) {
        if (y == 0) {
            break;
        }
        let t = x % y;
        x = y;
        y = t;
    }
    return x;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let ca = cos(u.time * 0.038);
    let sa = sin(u.time * 0.038);
    let q = vec2<f32>(ca * p.x + sa * p.y, -sa * p.x + ca * p.y) * CELLS;

    let cell = floor(q + vec2<f32>(0.5));
    let frac = q - cell;
    let a = i32(cell.x);
    let b = i32(cell.y);
    let visible = gcd(a, b) == 1;
    let at_origin = (a == 0 && b == 0);

    let dc = frac - vec2<f32>(0.5);
    let glow = exp(-dot(dc, dc) * 9.0);
    let ang = atan2(f32(b), f32(a));
    let col = gradient(ang / 6.28318530718 * 3.0);

    // visible points burn; hidden points stay as a faint field
    var rgb = u.accents[0] * (0.03 + 0.05 * glow);
    rgb = rgb + col * (select(0.0, 0.9 * glow, visible));
    // the viewer's own tree: a warm centre
    rgb = rgb + u.accents[1] * (select(0.0, 1.4 * glow, at_origin));
    // a kick on the beat brightens and pushes toward the hot accent
    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.72 + 0.45 * kick) + u.accents[1] * (0.18 * kick);
    rgb = rgb + u.accents[2] * (0.08 * u.treb);
    return vec4<f32>(rgb * u.fade, u.fade);
}
