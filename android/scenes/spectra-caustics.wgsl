// native/spectra-caustics: light bent through a water surface onto a pool
// floor — the bright web that dances on the bottom of a pool. The surface is
// a travelling field of six waves (two long from the bass, two middle from
// the mid, two fine from the treble). A parallel beam refracted through it
// focuses where the surface curves: the ray density on the floor is the
// inverse of the refracted map's Jacobian, 1/|1 - D (n-1) laplacian(h)|,
// which is the real caustic law (Snell's law + the focussing of the wave's
// curvature). Where the Jacobian passes through zero the rays pile up into a
// sharp caustic line; where it is large they are spread thin into shadow. The
// bass raises the long swells, the mid how fast they travel, the treble the
// fine ripple, so the web is the music's surface made bright.

const NREF: f32 = 1.333; // water's refractive index

// A smooth color cycling through the three accents.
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
    let t = u.time;
    let speed = 0.5 + 0.8 * u.mid;
    let D = 0.62; // how far below the surface the floor lies

    // the surface's Laplacian, summed over the six waves
    var lap = 0.0;
    // bass: two long swells (the large-scale web)
    var a = 0.20 + 0.14 * u.bass;
    var k = vec2<f32>(3.0, 2.0);
    lap -= a * dot(k, k) * sin(dot(k, p) + 0.3 + 0.85 * speed * t);
    a = 0.16 + 0.12 * u.bass;
    k = vec2<f32>(-2.4, 3.4);
    lap -= a * dot(k, k) * sin(dot(k, p) + 1.7 + 0.65 * speed * t);
    // mid: two middle ripples
    a = 0.12 + 0.09 * u.mid;
    k = vec2<f32>(7.0, -2.0);
    lap -= a * dot(k, k) * sin(dot(k, p) + 2.1 + 1.1 * speed * t);
    a = 0.08 + 0.07 * u.mid;
    k = vec2<f32>(-9.0, 5.0);
    lap -= a * dot(k, k) * sin(dot(k, p) + 0.9 + 1.3 * speed * t);
    // treb: two fine teeth (the sharp lines)
    a = 0.05 + 0.08 * u.treb;
    k = vec2<f32>(13.0, -6.0);
    lap -= a * dot(k, k) * sin(dot(k, p) + 1.4 + 1.6 * speed * t);
    a = 0.03 + 0.05 * u.treb;
    k = vec2<f32>(-16.0, 11.0);
    lap -= a * dot(k, k) * sin(dot(k, p) + 2.6 + 1.9 * speed * t);

    // the focussing: rays pile up where the Jacobian is small
    let jac = 1.0 - D * (NREF - 1.0) * lap;
    let intensity = 1.0 / max(abs(jac), 1e-3);
    // bright caustic lines where the rays converge (intensity above the
    // uniform 1 of flat water), the sharp 1/x spike kept as its core
    let caust = clamp((intensity - 1.0) * 0.5, 0.0, 1.0);
    // the shadows where the rays are spread thin
    let shadow = clamp(intensity, 0.0, 1.0);

    let kick = exp(-6.0 * fract(u.beat));
    // the pool floor: deep and cool, the caustic web hot and coloured
    let floor = u.accents[1] * (0.16 + 0.12 * u.bass) + u.accents[0] * 0.09;
    let web = gradient(0.5 + p.x * 0.8 + p.y * 0.6);
    var rgb = floor * shadow + web * caust * (1.5 + 0.5 * kick);
    // the treble brightens the finest caustic lines
    rgb = rgb + u.accents[2] * (0.12 * u.treb * caust);
    return vec4<f32>(rgb * u.fade, u.fade);
}
