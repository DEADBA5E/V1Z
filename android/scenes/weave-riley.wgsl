// native/weave-riley: an op-art field that breathes, in the manner of
// Bridget Riley's "Current" and "Cataract", colored through the accents.
//
// Riley's field is a family of stripes of even width, warped by a slow
// wave; the eye reads the warp as motion and depth because the stripes'
// density is the wave's derivative — they bunch where the wave is steep
// and open where it is flat. This field is exactly that: the stripe phase
// is the integral of a frequency that follows a travelling wave packet, so
// the stripes bunch and open as the packet runs along the field. A second
// packet runs the other way, and where the two cross the field shivers.
//
// The stripes are two accents, dark against bright, sharp as screenprint
// ink. The bass is the wave's amplitude — the field heaves on the drop and
// rests in the break; the kick sends the packet harder down the field. The
// packets are solitons on an endless line of stripes: it never ends and
// never starts over.

const TAU: f32 = 6.283185307179586;

fn gradient(t: f32) -> vec3<f32> {
    let x = fract(t) * 3.0;
    let i = u32(x);
    let f = x - f32(i);
    return mix(u.accents[i % 3u], u.accents[(i + 1u) % 3u], smoothstep(0.0, 1.0, f));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let p = (in.uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / aspect);
    let t = u.time;
    let bass = u.bass;
    let kick = exp(-6.0 * fract(u.beat));

    // The field's slow turn: the stripe direction wanders, never closing.
    let dir = 0.055 * t;
    let ax = vec2<f32>(cos(dir), sin(dir)); // across the stripes
    let al = vec2<f32>(-ax.y, ax.x);        // along the stripes
    let s = dot(p, ax);
    let l = dot(p, al);

    // Two wave packets running opposite ways along the stripes; the bass is
    // their amplitude, the kick deepens the nearer one for a beat.
    let c1 = 1.8 * fract(0.031 * t) - 0.9;
    let c2 = 0.9 - 1.8 * fract(0.0227 * t + 0.5);
    let w1 = exp(-30.0 * (l - c1) * (l - c1));
    let w2 = exp(-30.0 * (l - c2) * (l - c2));
    let amp = (0.5 + 0.5 * bass);

    // The wave: stripes slide along themselves (the warp) and bunch (the
    // frequency's rise and fall is the wave's slope). The bunching is the
    // whole effect: the phase is K*s plus the packet, so the stripes'
    // density follows the packet's derivative.
    let warp = 0.30 * amp * ((1.0 + 1.2 * kick) * w1 - 0.7 * w2);
    let sw = s + warp;
    // phase: a base frequency, plus the packet's compression where it is
    // steep — the stripes visibly tighten and loosen
    let bunch = (l - c1) * w1; // the packet's slope, signed
    let K = 46.0 + 8.0 * u.mid;
    let phase = K * sw - amp * 9.0 * bunch * (1.0 + kick);

    // The stripe: a square wave, half dark half bright, soft-edged against
    // the pixel. Where the density climbs past what the frame resolves, the
    // edge softens to grey rather than aliasing.
    let ph = fract(phase);
    let dens = abs(K * (1.0 - amp * 9.0 * (w1 - 60.0 * (l - c1) * (l - c1) * w1) / K));
    let soft = clamp(dens * 2.2 / u.resolution.y, 0.01, 0.25);
    let up = smoothstep(0.5 - soft, 0.5 + soft, abs(ph - 0.5) * 2.0);

    // dark against bright: the two accents pushed apart in value
    let dark = u.accents[0] * 0.16 + vec3<f32>(0.006);
    let bright = min(u.accents[1] * 1.20 + vec3<f32>(0.10), vec3<f32>(1.0));
    var rgb = mix(dark, bright, up);
    // the third accent rides the crest of the wave as a sheen
    rgb = rgb + u.accents[2] * (0.16 * amp * w1 * up);
    // the field breathes: brighter at the packet's heart
    rgb = rgb * (0.86 + 0.20 * amp * w1 + 0.22 * kick);
    return vec4<f32>(rgb * u.fade, u.fade);
}
