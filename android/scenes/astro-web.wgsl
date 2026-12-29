// native/astro-web: the cosmic web, colored through the three accent colors.
//
// The universe's large-scale structure is a web: dark matter, starting from
// nearly smooth Gaussian noise, falls inward along the gradients of its own
// potential. Zel'dovich's approximation follows each particle by the
// potential's gradient; the density goes infinite where particle trajectories
// cross, and those caustics are the filaments and sheets of the web. Here the
// potential phi is fbm noise; a particle at x is carried to x + D grad phi
// (D the growing mode, slowly increasing), and the density at a pixel is
// high where many particles land — estimated by how small the pixel's
// preimage is, i.e. by 1/|det(I + D H(phi))| with H the Hessian, the real
// Zel'dovich caustic condition. Where the determinant approaches zero a
// filament lights. The web slowly grows as D rises; the kick makes the
// caustics flare, and the mids shift the potential's phase so the filaments
// crawl. It drifts and never repeats.

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    let a = u.accents[i % 3u];
    let b = u.accents[(i + 1u) % 3u];
    return mix(a, b, smoothstep(0.0, 1.0, f));
}

fn hash21(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(234.34, 435.345));
    let q2 = q + dot(q, q + 34.23);
    return fract(q2.x * q2.y);
}

fn vnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

// the potential: three octaves of noise, drifting slowly
fn phi(p: vec2<f32>, t: f32) -> f32 {
    let q = p + vec2<f32>(0.013 * t, 0.009 * t);
    var v = 0.0;
    var a = 0.55;
    var w = q;
    for (var i = 0; i < 3; i = i + 1) {
        v = v + a * vnoise(w);
        w = w * 2.17 + vec2<f32>(5.2, 8.9) + vec2<f32>(0.004 * t, 0.0);
        a = a * 0.5;
    }
    return v;
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let kick = exp(-6.0 * fract(u.beat));
    // a patch of the universe, ~3 potential wavelengths across
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 3.0;
    let t = u.time;
    // the growing mode: D rises slowly with time; the bass makes it surge
    let D = 0.9 + 0.35 * u.bass;
    // the music carries the potential: the mids and bass crawl the
    // filaments, so the web itself answers the track
    let tm = t * (1.0 + 0.45 * u.mid + 0.30 * u.bass);

    // the Hessian of phi by finite differences (h well above the pixel scale)
    let h = 0.06;
    let p00 = phi(p, tm);
    let ppx = phi(p + vec2<f32>(h, 0.0), tm);
    let pmx = phi(p - vec2<f32>(h, 0.0), tm);
    let ppy = phi(p + vec2<f32>(0.0, h), tm);
    let pmy = phi(p - vec2<f32>(0.0, h), tm);
    let pxy = phi(p + vec2<f32>(h, h), tm);
    let pmxy = phi(p - vec2<f32>(h, h), tm);
    let hxx = (ppx - 2.0 * p00 + pmx) / (h * h);
    let hyy = (ppy - 2.0 * p00 + pmy) / (h * h);
    let hxy = (pxy - pmxy) / (2.0 * h * h) - (ppx - pmx) / (2.0 * h * h) * 0.5 - (ppy - pmy) / (2.0 * h * h) * 0.5;

    // the Zel'dovich map's Jacobian: det(I + D H). A caustic is where it
    // nears zero. Its two eigenvalues are (hxx+hyy)/2 +- sqrt(((hxx-hyy)/2)^2 + hxy^2).
    let tr = (hxx + hyy) * 0.5;
    let dev = sqrt(max(((hxx - hyy) * 0.5) * ((hxx - hyy) * 0.5) + hxy * hxy, 0.0));
    let l1 = 1.0 + D * (tr + dev); // the two Jacobian eigenvalues
    let l2 = 1.0 + D * (tr - dev);
    // density ~ 1/(l1 l2) where both are positive (no shell-crossing yet)
    let det = l1 * l2;
    let density = 1.0 / max(det, 0.02);
    // filaments: one eigenvalue small (a sheet's edge on); nodes: both small
    let filament = exp(-abs(l2) * 6.0) * step(0.0, l1);
    let node = exp(-max(l1, l2) * 8.0) * step(0.0, min(l1, l2)) * step(min(l1, l2), 0.4);

    // the web: dim dust everywhere the density is high, bright filaments,
    // hot nodes where filaments meet
    var col = u.accents[0] * (0.06 * clamp(density * 0.15, 0.0, 1.0));
    col = col + gradient(0.5 + 0.2 * u.mid) * filament * (0.5 + 0.3 * u.mid);
    col = col + u.accents[2] * node * (0.6 + 0.5 * kick);

    // the voids: where the density is lowest, a deep dark with the cool accent
    let voidamt = smoothstep(1.2, 2.5, det);
    col = mix(col, u.accents[0] * 0.02, voidamt * 0.7);

    // filaments flicker faintly with the treble, as if the gas in them shines
    col = col * (0.9 + 0.2 * u.treb * filament);
    // kick flare on the nodes
    col = col + u.accents[1] * (node * kick * 0.4);
    return vec4<f32>(col * u.fade, u.fade);
}
