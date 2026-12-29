//! The scene-picture name check: a preset name is a path under the app's own
//! `pictures/` folder, so the droid only reads one it can be sure stays inside.
//! The android crate reads the JPEG; this is the check a host can test.

/// Whether a preset name is a safe relative path under the pictures folder:
/// no empty or `.`/`..` segments, so a read cannot walk out of it.
pub fn safe_name(name: &str) -> bool {
    name.split('/')
        .all(|s| !s.is_empty() && s != "." && s != "..")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_names_are_safe() {
        assert!(safe_name("geiss/tunnel"));
        assert!(safe_name("tunnel.milk"));
        assert!(safe_name("a/b/c"));
    }

    #[test]
    fn traversal_is_not_safe() {
        assert!(!safe_name("../etc/passwd"));
        assert!(!safe_name("a/../../b"));
        assert!(!safe_name("/etc"));
        assert!(!safe_name("a//b"));
        assert!(!safe_name("."));
        assert!(!safe_name(".."));
        assert!(!safe_name("a/."));
        assert!(!safe_name("a/.."));
        assert!(!safe_name("a//"));
    }
}
