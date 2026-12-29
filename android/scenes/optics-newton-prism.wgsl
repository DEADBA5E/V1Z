// native/optics-newton-prism: Newton's experimentum crucis — one beam of
// white light into a glass prism, refracted twice, and fanned by the glass's
// dispersion into a spectrum that sweeps the wall.
//
// The geometry is real Snell, done twice per wavelength: n_air sin(th_i) =
// n_glass sin(th_t), with n_glass = n0 + disp * (lambda - lambda_mid) so each
// wavelength bends by its own amount and leaves by its own angle. Seven
// wavelengths are traced, each drawn as a broad spreading beam, and they
// overlap into a continuous fan colored between the palette's three accents —
// never a hard-coded hue. The incident beam is a wide white band; inside the
// glass the path is a dim tint; out the second face the fan opens and sweeps
// the frame.
//
// The prism sways slowly with the mids; the bass deepens the dispersion (the
// fan opens); the kick sends a pulse of brightness down the beam and out
// through the fan. The beam's height bobs on an incommensurate pair, so the
// whole figure never repeats.

// 2-D Snell: refract unit d about unit normal n (n points against d, d.n < 0);
// eta = n_in / n_out. Returns the zero vector on total internal reflection.
fn refract2(d: vec2<f32>, n: vec2<f32>, eta: f32) -> vec2<f32> {
    let c1 = -dot(d, n);
    let s2 = eta * eta * (1.0 - c1 * c1);
    if (s2 > 1.0) {
        return vec2<f32>(0.0);
    }
    let c2 = sqrt(1.0 - s2);
    return eta * d + (eta * c1 - c2) * n;
}

// A broad beam along d from o: width w0 at the start, spreading with distance.
fn beam(p: vec2<f32>, o: vec2<f32>, d: vec2<f32>, tmax: f32, w0: f32, spread: f32) -> f32 {
    let t = clamp(dot(p - o, d), 0.0, tmax);
    let r = p - (o + d * t);
    let w = w0 + spread * t;
    return (w0 * w0) / (dot(r, r) + w * w);
}

// x in [-1, 1] walks across the three accents.
fn band_color(x: f32) -> vec3<f32> {
    if (x < 0.0) {
        return mix(u.accents[0], u.accents[1], x + 1.0);
    }
    return mix(u.accents[1], u.accents[2], x);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.0;
    let t = u.time;

    // the prism sways with the mids, never repeating; the beam's height bobs
    let sway = 0.10 * sin(t * 0.29) + 0.05 * sin(t * 0.13) + 0.16 * (u.mid - 1.0);
    let c = cos(-sway);
    let s = sin(-sway);
    let q = vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);
    let beam_y = 0.35 + 0.10 * sin(t * 0.41) + 0.05 * sin(t * 0.23 + 1.7);

    // equilateral prism, apex up, in the upper-middle of the frame
    let hh = 0.42;
    let base_y = 0.02;
    let apex = vec2<f32>(0.0, base_y + hh * 1.7320508);
    let bl = vec2<f32>(-hh, base_y);
    let br = vec2<f32>(hh, base_y);

    // the beam, horizontal, from the left
    let d0 = vec2<f32>(1.0, 0.0);

    // face directions and outward normals (rotated +90 degrees)
    let fdir = normalize(apex - bl);
    let n1 = normalize(vec2<f32>(-fdir.y, fdir.x));
    let u1 = (beam_y - bl.y) / fdir.y;
    let e1 = bl + fdir * u1;

    // dispersion: per-band index; the bass opens the fan
    let kick = exp(-4.0 * fract(u.beat));
    let disp = 0.14 + 0.10 * u.bass + 0.05 * kick;
    let n_mid = 1.52;
    let n_m = n_mid;

    let fdir2 = normalize(br - apex);
    let n2 = normalize(vec2<f32>(-fdir2.y, fdir2.x));

    // the mid band's path through the glass, to the right face
    let din = refract2(d0, n1, 1.0 / n_m);
    let b = e1 - apex;
    let det = fdir2.x * (-din.y) - fdir2.y * (-din.x);
    let w = (fdir2.x * b.y - fdir2.y * b.x) / det;
    let x2 = e1 + din * w;

    // the incident beam: a wide white band up to the first face
    var rgb = u.accents[0] * 0.05;
    let pre = beam(q, vec2<f32>(-aspect * 2.0, beam_y), d0, 100.0, 0.11, 0.006);
    // the kick's pulse rides down the beam
    let pulse = exp(-2.5 * abs(q.x * 0.8 - (1.0 - fract(u.beat)) * 2.6)) * kick;
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * (0.16 * pre * (0.7 + 0.6 * kick + 0.5 * pulse));

    // inside the glass: a dim tint along the mid path
    let inner = beam(q, e1, din, w, 0.08, 0.006);
    rgb = rgb + u.accents[1] * (0.06 * inner);

    // the exit fan: seven wavelengths, each its own Snell exit, overlapping
    // into a continuous spectrum
    var fan = vec3<f32>(0.0);
    let tmax = 2.4;
    for (var i = 0; i < 7; i = i + 1) {
        let x = f32(i) / 3.0 - 1.0; // -1 .. 1
        let lam = 1.0 + 0.17 * x;
        let n = n_mid + disp * (lam - 1.0);
        let dout = refract2(din, -n2, n);
        if (dot(dout, dout) < 0.5) {
            continue;
        }
        fan = fan + band_color(x) * beam(q, x2, dout, tmax, 0.05, 0.10);
    }
    rgb = rgb + fan * (1.15 + 0.15 * u.treb);

    // the glass: a cool dim fill, the base and faces glinting with the treble
    let d_face1 = dot(q - bl, n1);
    let d_face2 = dot(q - apex, n2);
    let d_base = -(q.y - base_y);
    let inside = 1.0 - smoothstep(-0.02, 0.0, max(max(d_face1, d_face2), d_base));
    rgb = rgb + u.accents[0] * (0.07 * inside);
    rgb = rgb + u.accents[1] * (0.02 * inside * u.treb);

    // the entry and exit faces catch the light
    let face = exp(-abs(d_face1) * 60.0) + exp(-abs(d_face2) * 60.0);
    rgb = rgb + mix(u.accents[1], u.accents[2], 0.5) * (0.10 * face * (0.6 + 0.5 * kick));

    // a faint cool floor so the corners are never dead black
    let r2 = dot(in.uv - vec2<f32>(0.5), in.uv - vec2<f32>(0.5));
    rgb = rgb + u.accents[0] * (0.02 * (1.0 - r2));

    return vec4<f32>(rgb * u.fade, u.fade);
}
