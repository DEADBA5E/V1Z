struct A {
    palette: array<vec4f, 9>,
    pinfo: array<vec4f, 9>,
    p0: vec4f,
    p1: vec4f,
    p2: vec4f,
    p3: vec4f,
    p4: vec4f,
    m: vec4f,
    v: vec4f,
};
@group(0) @binding(0) var<uniform> a: A;
@group(0) @binding(1) var uScene: texture_2d<f32>;
@group(0) @binding(2) var uArt: texture_2d<f32>;
@group(0) @binding(3) var uArtPrev: texture_2d<f32>;
@group(0) @binding(4) var uWarp: texture_2d<f32>;
@group(0) @binding(5) var samp: sampler;

fn resolution() -> vec2f { return a.p0.xy; }
fn time() -> f32 { return a.p0.z; }
fn artAspect() -> f32 { return a.p0.w; }
fn artBlend() -> f32 { return a.p1.x; }
fn artPresence() -> f32 { return a.p1.y; }
fn artOpacity() -> f32 { return a.p1.z; }
fn artScale() -> f32 { return a.p1.w; }
fn artWarp() -> f32 { return a.p2.x; }
fn artKey() -> f32 { return a.p2.y; }
fn artScreen() -> f32 { return a.p2.z; }
fn paletteGrade() -> f32 { return a.p2.w; }
fn effectBlend() -> f32 { return a.p3.x; }
fn effectA() -> f32 { return a.p3.y; }
fn effectB() -> f32 { return a.p3.z; }
fn spinPhase() -> f32 { return a.p3.w; }
fn bouncePhase() -> f32 { return a.p4.x; }
fn bounceBlend() -> f32 { return a.p4.y; }
fn pixelScale() -> f32 { return a.p4.z; }
fn asciiScale() -> f32 { return a.p4.w; }
fn gradeMode() -> i32 { return i32(a.m.x); }
fn effectMode() -> i32 { return i32(a.m.y); }
fn warpRepeat() -> bool { return a.m.z > 0.5; }
fn artLod() -> f32 { return a.m.w; }
fn vizOpacity() -> f32 { return a.v.x; }
fn pal(i: i32) -> vec3f { return a.palette[i].rgb; }

