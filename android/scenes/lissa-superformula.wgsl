// native/lissa-superformula: Gielis's superformula — one formula for a zoo of
// flowers, stars and polygons — morphing forever through its parameter space.
//
//     r(theta) = ( |cos(m theta/4)|^n2 + |sin(m theta/4)|^n3 )^(-1/n1)
// folds the circle's symmetries and the exponents' pinch into shapes from
// rounded triangles to ten-armed starfish. The shape here is drawn as a
// first-order distance field: the radial residual r - r_sf(theta), divided by
// the length of its gradient (the derivative taken by a central difference),
// so the rim reads at a constant width whatever the local pinch. m breathes
// from two to ten arms on one tide; the three exponents drift on three more,
// incommensurate, so no shape is quite seen twice; the kick sharpens n1, the
// arms spike with the beat, the mids bend the arm count and the bass swells
// the whole shape. The shape is filled with a soft radial shade, rimmed in
// the hot accent, and turns slowly on a fifth tide.

const TAU: f32 = 6.283185307179586;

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

// The superformula's radius at angle th, clamped into a sane range.
fn r_sf(th: f32, m: f32, n1: f32, n2: f32, n3: f32) -> f32 {
    let q = m * th * 0.25;
    let t1 = pow(abs(cos(q)), n2);
    let t2 = pow(abs(sin(q)), n3);
    return clamp(pow(max(t1 + t2, 1e-4), -1.0 / n1), 0.02, 0.95);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let kick = exp(-6.0 * fract(u.beat));
    let r = length(p);
    // the shape turns on its own slow tide
    let th = atan2(p.y, p.x) - TAU * fract(u.time / 89.0);
    // m breathes the arm count and the mids bend it; the exponents drift on
    // incommensurate tides
    let m = 6.0 + 4.0 * sin(TAU * u.time / 71.0) + 1.2 * (u.mid - 0.9);
    let n1 = clamp(1.6 + 0.9 * sin(TAU * u.time / 43.0 + 1.7) + 0.8 * kick, 0.6, 4.5);
    let n2 = 1.2 + 0.8 * sin(TAU * u.time / 37.0 + 0.4);
    let n3 = 1.2 + 0.8 * sin(TAU * u.time / 53.0 + 2.9);
    // the bass swells the whole shape
    let sw = 0.28 * (0.85 + 0.20 * clamp(u.bass, 0.0, 1.0));
    // first-order distance to the rim: radial residual over gradient length
    let rs = sw * r_sf(th, m, n1, n2, n3);
    let h = 0.003;
    let dr = sw * (r_sf(th + h, m, n1, n2, n3) - r_sf(th - h, m, n1, n2, n3)) / (2.0 * h);
    let dist = abs(r - rs) / sqrt(1.0 + (dr / max(r, 0.05)) * (dr / max(r, 0.05)));
    let inside = r < rs;
    // the rim: a bright band of constant width; the halo either side
    let wd = 0.0022 * (1.0 + 0.4 * kick);
    let core = 1.0 - smoothstep(wd * 0.5, wd, dist);
    let halo = exp(-dist / 0.025);
    var rgb: vec3<f32>;
    if (inside) {
        // a soft radial shade sinking from the rim to the heart
        let shade = pow(clamp(1.0 - r / max(rs, 0.05), 0.0, 1.0), 1.5);
        rgb = mix(u.accents[0] * 0.10, u.accents[1] * 0.30, shade);
    } else {
        rgb = u.accents[0] * 0.05;
    }
    rgb = rgb + u.accents[2] * (core * (0.9 + 0.3 * kick));
    rgb = rgb + u.accents[1] * (halo * 0.45);
    // the treble adds a faint sparkle to the halo
    rgb = rgb + u.accents[2] * (0.05 * u.treb * halo);
    return vec4<f32>(rgb * u.fade, u.fade);
}
