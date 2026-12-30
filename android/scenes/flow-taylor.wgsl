// native/flow-taylor: a Taylor-Green vortex lattice. The exact decaying
// solution of the 2D Navier-Stokes equations is a checkerboard of
// counter-rotating vortices, u = sin x cos y e^(-2vt), v = -cos x sin y
// e^(-2vt), whose stream function is psi = sin x sin y: its level curves are
// the vortex cells, and each cell spins the opposite way to its neighbours.
// The two senses of spin carry the two warm accents, so the lattice reads as a
// two-color checkerboard of vortices. It turns and drifts on irrational
// ratios, so it never repeats. The mids spin the cells, the kick brightens
// their centres.

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // a slow turn and drift, on irrational ratios; the mids spin the lattice
    let a = u.time * (0.021 + 0.015 * u.mid);
    let ca = cos(a);
    let sa = sin(a);
    let x = p.x * 12.0;
    let y = p.y * 12.0;
    let rx = ca * x - sa * y + u.time * 0.011;
    let ry = sa * x + ca * y + u.time * 0.007;

    // the stream function of the Taylor-Green vortex array
    let psi = sin(rx) * sin(ry);

    // the two senses of spin carry the two warm accents
    let spin = sign(psi);
    let colA = u.accents[1];
    let colB = u.accents[2];
    let base = mix(colA, colB, 0.5 + 0.5 * spin);

    // each cell: bright at its centre, dark at the walls where the shear is
    let fill = smoothstep(0.05, 0.95, abs(psi));

    var rgb = u.accents[0] * 0.05;
    rgb = mix(rgb, base * (0.45 + 0.85 * fill), fill * (0.8 + 0.2 * u.bass));
    // a bright seam along the cell walls, where the vorticity is sheared out
    let wall = smoothstep(0.12, 0.0, abs(psi));
    rgb = rgb + mix(colA, colB, 0.5) * wall * 0.3;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.9 + 0.35 * kick);

    return vec4<f32>(rgb * u.fade, u.fade);
}
