// The prologue every native scene compiles under. A scene file supplies only
// `@fragment fn fs(in: VsOut) -> @location(0) vec4<f32>`; the fullscreen
// triangle and the one uniform block are here, shared by every scene.
//
// The layout is mirrored by `scene::SceneUniform` and asserted against in
// `scene::lib::tests`: change one and the other must follow.

struct SceneUniform {
    time: f32,       // 0
    beat: f32,       // 4
    bass: f32,       // 8
    mid: f32,        // 12
    treb: f32,       // 16
    zoom: f32,       // 20
    fade: f32,       // 24
    _pad0: f32,      // 28
    resolution: vec2<f32>,  // 32
    _pad1: vec2<f32>,       // 40
    accents: array<vec3<f32>, 3>,  // 48
};

@group(0) @binding(0) var<uniform> u: SceneUniform;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VsOut {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return VsOut(vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0), vec2<f32>(p.x, 1.0 - p.y));
}
