use std::collections::HashMap;
use std::fmt::Write as _;

pub struct Attr {
    pub location: u32,
    pub offset: u64,
    pub format: wgpu::VertexFormat,
    pub n: u32,
    pub color: bool,
}

pub struct Output {
    pub location: u32,
    pub source: u32,
    pub ty: String,
}

pub struct FixedStage {
    pub color_op: u32,
    pub color_arg1: u32,
    pub color_arg2: u32,
    pub alpha_op: u32,
    pub alpha_arg1: u32,
    pub alpha_arg2: u32,
    pub texture_2d: bool,
}

pub const MIPS: &str = r#"
@group(0) @binding(0) var src: texture_2d<f32>;
@group(0) @binding(1) var smp: sampler;
struct O { @builtin(position) pos: vec4f, @location(0) uv: vec2f };
@vertex fn vs(@builtin(vertex_index) i: u32) -> O {
    let p = vec2f(f32((i << 1u) & 2u), f32(i & 2u));
    return O(vec4f(p * vec2f(2, -2) + vec2f(-1, 1), 0, 1), p);
}
@fragment fn fs(o: O) -> @location(0) vec4f { return textureSampleLevel(src, smp, o.uv, 0); }
"#;

fn vec_type(n: u32) -> String {
    if n == 1 { "f32".into() } else { format!("vec{n}f") }
}

fn widen(name: &str, n: u32) -> String {
    match n {
        4 => name.into(),
        1 => format!("vec4f({name}, 0, 0, 0)"),
        2 => format!("vec4f({name}, 0, 0)"),
        _ => format!("vec4f({name}, 0)"),
    }
}

fn width(ty: &str) -> u32 {
    if ty == "f32" {
        1
    } else {
        ty.chars().find_map(|c| c.to_digit(10)).unwrap_or(4)
    }
}

fn narrow(v: &str, n: u32) -> String {
    if n == 4 { v.into() } else { format!("({v}).{}", &"xyz"[..n as usize]) }
}

pub fn vertex(attrs: &[Attr], outputs: &[Output], fixed: bool) -> String {
    let ins: Vec<String> = attrs.iter().map(|a| format!("@location({}) a{}: {}", a.location, a.location, vec_type(a.n))).collect();
    let fields: Vec<String> = outputs.iter().map(|o| format!(", @location({}) o{}: {}", o.location, o.location, o.ty)).collect();
    let values: Vec<String> = outputs
        .iter()
        .map(|o| {
            let v = match attrs.iter().find(|a| a.location == o.source) {
                None if o.source == 1 => "vec4f(1)".to_string(),
                None => "vec4f(0)".to_string(),
                Some(a) if a.color => format!("a{}.zyxw", a.location),
                Some(a) => widen(&format!("a{}", a.location), a.n),
            };
            format!(", {}", narrow(&v, width(&o.ty)))
        })
        .collect();
    let position = if fixed { "u.m * vec4f(a0, 1)" } else { "vec4f(a0.xy, 0, 1)" };
    format!(
        "struct U {{ m: mat4x4f, offset: vec4f }};
@group(1) @binding(0) var<uniform> u: U;
struct O {{ @builtin(position) pos: vec4f{} }};
@vertex fn vs({}) -> O {{
    var p = {position};
    p = vec4f(p.x + u.offset.x * p.w, p.y - u.offset.y * p.w, p.z, p.w);
    return O(p{});
}}
",
        fields.concat(),
        ins.join(", "),
        values.concat()
    )
}

fn arg(a: u32, tex: &str) -> String {
    let mut v = match a & 7 {
        1 => "cur".to_string(),
        2 => tex.to_string(),
        3 => "tf".to_string(),
        _ => "diffuse".to_string(),
    };
    if a & 0x10 != 0 {
        v = format!("(vec4f(1) - {v})");
    }
    if a & 0x20 != 0 {
        v = format!("{v}.aaaa");
    }
    v
}

fn op(o: u32, a: &str, b: &str) -> String {
    match o {
        2 => a.into(),
        3 => b.into(),
        5 => format!("{a} * {b} * 2"),
        6 => format!("{a} * {b} * 4"),
        7 => format!("{a} + {b}"),
        8 => format!("{a} + {b} - 0.5"),
        10 => format!("{a} - {b}"),
        _ => format!("{a} * {b}"),
    }
}

fn js_number(v: f64) -> String {
    if v.fract() == 0.0 { format!("{v:.0}") } else { format!("{v}") }
}

