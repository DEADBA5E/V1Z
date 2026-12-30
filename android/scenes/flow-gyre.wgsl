// native/flow-gyre: the double gyre. Two side-by-side recirculating cells, the
// standard model of a slowly changing flow, whose dividing surface between the
// lobes breathes as the gyres trade fluid: psi = A sin(pi f(x,t)) sin(pi y)
// with f = a x^2 + b x, a = eps sin(w t), b = 1 - 2 eps sin(w t). The level
// curves are the streamlines: nested closed loops inside each lobe. The two
// lobes carry the two warm accents and slowly trade them across the moving
// saddle, whose dividing manifold glows. The mids swell the lobes.

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

const PI: f32 = 3.14159265358979;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);

    // the domain [0,2]x[0,1], centred
    let x = p.x * 2.0 + 1.0;
    let y = p.y * 1.6 + 0.5;

    // the gyres breathe on the standard parameters (eps 0.25, period ~ 10 s),
    // and the mids swell the lobes
    let eps = 0.25;
    let s = sin(u.time * 0.6283185307);
    let f = eps * s * x * x + (1.0 - 2.0 * eps * s) * x;
    let amp = 0.075 + 0.05 * u.mid;
    let psi = amp * sin(PI * f) * sin(PI * y);
    // the saddle of the dividing streamline between the lobes
    let saddle = 1.0 - 0.5 / (0.5 + eps * s);

    let strength = abs(psi);
    // the lobe interior, brighter toward each gyre's centre
    let fill = smoothstep(0.02, 0.08, strength);
    // the streamlines: nested closed loops inside each lobe
    let ring = 1.0 - smoothstep(0.0, 0.3, abs(sin(strength * 120.0)));

    // the two lobes carry the two warm accents, traded across the moving saddle
    let base = mix(u.accents[1], u.accents[2], smoothstep(saddle - 0.25, saddle + 0.25, x));

    var rgb = u.accents[0] * 0.05;
    rgb = mix(rgb, base * (0.4 + 0.6 * fill), fill);
    rgb = rgb + base * ring * 0.45;
    // the dividing manifold glows in the accent's light
    let split = smoothstep(0.05, 0.0, abs(x - saddle));
    rgb = rgb + u.accents[2] * split * 0.5;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.88 + 0.36 * kick);

    return vec4<f32>(rgb * u.fade, u.fade);
}
