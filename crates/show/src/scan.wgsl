@group(0) @binding(0) var<uniform> g: vec4u;

const COLUMNS = 480u;
const ROWS = 270u;
const BITS = 9u;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
    return vec4f(f32((i << 1u) & 2u) * 2.0 - 1.0, f32(i & 2u) * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs(@builtin(position) pos: vec4f) -> @location(0) vec4f {
    if g.x < 2u { return vec4f(vec3f(f32(1u - g.x)), 1.0); }
    let n = g.x - 2u;
    let down = n >= 2u * BITS;
    let at = select(u32(pos.x) * COLUMNS / g.y, u32(pos.y) * ROWS / g.z, down);
    let bit = BITS - 1u - (n % (2u * BITS)) / 2u;
    let lit = (((at ^ (at >> 1u)) >> bit) & 1u) ^ (n & 1u);
    return vec4f(vec3f(f32(lit)), 1.0);
}