struct V { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> V {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    var o: V;
    o.pos = vec4f(p * 2.0 - 1.0, 0.0, 1.0);
    o.uv = p;
    return o;
}

fn gmod(x: f32, y: f32) -> f32 { return x - y * floor(x / y); }
fn luma(c: vec3f) -> f32 { return dot(c, vec3f(0.2126, 0.7152, 0.0722)); }
fn saturation(c: vec3f) -> f32 {
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    return (mx - mn) / max(mx, 0.0001);
}
fn hueOf(c: vec3f) -> f32 {
    let mx = max(c.r, max(c.g, c.b));
    let mn = min(c.r, min(c.g, c.b));
    var d = mx - mn;
    if (d <= 0.0001) { return -1.0; }
    d = max(d, 0.0001);
    var h = 0.0;
    if (mx == c.r) { h = gmod((c.g - c.b) / d, 6.0); }
    else if (mx == c.g) { h = ((c.b - c.r) / d) + 2.0; }
    else { h = ((c.r - c.g) / d) + 4.0; }
    return fract(h / 6.0);
}
fn hueDistance(x: f32, y: f32) -> f32 {
    if (x < 0.0 || y < 0.0) { return 1.0; }
    let d = abs(x - y);
    return min(d, 1.0 - d);
}
fn nearestPaletteLuma(sourceLuma: f32) -> vec3f {
    var chosen = pal(0);
    var best = abs(a.pinfo[0].x - sourceLuma);
    for (var i = 1; i < 9; i++) {
        let d = abs(a.pinfo[i].x - sourceLuma);
        if (d < best) { best = d; chosen = pal(i); }
    }
    return chosen;
}
fn nearestPaletteHue(source: vec3f) -> vec3f {
    let h = hueOf(source);
    let sourceL = luma(source);
    var best = 10.0;
    var chosen = pal(0);
    for (var i = 0; i < 9; i++) {
        if (a.pinfo[i].z < 0.08) { continue; }
        let d = hueDistance(h, a.pinfo[i].y) + 0.12 * abs(a.pinfo[i].x - sourceL);
        if (d < best) { best = d; chosen = pal(i); }
    }
    return chosen;
}
fn grade(scene: vec3f) -> vec3f {
    if (paletteGrade() <= 0.001) { return scene; }
    let brightness = luma(scene);
    let ramp = nearestPaletteLuma(brightness);
    let rampTint = clamp(ramp * (brightness / max(luma(ramp), 0.001)), vec3f(0.0), vec3f(1.0));
    var goal: vec3f;
    var tone: f32;
    if (gradeMode() == 0) {
        goal = rampTint;
        tone = smoothstep(0.02, 0.28, brightness);
    } else {
        let sceneSat = saturation(scene);
        let sceneChroma = max(scene.r, max(scene.g, scene.b)) - min(scene.r, min(scene.g, scene.b));
        let snapped = nearestPaletteHue(scene);
        let snapTint = clamp(snapped * (brightness / max(luma(snapped), 0.001)), vec3f(0.0), vec3f(1.0));
        goal = mix(rampTint, snapTint, smoothstep(0.04, 0.22, sceneSat));
        tone = smoothstep(0.015, 0.24, max(brightness, sceneChroma));
    }
    return mix(scene, goal, clamp(paletteGrade(), 0.0, 1.0) * tone);
}
fn artworkSample(uv: vec2f) -> vec4f {
    let t = vec2f(uv.x, 1.0 - uv.y);
    if (artBlend() >= 1.0) { return textureSampleLevel(uArt, samp, t, artLod()); }
    return mix(textureSampleLevel(uArtPrev, samp, t, artLod()), textureSampleLevel(uArt, samp, t, artLod()), artBlend());
}
fn sampleArtwork(uv: vec2f) -> vec3f {
    let c = artworkSample(uv);
    if (c.a > 0.00001) { return c.rgb / c.a; }
    return vec3f(0.0);
}
fn pixelatedUv(uv: vec2f, blockScale: f32) -> vec2f {
    let imagePixels = max(vec2f(resolution().y * artAspect(), resolution().y), vec2f(1.0));
    let block = max(vec2f(blockScale), vec2f(1.0));
    let pixel = floor(uv * imagePixels / block) * block + block * 0.5;
    return clamp(pixel / imagePixels, vec2f(0.0), vec2f(1.0));
}
fn characterGlyph(n: i32, p0: vec2f) -> f32 {
    let p = floor(p0 * vec2f(4.0, 4.0) + 2.5);
    if (clamp(p.x, 0.0, 4.0) == p.x && clamp(p.y, 0.0, 4.0) == p.y) {
        let k = i32(round(p.x) + 5.0 * round(p.y));
        if (((n >> u32(k)) & 1) == 1) { return 1.0; }
    }
    return 0.0;
}
fn asciiArtwork(uv: vec2f) -> vec3f {
    let cellScale = max(0.45, asciiScale());
    let imagePixels = max(vec2f(resolution().y * artAspect(), resolution().y), vec2f(1.0));
    let pix = uv * imagePixels;
    let cell = vec2f(cellScale * 8.0);
    let cellSource = sampleArtwork(clamp(floor(pix / cell) * cell / imagePixels, vec2f(0.0), vec2f(1.0)));
    let gray = luma(cellSource);
    var n = 4096;
    if (gray > 0.2) { n = 65600; }
    if (gray > 0.3) { n = 332772; }
    if (gray > 0.4) { n = 15255086; }
    if (gray > 0.5) { n = 23385164; }
    if (gray > 0.6) { n = 15252014; }
    if (gray > 0.7) { n = 13199452; }
    if (gray > 0.8) { n = 11512810; }
    let q = pix / max(vec2f(cellScale * 4.0), vec2f(1.0));
    let glyphUv = vec2f(gmod(q.x, 2.0), gmod(q.y, 2.0)) - vec2f(1.0);
    return cellSource * characterGlyph(n, glyphUv) * max(0.45, gray * 1.35);
}
fn artworkHash(p: vec2f) -> f32 { return fract(sin(dot(p, vec2f(127.1, 311.7))) * 43758.5453); }
fn rotateArtworkUv(uv: vec2f, angle: f32) -> vec2f {
    let p = uv - 0.5;
    let ca = cos(angle);
    let sa = sin(angle);
    return vec2f(p.x * ca - p.y * sa, p.x * sa + p.y * ca) + 0.5;
}
fn vinylArtwork(uv: vec2f) -> vec3f {
    let crop = step(0.5, effectB());
    let art = sampleArtwork(clamp(rotateArtworkUv(uv, spinPhase()), vec2f(0.0), vec2f(1.0)));
    let r = length(uv - 0.5);
    let disc = mix(1.0, 1.0 - smoothstep(0.47, 0.505, r), crop);
    let hole = mix(1.0, smoothstep(0.028, 0.044, r), crop);
    return art * disc * hole;
}
fn vhsBar(pos: f32, y: f32, width: f32, offset: f32) -> f32 {
    return smoothstep(pos - width, pos, y) * offset - smoothstep(pos, pos + width, y) * offset;
}
fn vhsUv(uv: vec2f) -> vec2f {
    let wave = mix(0.002, 0.055, clamp(effectA(), 0.0, 1.0));
    let noiseAmount = mix(0.0, 0.085, clamp(effectB(), 0.0, 1.0));
    var warped = uv;
    for (var i = 0.0; i < 0.72; i += 0.18) {
        let pos = fract(time() * (0.07 + i * 0.11) + i * 1.37);
        let offset = sin(time() * (0.55 + i) + i * 7.0) * wave;
        warped.x += vhsBar(pos, uv.y, 0.035 + 0.05 * i, offset);
    }
    let line = floor(uv.y * resolution().y / 3.0);
    warped.x += (artworkHash(vec2f(line, floor(time() * 24.0))) - 0.5) * noiseAmount;
    return clamp(warped, vec2f(0.0), vec2f(1.0));
}
fn vhsArtwork(uv: vec2f) -> vec3f {
    let warped = vhsUv(uv);
    let noiseAmount = mix(0.0, 0.085, clamp(effectB(), 0.0, 1.0));
    let line = floor(uv.y * resolution().y / 3.0);
    let chroma = mix(0.0015, 0.018, clamp(effectB(), 0.0, 1.0));
    let r = sampleArtwork(clamp(warped + vec2f(chroma, 0.0), vec2f(0.0), vec2f(1.0))).r;
    let g = sampleArtwork(clamp(warped - vec2f(chroma * 0.55, 0.0), vec2f(0.0), vec2f(1.0))).g;
    let b = sampleArtwork(warped).b;
    let scan = 0.86 + 0.14 * sin(uv.y * resolution().y * 1.7);
    let fleck = (artworkHash(vec2f(uv.x * resolution().x, line + time() * 60.0)) - 0.5) * noiseAmount * 1.7;
    return clamp(vec3f(r, g, b) * scan + fleck, vec3f(0.0), vec3f(1.0));
}
fn sphereArtworkUv(uv: vec2f, amount: f32) -> vec2f {
    let strength = clamp(amount, 0.0, 1.0);
    let p = (uv - 0.5) * 2.0;
    let r = length(p);
    let z = sqrt(max(0.0, 1.0 - min(r, 1.0) * min(r, 1.0)));
    let sphereScale = 1.0 / max(1.0 + z, 0.001);
    let edgePull = mix(1.0, 1.10, smoothstep(0.55, 1.0, r));
    let ripple = sin(r * 11.0 - time() * 0.8) * 0.018 * (1.0 - smoothstep(0.45, 1.0, r));
    return mix(uv, 0.5 + p * (sphereScale * edgePull + ripple) * 0.5, strength);
}
fn sphereArtworkMask(uv: vec2f, rectMask: f32, amount: f32) -> f32 {
    let strength = clamp(amount, 0.0, 1.0);
    let r = length(uv * 2.0 - 1.0);
    let sphereMask = 1.0 - smoothstep(0.94, 1.01, r);
    let rim = smoothstep(0.72, 0.96, r) * (1.0 - smoothstep(0.96, 1.02, r));
    return rectMask * clamp(mix(1.0, max(sphereMask, rim * 0.72), strength), 0.0, 1.0);
}

@fragment fn fs(v: V) -> @location(0) vec4f {
    let vUV = v.uv;
    let scene = textureSampleLevel(uScene, samp, vec2f(vUV.x, 1.0 - vUV.y), 0.0).rgb * vizOpacity();
    let composite = gradeScene(scene);
    let opacity = clamp(artPresence() * artOpacity(), 0.0, 1.0);
    if (opacity <= 0.001) { return vec4f(composite, 1.0); }

    let viewAspect = resolution().x / max(resolution().y, 1.0);
    let top = vec2f(vUV.x, 1.0 - vUV.y);
    var source = top + textureSampleLevel(uWarp, samp, top, 0.0).rg * clamp(artWarp(), 0.0, 1.0);
    if (warpRepeat()) { source = fract(source); } else { source = clamp(source, vec2f(0.0), vec2f(1.0)); }
    var c = vec2f(source.x, 1.0 - source.y) - 0.5;
    c.x *= viewAspect;
    let pulseScale = 1.0;

    let entry = smoothstep(0.0, 0.75, artPresence());
    var artHeight = max(mix(0.38, 1.25, clamp(artScale(), 0.0, 1.0)) * pulseScale * mix(0.92, 1.0, entry), 0.05);
    var artWidth = artHeight * max(artAspect(), 0.001);
    let fit = min(1.0, (viewAspect * 0.88) / max(artWidth, 0.001));
    artHeight *= fit;
    artWidth *= fit;
    var local = c;
    local.y += (1.0 - entry) * 0.05;
    let fx = clamp(effectBlend(), 0.0, 1.0);
    if (effectMode() == 3) {
        let room = max(vec2f(viewAspect * 0.5, 0.5) - vec2f(artWidth, artHeight) * 0.5, vec2f(0.0));
        let phase = fract(vec2f(0.25) + vec2f(bouncePhase() * 0.23, bouncePhase() * 0.31));
        let bounce = abs(phase * 2.0 - 1.0) * 2.0 - 1.0;
        local -= bounce * room * fx * clamp(bounceBlend(), 0.0, 1.0);
    }
    let artUv = vec2f(local.x / artWidth, local.y / artHeight) + 0.5;
    let rectMask = step(0.0, artUv.x) * step(artUv.x, 1.0) * step(0.0, artUv.y) * step(artUv.y, 1.0);
    if (rectMask == 0.0 && effectMode() != 1) { return vec4f(composite, 1.0); }
    let sphereAmount = 0.0;
    let effectUv = clamp(sphereArtworkUv(artUv, sphereAmount), vec2f(0.0), vec2f(1.0));
    let baseSample = artworkSample(effectUv);
    var baseArt = vec3f(0.0);
    if (baseSample.a > 0.00001) { baseArt = baseSample.rgb / baseSample.a; }
    var effectArt = baseArt;
    var alphaUv = effectUv;
    let mode = effectMode();
    if (mode == 1) { effectArt = vinylArtwork(effectUv); alphaUv = clamp(rotateArtworkUv(effectUv, spinPhase()), vec2f(0.0), vec2f(1.0)); }
    else if (mode == 2) { effectArt = vhsArtwork(effectUv); alphaUv = vhsUv(effectUv); }
    else if (mode == 4) { alphaUv = pixelatedUv(effectUv, pixelScale()); effectArt = sampleArtwork(alphaUv); }
    else if (mode == 5) { effectArt = asciiArtwork(effectUv); }
    let baseAlpha = baseSample.a;
    var effectAlpha = baseAlpha;
    if (mode != 0) { effectAlpha = artworkSample(alphaUv).a; }
    let sourceAlpha = mix(baseAlpha, effectAlpha, fx);
    var art = vec3f(0.0);
    if (sourceAlpha > 0.00001) { art = mix(baseArt * baseAlpha, effectArt * effectAlpha, fx) / sourceAlpha; }

    var artMask = sphereArtworkMask(artUv, rectMask, sphereAmount);
    if (mode == 1 && effectB() >= 0.5) {
        artMask *= mix(1.0, 1.0 - smoothstep(0.47, 0.505, length(effectUv - 0.5)), fx);
    }
    let keyAmount = clamp(artKey(), 0.0, 1.0);
    let keyThreshold = mix(-0.01, 0.20, keyAmount);
    let keySoftness = mix(0.001, 0.12, keyAmount);
    let keyMask = mix(1.0, smoothstep(keyThreshold, keyThreshold + keySoftness, luma(art)), keyAmount);
    let artAlpha = clamp(opacity, 0.0, 1.0) * artMask * keyMask * sourceAlpha;
    let screenAmount = clamp(artScreen(), 0.0, 1.0);
    let result = composite * (1.0 - artAlpha * (1.0 - screenAmount)) + art * artAlpha * (1.0 - composite * screenAmount);
    return vec4f(clamp(result, vec3f(0.0), vec3f(1.0)), 1.0);
}
