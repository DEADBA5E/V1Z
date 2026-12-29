// native/spectra-ripples: a pond seen from above, and the kick is the stone.
// Each beat drops a stone at the centre; the surface answers with the real
// deep-water gravity-wave train, whose crests satisfy the dispersion relation
// w = sqrt(g k): a wave of wavenumber k reaches radius r at age t when
// r = sqrt(g/k) t/2, so the crests follow the phase
//     phi(r, t) = -g t^2 / (4 r),
// ripples close together near the drop and opening out toward the shock front
// that races out at the wave's group speed. The sum of the last few beats'
// trains interferes into the pond's surface, the bass sets how hard the stone
// lands, and the surface is lit as water so the ripples read as depth, not
// just rings.

const TAU: f32 = 6.283185307179586;

// A smooth color cycling through the three accents.
fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

// The pond's height at p for the last few beats' stones.
fn height(p: vec2<f32>) -> f32 {
    let r = length(p) + 0.015;
    var h = 0.0;
    // one pixel, for fading detail finer than it aliases
    let px = 1.0 / max(u.resolution.x, 1.0);
    for (var k: i32 = 0; k < 5; k = k + 1) {
        let age = fract(u.beat) + f32(k); // beats since that stone
        let phase = 14.0 * age * age / r;
        let front = 0.42 * age; // the shock front's radius
        let behind = 1.0 - smoothstep(front, front + 0.35, r);
        // the ripples' wavelength here; fade them out finer than a couple px
        let wl = TAU * r * r / (14.0 * age * age + 1e-4);
        let aa = smoothstep(px, 2.0 * px, wl);
        let amp = u.bass * exp(-0.55 * age) / (1.0 + 0.8 * age);
        h = h + amp * behind * aa * cos(phase);
    }
    return h;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    let h = height(p);
    let e = 1.0 / max(u.resolution.x, 1.0);
    let hx = height(p + vec2<f32>(e, 0.0)) - height(p - vec2<f32>(e, 0.0));
    let hy = height(p + vec2<f32>(0.0, e)) - height(p - vec2<f32>(0.0, e));
    // the relief scale: treble sharpens the surface, mid steadies it
    let rel = 0.55 + 1.2 * u.treb;
    let n = normalize(vec3<f32>(-hx * rel, -hy * rel, 1.0));
    let l = normalize(vec3<f32>(0.35, 0.55, 0.76));
    let diffuse = max(dot(n, l), 0.0);
    let spec = pow(max(dot(n, normalize(l + vec3<f32>(0.0, 0.0, 1.0))), 0.0), 40.0);

    let kick = exp(-6.0 * fract(u.beat));
    // the water: deep and cool, pressed brighter where the bass lands
    let water = u.accents[1] * (0.30 + 0.30 * u.bass);
    var rgb = water * (0.5 + 0.9 * diffuse);
    // the crests catch the light as a warm sparkle
    rgb = rgb + u.accents[2] * spec * (0.8 + 0.5 * kick);
    // a pink sheen at the centre where the stones drop, and a soft edge glow
    rgb = rgb + u.accents[0] * (0.14 * smoothstep(0.4, 0.0, length(p)) + 0.05 * u.mid);
    return vec4<f32>(rgb * u.fade, u.fade);
}
