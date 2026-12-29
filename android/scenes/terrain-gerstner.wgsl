// native/terrain-gerstner: a bird's-eye Gerstner ocean.
//
// The surface is the sum of six Gerstner (trochoidal) waves: each is a
// sinusoid whose crests sharpen as its steepness grows, the classic deep-water
// wave of Gerstner (1802). Seen from above, their directional interference
// makes the crested swell pattern a real ocean keeps. The height and its
// gradient are summed analytically (no finite differences), the normal catches
// a sun-glitter highlight, the troughs fall into deep water, and foam breaks on
// the steepest crests. The bass raises the swell, a kick rolls a long crest
// through, and the treble scatters sun glints.

const PI: f32 = 3.14159265;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    let aspect = u.resolution.x / max(u.resolution.y, 1.0);
    let uv = in.uv;
    // the sea plane, slightly tilted so the far (top) edge recedes
    let p = vec2<f32>((uv.x - 0.5) * aspect * 3.1, (uv.y - 0.42) * 3.6);
    let t = u.time;
    let g = 9.81;

    var h = 0.0;
    var gx = 0.0;
    var gy = 0.0;

    // six waves: direction (unit), amplitude, wavelength, phase
    // wave 1 — the dominant swell
    {
        let d = normalize(vec2<f32>(1.0, 0.30));
        let a = 0.14 + 0.22 * u.bass;
        let k = 2.0 * PI / 2.7;
        let w = sqrt(g * k);
        let th = k * dot(d, p) + w * t;
        h += a * cos(th);
        gx += -a * k * d.x * sin(th);
        gy += -a * k * d.y * sin(th);
    }
    // wave 2
    {
        let d = normalize(vec2<f32>(0.15, 1.0));
        let a = 0.09 + 0.12 * u.mid;
        let k = 2.0 * PI / 1.9;
        let w = sqrt(g * k) * 1.05;
        let th = k * dot(d, p) + w * t + 1.7;
        h += a * cos(th);
        gx += -a * k * d.x * sin(th);
        gy += -a * k * d.y * sin(th);
    }
    // wave 3
    {
        let d = normalize(vec2<f32>(-0.7, 0.7));
        let a = 0.07 + 0.09 * u.treb;
        let k = 2.0 * PI / 1.3;
        let w = sqrt(g * k) * 0.97;
        let th = k * dot(d, p) + w * t + 3.9;
        h += a * cos(th);
        gx += -a * k * d.x * sin(th);
        gy += -a * k * d.y * sin(th);
    }
    // wave 4
    {
        let d = normalize(vec2<f32>(1.0, -0.4));
        let a = 0.05 + 0.06 * u.bass;
        let k = 2.0 * PI / 1.0;
        let w = sqrt(g * k) * 1.02;
        let th = k * dot(d, p) + w * t + 0.6;
        h += a * cos(th);
        gx += -a * k * d.x * sin(th);
        gy += -a * k * d.y * sin(th);
    }
    // wave 5
    {
        let d = normalize(vec2<f32>(-0.3, -1.0));
        let a = 0.04 + 0.05 * u.mid;
        let k = 2.0 * PI / 0.75;
        let w = sqrt(g * k) * 0.95;
        let th = k * dot(d, p) + w * t + 2.4;
        h += a * cos(th);
        gx += -a * k * d.x * sin(th);
        gy += -a * k * d.y * sin(th);
    }
    // wave 6 — the chop
    {
        let d = normalize(vec2<f32>(0.6, 0.8));
        let a = 0.03 + 0.05 * u.treb;
        let k = 2.0 * PI / 0.5;
        let w = sqrt(g * k) * 1.08;
        let th = k * dot(d, p) + w * t + 5.1;
        h += a * cos(th);
        gx += -a * k * d.x * sin(th);
        gy += -a * k * d.y * sin(th);
    }

    let n = normalize(vec3<f32>(-gx, -gy, 1.0));
    let view = vec3<f32>(0.0, 0.0, 1.0);
    let sun = normalize(vec3<f32>(0.45, -0.6, 0.66));
    // fresnel: the surface catches the sky more at grazing angles
    let fres = pow(1.0 - max(dot(view, n), 0.0), 2.0);

    let skycol = mix(u.accents[1], vec3<f32>(1.0), 0.25);
    let deep = u.accents[1] * 0.42 + u.accents[0] * 0.08;
    var col = mix(deep, skycol, 0.15 + 0.4 * fres);

    // sun glitter, the long specular streak
    let spec = pow(max(dot(reflect(-sun, n), view), 0.0), 90.0);
    col += u.accents[2] * spec * 1.4;

    // foam on the steepest crests: a high crest where the slope is sharp
    let slope = length(vec2<f32>(gx, gy));
    let foam = smoothstep(0.55, 1.1, slope) * smoothstep(0.05, 0.42, h);
    let crest = mix(vec3<f32>(0.95), u.accents[2], 0.3);
    col = mix(col, crest, foam * 0.85);

    // a kick rolls a long bright crest through the whole sea
    let kick = exp(-4.5 * fract(u.beat));
    col += u.accents[2] * (0.08 * kick) + col * (0.1 * kick);

    let g2 = pow(max(col, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    return vec4<f32>(g2 * u.fade, u.fade);
}
