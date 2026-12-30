// native/complex-sphere: the Riemann sphere — domain coloring of f(z) = z^2 lifted to the
// sphere by stereographic projection, so the whole extended plane (with infinity) is one object.
// hue is arg(z^2) = 2 arg z, so the accent wheel winds twice around the sphere, ramifying at the
// two poles (z = 0 and z = infinity), and brightness rings are |z^2| = 2^n. A ray is cast per
// pixel; the sphere turns on two incommensurable angles (the kick speeds the turn) and is lit
// from the front with a rim from behind, so it reads as a solid planet. Rays that miss fall to a
// dark accent field with faint stars.

const TAU: f32 = 6.283185307179586;
const LN2: f32 = 0.6931471805599453;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn domain_color(arg: f32, m: f32, band_fade: f32, dark: f32, spacing: f32) -> vec3<f32> {
    let hue = gradient(fract(arg / TAU));
    var band = 0.5 + 0.5 * cos(TAU * m / spacing);
    band = band * band_fade + 0.5 * (1.0 - band_fade);
    var v = 0.42 + 0.58 * band;
    v = v * (1.0 - 0.85 * dark);
    return hue * v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let x = (in.uv.x - 0.5) * aspect;
    let y = 0.5 - in.uv.y;
    let t = u.time;
    let kick = exp(-6.0 * fract(u.beat));

    // camera at (0,0,-2.6), sphere radius 1 at the origin
    let ox = 0.0;
    let oy = 0.0;
    let oz = -2.6;
    let dx0 = x * 2.0;
    let dy0 = y * 2.0;
    let dz0 = 2.6;
    let linv = inverseSqrt(dx0 * dx0 + dy0 * dy0 + dz0 * dz0);
    let dx = dx0 * linv;
    let dy = dy0 * linv;
    let dz = dz0 * linv;
    let b = ox * dx + oy * dy + oz * dz;
    let c = ox * ox + oy * oy + oz * oz - 1.0;
    let disc = b * b - c;

    if (disc < 0.0) {
        // background: dark accent field with faint stars
        let rad = length(vec2<f32>(x, y));
        var bg = 0.05 + 0.05 * (1.0 - smoothstep(0.0, 0.9, rad));
        let star = max(0.0, sin(x * 53.0 + y * 17.0) * sin(y * 47.0 - x * 23.0) - 0.93) * 20.0;
        bg = bg + 0.10 * star;
        return vec4<f32>(vec3<f32>(u.accents[0].x * bg + u.accents[2].x * 0.4 * star,
                                   u.accents[0].y * bg + u.accents[2].y * 0.4 * star,
                                   u.accents[0].z * bg + u.accents[2].z * 0.4 * star) * u.fade, u.fade);
    }
    let s = -b - sqrt(disc);
    let px = ox + s * dx;
    let py = oy + s * dy;
    let pz = oz + s * dz;

    // turn the sphere on two incommensurable angles, the kick speeds it
    let a1 = (0.21 + 0.2 * u.bass) * t;
    let a2 = 0.13 * t;
    let c1 = cos(a1);
    let s1 = sin(a1);
    let qx = px * c1 - py * s1;
    let qy = px * s1 + py * c1;
    let qz = pz;
    let c2 = cos(a2);
    let s2 = sin(a2);
    let rx = qx * c2 + qz * s2;
    let rz = -qx * s2 + qz * c2;
    let ry = qy;

    // stereographic from the north pole: z = (X + i Y) / (1 - Z)
    let den = 1.0 - rz;
    if (den < 1e-6) {
        // z = infinity, f(z) = z^2 = infinity: the bright north pole
        return vec4<f32>(u.accents[2] * 0.9 * u.fade, u.fade);
    }
    let zx = rx / den;
    let zy = ry / den;
    // f(z) = z^2
    let fr = zx * zx - zy * zy;
    let fi = 2.0 * zx * zy;
    let m = 0.5 * log(max(fr * fr + fi * fi, 1e-30));
    let arg = atan2(fi, fr);
    let bf = smoothstep(0.05, 0.5, length(vec2<f32>(zx, zy)));
    let col = domain_color(arg, m, bf, 0.0, LN2);

    // front-top-left key light and a rim from behind
    let lx = -0.32;
    let ly = 0.55;
    let lz = -0.77;
    let ll = inverseSqrt(lx * lx + ly * ly + lz * lz);
    let ndl = max(0.0, rx * lx * ll + ry * ly * ll + rz * lz * ll);
    let rim = max(0.0, -rz);
    let shade = clamp(0.40 + 0.75 * ndl + 0.25 * rim * rim + 0.10 * u.treb, 0.2, 1.4);
    var rgb = col * shade;
    rgb = rgb * (0.85 + 0.25 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
