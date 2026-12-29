// native/terrain-limb: a planet's limb with Rayleigh-scattered atmosphere.
//
// A gas giant seen edge-on: its disc fills the lower frame and its limb is a
// bright arc against space. Above the limb the atmosphere scatters sunlight —
// the glow falls off as exp(-h/H), the scale height of an atmosphere, and its
// colour reddens toward the sun's side (short wavelengths scatter away first,
// what's left of the beam at the tangent is the sunset end of the palette).
// The disc keeps a lit crescent, faint cloud bands, and a bright scattering rim
// hugging the surface. The bass swells the atmosphere, a kick brightens the
// crescent, and the treble makes the stars twinkle.

fn hash(p: vec2<f32>) -> f32 {
    let p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    let q = p3 + dot(p3, p3.yzx + 33.33);
    return fract((q.x + q.y) * q.z);
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    // the planet: centre below the frame, its top limb near the midline
    let p = (uv - 0.5) * vec2<f32>(aspect, 1.0) * 2.2;
    let centre = vec2<f32>(0.0, -0.85);
    let R = 0.72;
    let q = p - centre;
    let r = length(q);

    let sun = normalize(vec2<f32>(0.75, -0.35)); // sun to the right, low
    let side = clamp(dot(q / max(r, 0.0001), sun), -1.0, 1.0);

    var rgb: vec3<f32>;

    if (r < R) {
        // the disc: a lit crescent on the sun side, night on the other
        let nd = sqrt(max(R * R - r * r, 0.0));
        let n = normalize(vec3<f32>(q.x, q.y, nd));
        let s3 = normalize(vec3<f32>(sun.x, sun.y, 0.35));
        let day = smoothstep(-0.15, 0.35, dot(n, s3));

        // faint horizontal cloud bands across the disc, drifting as it rotates
        let bands = 0.5 + 0.5 * sin(q.y * 22.0 + 2.0 * sin(q.x * 9.0 + u.time * 0.4));

        let daycol = mix(u.accents[1], u.accents[2], 0.4) * (0.35 + 0.55 * bands);
        let nightcol = u.accents[1] * 0.05;
        let body = mix(nightcol, daycol, day);

        // the scattering rim rings the whole limb, bright on the sun side
        let limb = 1.0 - smoothstep(0.0, 0.14, R - r);
        let rimcol = mix(u.accents[1], u.accents[0], 0.5 - 0.5 * side) * 1.2;
        rgb = body + rimcol * limb * 0.8;
    } else {
        // the sky above the limb
        let b = r - R;
        // Rayleigh glow: exp falloff with scale height H, widened by the bass
        let H = 0.06 + 0.07 * u.bass;
        let glow = exp(-b / H);
        // redden toward the sun's tangent, scatter cyan away from it
        let phase = 0.5 + 0.5 * side;
        let atmcol = mix(u.accents[1] * 1.4, u.accents[0] * 1.2, phase);
        rgb = atmcol * glow * 1.25;

        // space: near-black cool, and a scattering of stars
        let space = mix(vec3<f32>(0.0), u.accents[1], 0.04);
        rgb += space;
        if (b > 0.25) {
            let sp = floor(p * 120.0);
            let star = smoothstep(0.997, 0.9996, hash(sp));
            let twinkle = 0.5 + 0.5 * sin(u.time * 3.0 + hash(sp) * 40.0);
            rgb += vec3<f32>(star) * (0.5 + 0.7 * u.treb) * twinkle;
        }
    }

    // a kick brightens the crescent and the rim
    let kick = exp(-5.0 * fract(u.beat));
    rgb = rgb * (1.0 + 0.14 * kick) + u.accents[2] * (0.06 * kick);

    let g = pow(max(rgb, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(g * u.fade, u.fade);
}
