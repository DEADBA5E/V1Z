// native/optics-grimaldi-lens: a point source, a singlet lens, and what the
// light does past it — Grimaldi's focus, drawn as the light itself. Rays run
// in as a fan, refract at the glass, and converge; the marginal rays come
// short (spherical aberration) and their family's envelope is the bright
// caustic spike from the paraxial focus back toward the glass. At the
// paraxial focus the wave answer: the Airy disk and its rings.
//
// The physics: a thin lens bends a ray at height y by y / f(y); a real
// singlet has f(y) = f0 / (1 + sa (y/h)^2), so the outer rays cross the
// axis short of the paraxial focus. The bending is chromatic: each palette
// band bends by its own (n - 1), so the three foci sit at three distances
// and the spike carries the palette along its length.
//
// The music: the source bobs on an incommensurate pair of sines (the fan
// sweeps, never repeating), the bass opens the aperture so the cone
// breathes, the kick sends a pulse of light down the axis and flares the
// focus, the treble shimmers the rings. The bench sways slowly.

// Distance from p to the ray from o along d (unit) over t in [0, tmax], as
// a Lorentzian glow: 1 on the ray, falling as 1/r^2.
fn glow(p: vec2<f32>, o: vec2<f32>, d: vec2<f32>, tmax: f32, w2: f32) -> f32 {
    let t = clamp(dot(p - o, d), 0.0, tmax);
    let r = p - (o + d * t);
    return w2 / (dot(r, r) + w2);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.0;
    let t = u.time;

    // the bench sways a little, forever, and the source bobs incommensurately
    let sway = 0.09 * sin(t * 0.23) + 0.04 * sin(t * 0.11);
    let c = cos(sway);
    let s = sin(sway);
    let q = vec2<f32>(c * p.x - s * p.y, s * p.x + c * p.y);

    let kick = exp(-4.0 * fract(u.beat));
    let sy = 0.20 * sin(t * 0.37) + 0.10 * sin(t * 0.19 + 1.3);

    // the bench: source far left, lens near the middle, focus right
    let src = vec2<f32>(-0.95 * aspect, sy);
    let xl = -0.18 * aspect;
    // aperture breathes with the bass and the kick
    let h = 0.62 + 0.16 * u.bass + 0.08 * kick;
    // paraxial focus distance; the whole train breathes slightly
    let f0 = 0.86 * aspect * (1.0 + 0.05 * sin(t * 0.17));
    let focus = vec2<f32>(xl + f0, sy * 0.15);
    // spherical aberration: marginal rays come short
    let sa = 0.55 + 0.12 * sin(t * 0.13);

    let w2 = 0.0011 + 0.0005 * u.bass;
    let nrays = 20;
    var pre = 0.0;
    var post = vec3<f32>(0.0);
    var cau = vec3<f32>(0.0);
    for (var i = 0; i < nrays; i = i + 1) {
        let fi = (f32(i) + 0.5) / f32(nrays);
        let y = (fi * 2.0 - 1.0) * h;
        let pl = vec2<f32>(xl, y);
        // in from the source to the glass
        let din = normalize(pl - src);
        pre = pre + glow(q, src, din, length(pl - src), w2);
        // out: toward the band's own axis crossing
        let fm = f0 / (1.0 + sa * (y / h) * (y / h));
        // chromatic per-band focal scale (n - 1) ratios, exaggerated to read
        for (var b = 0; b < 3; b = b + 1) {
            let fb = fm * (0.94 + 0.06 * f32(b));
            let dout = normalize(vec2<f32>(fb, -y));
            let g = glow(q, pl, dout, 2.4 * f0, w2);
            post[b] = post[b] + g;
            cau[b] = cau[b] + g * g;
        }
    }

    // the wave at the paraxial focus: Airy disk and rings, (2 J1(x)/x)^2
    // with the ring spacings honest to J1's asymptote (zeros at n*pi).
    let fr = length(q - focus);
    let x = fr * 34.0;
    let j = sin(x) / max(x, 0.16);
    let airy = j * j / (1.0 + x * x * 0.012);
    let airy_bright = 1.2 + 1.1 * kick + 0.4 * u.treb;

    // a kick pulse rides down the axis and out through the cone
    let pulse = exp(-2.5 * abs(q.x - xl - f0 * (1.0 - fract(u.beat)))) * kick;

    // the caustic spike: where rays of every band pile up, the light is white
    let pile = cau.x + cau.y + cau.z;

    var rgb = u.accents[0] * 0.06;
    // the incoming fan is all bands together
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * (0.10 * pre * (0.7 + 0.5 * kick));
    // the converging cone, each band in its accent
    rgb = rgb + u.accents[0] * (0.12 * post.x)
        + u.accents[1] * (0.12 * post.y)
        + u.accents[2] * (0.12 * post.z);
    // the caustic fire: bright, hot, in the palette's sum
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * (0.0060 * pile);
    rgb = rgb + u.accents[2] * (0.00055 * pile * pile);
    // the Airy disk at the focus
    rgb = rgb + u.accents[1] * (0.9 * airy * airy_bright)
        + u.accents[2] * (0.45 * airy * airy * airy_bright);
    // the kick's pulse of light
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * (0.05 * pulse);
    // the lens: a bright sliver of glass where the aperture is
    let lens = exp(-pow((q.x - xl) * 16.0, 2.0)) * exp(-pow(q.y / (h * 1.2), 6.0));
    rgb = rgb + mix(u.accents[1], u.accents[2], 0.5) * (0.55 * lens);
    // the source: a hot star, flaring with the kick
    let sd = length(q - src);
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * (0.12 / (sd * sd / (0.001 + 0.002 * kick) + 1.0));

    // a faint cool floor so the corners are never dead black
    let r2 = dot(in.uv - vec2<f32>(0.5), in.uv - vec2<f32>(0.5));
    rgb = rgb + u.accents[0] * (0.02 * (1.0 - r2));

    return vec4<f32>(rgb * u.fade, u.fade);
}