pub fn fixed_fragment(stages: &[FixedStage], tf: u32) -> (String, Vec<u32>) {
    let (mut decls, mut body, mut used) = (vec![], vec![], vec![]);
    for (i, s) in stages.iter().enumerate().take(2) {
        if s.color_op == 1 {
            break;
        }
        let i = i as u32;
        let uses_tex = [s.color_arg1, s.color_arg2, s.alpha_arg1, s.alpha_arg2].iter().any(|a| a & 7 == 2);
        let mut tex = "vec4f(1)".to_string();
        if uses_tex && s.texture_2d {
            decls.push(format!("@group(0) @binding({}) var t{i}: texture_2d<f32>;", 2 * i));
            decls.push(format!("@group(0) @binding({}) var s{i}: sampler;", 2 * i + 1));
            body.push(format!("let x{i} = textureSample(t{i}, s{i}, uv{i}.xy);"));
            tex = format!("x{i}");
            used.push(i);
        }
        let rgb = op(s.color_op, &format!("{}.rgb", arg(s.color_arg1, &tex)), &format!("{}.rgb", arg(s.color_arg2, &tex)));
        let alpha = if s.alpha_op == 1 {
            "cur.a".to_string()
        } else {
            op(s.alpha_op, &format!("{}.a", arg(s.alpha_arg1, &tex)), &format!("{}.a", arg(s.alpha_arg2, &tex)))
        };
        body.push(format!("cur = vec4f({rgb}, {alpha});"));
    }
    let c = |shift: u32| js_number(((tf >> shift) & 255) as f64 / 255.0);
    let mut code = decls.join("\n");
    write!(
        code,
        "
@fragment fn main(@location(0) diffuse: vec4f, @location(1) uv0: vec4f, @location(2) uv1: vec4f) -> @location(0) vec4f {{
    let tf = vec4f({}, {}, {}, {});
    var cur = diffuse;
    {}
    return saturate(cur);
}}
",
        c(16),
        c(8),
        c(0),
        c(24),
        body.join("\n    ")
    )
    .unwrap();
    (code, used)
}

pub struct Translated {
    pub wgsl: String,
    pub bindings: Vec<(u32, bool, bool)>,
    pub inputs: HashMap<u32, String>,
}

fn type_name(module: &naga::Module, ty: naga::Handle<naga::Type>) -> String {
    match module.types[ty].inner {
        naga::TypeInner::Scalar(_) => "f32".into(),
        naga::TypeInner::Vector { size, .. } => format!("vec{}f", size as u32),
        _ => "vec4f".into(),
    }
}

pub fn from_spirv(spirv: &[u8]) -> Result<Translated, String> {
    let module = naga::front::spv::parse_u8_slice(spirv, &naga::front::spv::Options::default()).map_err(|e| format!("spv-in: {e}"))?;
    let info = naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
        .validate(&module)
        .map_err(|e| format!("validate: {e:?}"))?;
    let wgsl = naga::back::wgsl::write_string(&module, &info, naga::back::wgsl::WriterFlags::empty()).map_err(|e| format!("wgsl-out: {e}"))?;
    let mut bindings: Vec<(u32, bool, bool)> = module
        .global_variables
        .iter()
        .filter_map(|(_, g)| {
            let b = g.binding.as_ref().filter(|b| b.group == 0)?;
            let (dim3, sampler) = match module.types[g.ty].inner {
                naga::TypeInner::Image { dim, .. } => (dim == naga::ImageDimension::D3, false),
                naga::TypeInner::Sampler { .. } => (false, true),
                _ => (false, false),
            };
            Some((b.binding, dim3, sampler))
        })
        .collect();
    bindings.sort_by_key(|b| b.0);
    let mut inputs = HashMap::new();
    if let Some(ep) = module.entry_points.iter().find(|e| e.stage == naga::ShaderStage::Fragment) {
        for arg in &ep.function.arguments {
            match &arg.binding {
                Some(naga::Binding::Location { location, .. }) => {
                    inputs.insert(*location, type_name(&module, arg.ty));
                }
                None => {
                    if let naga::TypeInner::Struct { members, .. } = &module.types[arg.ty].inner {
                        for m in members {
                            if let Some(naga::Binding::Location { location, .. }) = &m.binding {
                                inputs.insert(*location, type_name(&module, m.ty));
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
    Ok(Translated { wgsl, bindings, inputs })
}
