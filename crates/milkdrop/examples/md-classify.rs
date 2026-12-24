use serde_json::Value;
use std::collections::BTreeMap;

fn f(v: &Value, path: &str) -> f64 {
    path.split('.').try_fold(v, |v, k| v.get(k)).and_then(Value::as_f64).unwrap_or(0.0)
}

fn tags(r: &Value) -> Vec<&'static str> {
    let mut t = vec![];
    let path = r["path"].as_str().unwrap_or_default();
    if path.starts_with("! Transition/") {
        t.push("transition");
    }
    if r["status"] != "complete" {
        t.push("broken");
        return t;
    }
    if f(r, "switch_counts.shader_failures") + f(r, "steady_counts.shader_failures") > 0.0 {
        t.push("broken");
    }
    let (hz, area, red) = (f(r, "visual.full_flash_hz"), f(r, "visual.flash_frames"), f(r, "visual.red_frames"));
    if hz > 5.0 || red >= 0.2 {
        t.push("strobe");
    }
    if hz > 3.0 || area >= 0.3 || red >= 0.1 {
        t.push("flashy");
    }
    let (p90, black) = (f(r, "visual.luma_p90"), f(r, "visual.black_frames"));
    if p90 < 0.005 {
        t.push("empty");
    } else if black >= 0.9 {
        t.push("dark");
    } else if black >= 0.4 {
        t.push("dim");
    }
    if f(r, "visual.motion") < 0.002 && p90 >= 0.005 {
        t.push("static");
    }
    if f(r, "switch.over_16ms") > 10.0 {
        t.push("heavy-blend");
    }
    if f(r, "steady.p95") > 16.7 {
        t.push("slow");
    }
    t
}

fn name(path: &str) -> String {
    let path = path.replace('\\', "/");
    match path.len().checked_sub(5) {
        Some(i) if path.is_char_boundary(i) && path[i..].eq_ignore_ascii_case(".milk") => path[..i].to_string(),
        _ => path,
    }
}

fn main() -> anyhow::Result<()> {
    let inputs: Vec<String> = std::env::args().skip(1).collect();
    anyhow::ensure!(!inputs.is_empty(), "usage: md-classify survey.jsonl... > presets.json");
    let mut all = BTreeMap::new();
    for input in &inputs {
        for line in std::fs::read_to_string(input)?.lines().filter(|l| !l.trim().is_empty()) {
            let r: Value = serde_json::from_str(line)?;
            let Some(path) = r["path"].as_str() else { continue };
            all.insert(name(path), tags(&r));
        }
    }
    let mut counts = BTreeMap::new();
    for tag in all.values().flatten() {
        *counts.entry(*tag).or_insert(0) += 1;
    }
    let trusted: Vec<&String> = all.iter().filter(|(_, t)| t.is_empty()).map(|(k, _)| k).collect();
    eprintln!("md-classify: {} presets, {} trusted, {counts:?}", all.len(), trusted.len());
    let tagged: Vec<String> = all.iter().filter(|(_, t)| !t.is_empty()).map(|(k, v)| Ok(format!("    {}: {}", serde_json::to_string(k)?, serde_json::to_string(v)?))).collect::<serde_json::Result<_>>()?;
    let trusted: Vec<String> = trusted.iter().map(|k| Ok(format!("    {}", serde_json::to_string(k)?))).collect::<serde_json::Result<_>>()?;
    println!("{{\n  \"presets\": {{\n{}\n  }},\n  \"trusted\": [\n{}\n  ]\n}}", tagged.join(",\n"), trusted.join(",\n"));
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_match_the_library() {
        for (path, want) in [("a/b.milk", "a/b"), ("a\\b.Milk", "a/b"), ("martin - v1.0.milk", "martin - v1.0"), ("martin - v1.0", "martin - v1.0"), ("é.MILK", "é")] {
            assert_eq!(super::name(path), want);
        }
    }
}
