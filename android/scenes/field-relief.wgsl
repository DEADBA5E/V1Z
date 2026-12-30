// native/field-relief: the electric potential seen as a landscape. Charges of
// alternating sign sit in the plane, and the potential
//     V(x) = sum q_i exp(-|x - p_i|^2 / s^2)
// is drawn as a surface whose height is V, lit like liquid metal and traced
// with its own contour lines — the equipotentials. Hills rise over the
// positive charges, wells sink over the negative ones, and the whole relief
// undulates as the charges slowly wander on incommensurate orbits.
//
// The normal of the surface is analytic (the gradient of the Gaussians), so
// the shading is the true shape of the potential, not a height-map guess.

const TAU: f32 = 6.283185307179586;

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

    let s = 0.25;
    // four charges, two positive and two negative, wandering slowly
    let a1 = u.time * 0.13;
    let a2 = u.time * 0.19 + 1.7;
    let c1 = vec2<f32>(cos(a1), sin(a1)) * 0.30;
    let c2 = -c1;
    let c3 = vec2<f32>(cos(a2), sin(a2)) * 0.15 + vec2<f32>(0.06, 0.03) * u.bass;
    let c4 = -c3;

    var v = 0.0;
    var gx = 0.0;
    var gy = 0.0;
    // the four charges, summed explicitly
    {
        let d = p - c1;
        let e = exp(-dot(d, d) / (s * s));
        v += e;
        gx += -2.0 * d.x / (s * s) * e;
        gy += -2.0 * d.y / (s * s) * e;
    }
    {
        let d = p - c2;
        let e = exp(-dot(d, d) / (s * s));
        v -= e;
        gx -= -2.0 * d.x / (s * s) * e;
        gy -= -2.0 * d.y / (s * s) * e;
    }
    {
        let d = p - c3;
        let e = exp(-dot(d, d) / (s * s));
        v += e;
        gx += -2.0 * d.x / (s * s) * e;
        gy += -2.0 * d.y / (s * s) * e;
    }
    {
        let d = p - c4;
        let e = exp(-dot(d, d) / (s * s));
        v -= e;
        gx -= -2.0 * d.x / (s * s) * e;
        gy -= -2.0 * d.y / (s * s) * e;
    }

    // height and its gradient, exaggerated for relief
    let k = 2.6;
    let h = v;
    let n = normalize(vec3<f32>(-gx * k, -gy * k, 1.0));

    // a light high and to the side
    let L = normalize(vec3<f32>(0.45, -0.6, 0.66));
    let diffuse = max(dot(n, L), 0.0);
    let hdir = normalize(L + vec3<f32>(0.0, 0.0, 1.0));
    let spec = pow(max(dot(n, hdir), 0.0), 40.0);

    // base colour cycles with height (a topo tint), then lit
    var rgb = gradient(h * 1.4 + 0.2);
    rgb = rgb * (0.16 + 0.9 * diffuse);
    rgb += u.accents[1] * spec * 0.9;

    // the equipotentials: contour lines of V
    let contour = exp(-pow(0.5 - abs(fract(h * 2.4) - 0.5), 2.0) / (0.012 * 0.012));
    rgb = mix(rgb, u.accents[2] * (0.3 + 0.5 * diffuse), contour * 0.5);

    // the charges themselves, small bright beads in their hills and wells
    let bead = exp(-dot(p - c1, p - c1) * 900.0) + exp(-dot(p - c2, p - c2) * 900.0)
        + exp(-dot(p - c3, p - c3) * 900.0) + exp(-dot(p - c4, p - c4) * 900.0);
    rgb += u.accents[1] * bead * 1.2;

    let kick = exp(-6.0 * fract(u.beat));
    rgb = rgb * (0.75 + 0.4 * kick) + u.accents[1] * (0.12 * kick);
    rgb = rgb + u.accents[2] * (0.05 * u.treb);

    return vec4<f32>(rgb * u.fade, u.fade);
}
