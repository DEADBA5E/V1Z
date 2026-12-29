// native/optics-cardioid-caustic: the caustic in the coffee cup — parallel
// light into a bright ring, and the inside of the ring answers with the
// nephroid: the two-cusped curve that is the envelope of the reflected rays.
//
// The physics: a ray parallel to the axis meets the circle's inner wall at
// C at angle th, reflects by r = d - 2 (d.n) n, and travels on. The family's
// envelope is the catacaustic of the circle, which is exactly the nephroid
// x = (R/2)(3 cos th - 2 cos^3 th), y = R sin^3 th: cusps at +-R/2 on the
// light's axis, wings swelling to touch the rim at the top and bottom. One
// ray is nothing; here the envelope is drawn as the light it is, a bright
// curve whose far cusp burns, and the individual reflected rays are faint
// threads underneath it.
//
// The light's direction turns slowly on an incommensurate rate, so the
// caustic wheels around the rim forever and never repeats. The kick
// brightens the lamp; the bass widens the beam's spread; the treble
// shimmers the threads.

const RAYS: i32 = 26;     // faint reflected threads under the caustic
const CAUSTIC: i32 = 64;  // samples of the nephroid envelope

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(aspect, 1.0) * 2.2;

    // the lamp: its direction turns forever, never repeating; kick brightens
    let lang = u.time * 0.041 + 0.4 * sin(u.time * 0.013);
    let dir = vec2<f32>(cos(lang), sin(lang));
    let kick = exp(-4.0 * fract(u.beat));
    let lamp = 0.8 + 0.5 * kick;

    // the cup: a ring of radius R, breathing slightly with the mids
    let rr = 0.72 * (1.0 + 0.04 * (u.mid - 1.0) + 0.02 * sin(u.time * 0.029));

    // rotate the pixel into the light's frame: the caustic is fixed there
    let ca = cos(-lang);
    let sa = sin(-lang);
    let pl = vec2<f32>(ca * p.x - sa * p.y, sa * p.x + ca * p.y);

    // the faint reflected threads, for the light's texture
    var acc = 0.0;
    let w2 = 0.0005 + 0.0003 * u.bass;
    for (var i = 0; i < RAYS; i = i + 1) {
        let fi = (f32(i) + 0.5) / f32(RAYS);
        let off = (fi * 2.0 - 1.0) * rr * 0.995;
        let nrm = vec2<f32>(-dir.y, dir.x);
        let cc = nrm * off - dir * sqrt(max(rr * rr - off * off, 0.0));
        let n = cc / rr;
        let nn = select(n, -n, dot(dir, n) > 0.0);
        let refl = dir - 2.0 * dot(dir, nn) * nn;
        let tmax = dot(-2.0 * cc, refl) * 1.05;
        let rel = p - cc;
        let tt = clamp(dot(rel, refl), 0.0, max(tmax, 0.0));
        let d2 = dot(rel - refl * tt, rel - refl * tt);
        acc = acc + w2 / (d2 + w2);
    }

    // the caustic: the nephroid envelope, a bright curve in the light frame
    var cau = 0.0;
    let wc = 0.00028 + 0.00014 * u.bass;
    for (var i = 0; i < CAUSTIC; i = i + 1) {
        let th = f32(i) / f32(CAUSTIC) * 6.2831853;
        let th2 = f32(i + 1) / f32(CAUSTIC) * 6.2831853;
        let ax = rr * 0.5 * (3.0 * cos(th) - 2.0 * cos(th) * cos(th) * cos(th));
        let ay = rr * sin(th) * sin(th) * sin(th);
        let bx = rr * 0.5 * (3.0 * cos(th2) - 2.0 * cos(th2) * cos(th2) * cos(th2));
        let by = rr * sin(th2) * sin(th2) * sin(th2);
        let sx = bx - ax;
        let sy = by - ay;
        let seg2 = sx * sx + sy * sy;
        let rel = pl - vec2<f32>(ax, ay);
        let tt = clamp(dot(rel, vec2<f32>(sx, sy)) / seg2, 0.0, 1.0);
        let qq = rel - vec2<f32>(sx, sy) * tt;
        let d2 = dot(qq, qq);
        cau = cau + wc / (d2 + wc);
    }

    // the far cusp (the light's far side) burns; the wings fall off toward it
    let cusp = smoothstep(-rr * 0.5, rr * 0.5, pl.x);

    // color: dark coffee, the threads faint, the caustic bright
    var rgb = u.accents[0] * 0.05;
    rgb = rgb + u.accents[1] * (0.030 * acc * lamp * (0.5 + 0.5 * u.treb));
    // the caustic line itself: hot in the palette, flaring at the far cusp
    rgb = rgb + u.accents[1] * (0.30 * cau * lamp);
    rgb = rgb + u.accents[2] * (0.55 * cau * cau * lamp * (0.55 + 0.45 * cusp));
    rgb = rgb + (u.accents[0] + u.accents[1] + u.accents[2]) * (0.16 * cau * cau * cau * cusp * cusp * lamp);

    // the rim of the cup: a bright ring, glinting where the light arrives
    let rd = abs(length(p) - rr);
    let glint = 0.5 + 0.5 * dot(normalize(p + vec2<f32>(1e-4)), -dir);
    rgb = rgb + mix(u.accents[0], u.accents[1], glint) * (0.42 * exp(-rd * rd / (0.004 + 0.004 * u.bass)));

    // the dark coffee inside, a breath of the cool accent
    let inside = 1.0 - smoothstep(rr - 0.05, rr, length(p));
    rgb = rgb + u.accents[0] * (0.05 * inside);

    // a faint cool floor so the corners are never dead black
    let r2 = dot(in.uv - vec2<f32>(0.5), in.uv - vec2<f32>(0.5));
    rgb = rgb + u.accents[0] * (0.02 * (1.0 - r2));

    return vec4<f32>(rgb * u.fade, u.fade);
}
