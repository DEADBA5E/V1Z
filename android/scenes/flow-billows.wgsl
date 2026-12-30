// native/flow-billows: Kelvin-Helmholtz billows. Two layers of fluid sliding
// past each other are unstable: the shear between them rolls the interface
// into a row of cats-eye vortices. The exact steady shape of that roll-up is
// the Stuart vortex, whose streamlines are the level curves of
// ln(cosh(y) + rho cos(x)): below rho = 1 the sheet is a wave, and as rho
// passes 1 it rolls into a street of cats-eyes. Here rho breathes across that
// threshold with the mids, so the sheet never stops rolling up and flattening
// out again. The light layer above, the dark below, and between them the
// rolled band of dye.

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
    // the billows travel downstream with the current
    let x = p.x * 5.0 + u.time * 0.06;
    let y = p.y * 5.0;

    // roll up with the mids, breathing across the cats-eye threshold rho = 1
    let rho = 1.0 + 0.14 * sin(u.time * 0.23) + 0.1 * u.mid;

    // the Stuart vortex stream function (cosh via exp for the phone's fast math)
    let cy = 0.5 * (exp(y) + exp(-y));
    let arg = cy + rho * cos(x);
    // where the argument turns negative the point is inside a rolled vortex core
    let core = step(arg, 0.0);
    let psi = log(max(arg, 1e-4));

    // two layers: the light fluid above, the dark below
    let above = 1.0 - smoothstep(0.0, 0.6, y);
    var rgb = mix(u.accents[0] * 0.05, u.accents[1] * 0.6, above);

    // the rolled band of dye near the shear, its streamlines the level curves
    let near = smoothstep(1.5, 0.35, abs(y));
    let band = 0.5 + 0.5 * cos(psi * 6.0 + 1.3);
    let roll = smoothstep(0.1, 0.9, band) * near;
    rgb = mix(rgb, gradient(band * 1.1 + u.time * 0.005), roll);
    // the rolled cats-eyes: solid, bright vortices
    rgb = mix(rgb, u.accents[1] * 0.9, core);
    // a bright rim where the rolled core meets the sheet
    let rim = smoothstep(0.15, 0.0, abs(arg)) * near;
    rgb = rgb + u.accents[2] * rim * 0.3;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.9 + 0.34 * kick);

    return vec4<f32>(rgb * u.fade, u.fade);
}
