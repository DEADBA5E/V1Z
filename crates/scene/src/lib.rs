//! The parts of the droid's native WGSL scenes that are pure: the one uniform
//! block every scene reads, the name-to-file mapping, and the endless-zoom
//! math. Kept dependency-free so the offline gate (`sh test.sh`) tests them;
//! the shaders themselves are compiled and drawn by the android crate, and
//! rendered headless for the report by `crates/scene-render`.

mod names;
pub mod spectrum;
mod uniform;
mod zoom;

pub use names::{DIR, file, is_native, is_safe, name};
pub use uniform::{ACCENTS_OFFSET, RESOLUTION_OFFSET, SIZE, SceneUniform};
pub use zoom::{advance, period};

/// The prologue every scene file is compiled under: the fullscreen triangle,
/// the one uniform block, and the binding the scene reads it through. A scene
/// file supplies only `@fragment fn fs(in: VsOut) -> @location(0) vec4<f32>`.
pub const PROLOGUE: &str = include_str!("prologue.wgsl");

/// The full WGSL module a scene compiles as: the shared prologue, then the
/// scene's own fragment shader. Both the android crate and the headless
/// renderer build the module this way, so they run the identical shader.
pub fn wgsl(scene: &str) -> String {
    format!("{PROLOGUE}{scene}")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scene that is a valid fragment shader but no more: the prologue must
    /// carry everything else. Used to check the prologue parses and the
    /// uniform block lands where the Rust packing says it does.
    const MINIMAL: &str = r#"
@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
    _ = in.uv;
    _ = u.time;
    _ = u.beat;
    _ = u.bass;
    _ = u.mid;
    _ = u.treb;
    _ = u.zoom;
    _ = u.fade;
    _ = u.resolution;
    _ = u.accents;
    return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}
"#;

    #[test]
    fn prologue_parses_and_the_uniform_layout_matches_the_packing() {
        let module = naga::front::wgsl::parse_str(&wgsl(MINIMAL)).expect("the prologue parses");
        let mut uniform = None;
        for (_, ty) in module.types.iter() {
            if ty.name.as_deref() == Some("SceneUniform") {
                uniform = Some(ty);
            }
        }
        let naga::TypeInner::Struct { members, span } =
            &uniform.expect("SceneUniform is declared").inner
        else {
            panic!("SceneUniform is not a struct");
        };
        let offset = |field: &str| {
            members
                .iter()
                .find(|m| m.name.as_deref() == Some(field))
                .unwrap_or_else(|| panic!("SceneUniform has no {field}"))
                .offset
        };
        assert_eq!(offset("time"), 0);
        assert_eq!(offset("beat"), 4);
        assert_eq!(offset("bass"), 8);
        assert_eq!(offset("mid"), 12);
        assert_eq!(offset("treb"), 16);
        assert_eq!(offset("zoom"), 20);
        assert_eq!(offset("fade"), 24);
        assert_eq!(offset("resolution"), RESOLUTION_OFFSET as u32);
        assert_eq!(offset("accents"), ACCENTS_OFFSET as u32);
        assert_eq!(*span, SIZE as u32, "the block is packed to its exact size");
    }

    #[test]
    fn every_scene_name_maps_to_its_file_and_back() {
        for n in ["native/mandelbrot", "native/deep/fields"] {
            let root = std::path::Path::new("/bundle");
            let file = file(root, n).unwrap();
            assert_eq!(file, root.join(format!("{n}.wgsl")));
            assert_eq!(name(root, &file).as_deref(), Some(n));
        }
    }

    /// Every `.wgsl` file under `android/scenes/` must parse as a fragment
    /// shader under the shared prologue, so a bad scene is caught here (and
    /// skipped on the droid), never shipped.
    #[test]
    fn every_scene_parses_under_the_prologue() {
        let dir =
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../android/scenes"));
        let mut scenes: Vec<_> = std::fs::read_dir(dir)
            .expect("android/scenes exists")
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("wgsl"))
            .collect();
        scenes.sort();
        assert!(!scenes.is_empty(), "there are native scenes to check");
        for path in scenes {
            let source = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
            naga::front::wgsl::parse_str(&wgsl(&source)).unwrap_or_else(|e| {
                panic!("{} does not parse under the prologue: {e}", path.display())
            });
        }
    }

    /// A scene that declares a zoom period names one that parses: every
    /// `// zoom-period:` comment in the shipped scenes resolves to a finite,
    /// positive number (which `advance` keeps the depth inside).
    #[test]
    fn every_declared_zoom_period_parses() {
        let dir =
            std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../android/scenes"));
        let scenes: Vec<_> = std::fs::read_dir(dir)
            .expect("android/scenes exists")
            .filter_map(|e| e.ok())
            .map(|e| e.path())
            .filter(|p| p.extension().and_then(|e| e.to_str()) == Some("wgsl"))
            .collect();
        assert!(!scenes.is_empty(), "there are native scenes to check");
        for path in scenes {
            let source = std::fs::read_to_string(&path).unwrap();
            let declares = source.contains("// zoom-period:");
            let parsed = period(&source);
            assert_eq!(
                declares,
                parsed.is_some(),
                "{} declares a zoom period that does not parse",
                path.display()
            );
        }
    }

    #[test]
    fn unsafe_names_never_reach_the_filesystem() {
        for n in [
            "",
            "/abs",
            "a//b",
            ".",
            "..",
            "a/..",
            "native/../../etc",
            "a\\b",
        ] {
            assert!(!is_safe(n), "{n:?} must be rejected");
            assert!(file(std::path::Path::new("/bundle"), n).is_none());
        }
    }
}
