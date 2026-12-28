@group(0) @binding(6) var uGrade: texture_2d<f32>;
const STEPS = 16.0;

fn gradeSlice(q: vec3f, slice: f32) -> vec3f {
    let at = vec2f((slice * STEPS + q.r + 0.5) / (STEPS * STEPS), (q.g + 0.5) / STEPS);
    return textureSampleLevel(uGrade, samp, at, 0.0).rgb;
}
fn gradeScene(scene: vec3f) -> vec3f {
    let q = sqrt(clamp(scene, vec3f(0.0), vec3f(1.0))) * (STEPS - 1.0);
    let slice = min(floor(q.b), STEPS - 2.0);
    return mix(gradeSlice(q, slice), gradeSlice(q, slice + 1.0), q.b - slice);
}
@fragment fn fs_table(v: V) -> @location(0) vec4f {
    let p = floor(v.pos.xy);
    let q = vec3f(gmod(p.x, STEPS), p.y, floor(p.x / STEPS)) / (STEPS - 1.0);
    return vec4f(grade(q * q), 1.0);
}
@fragment fn fs_flat(v: V) -> @location(0) vec4f {
    return vec4f(gradeScene(textureSampleLevel(uScene, samp, vec2f(v.uv.x, 1.0 - v.uv.y), 0.0).rgb * vizOpacity()), 1.0);
}
