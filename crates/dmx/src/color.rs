pub type Color = [f32; 3];

pub const COUNT: usize = 3;
const NEIGHBOR: f32 = 0.08;
const DARK: f32 = 0.12;
const GRAY: f32 = 0.2;
const WARM: Color = [1.0, 0.55, 0.2];

fn hue(c: Color) -> f32 {
    let [r, g, b] = c;
    let (hi, lo) = (r.max(g).max(b), r.min(g).min(b));
    let d = (hi - lo).max(f32::EPSILON);
    let h = if hi == r { (g - b) / d } else if hi == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
    (h / 6.0).rem_euclid(1.0)
}

fn apart(a: f32, b: f32) -> f32 {
    let d = (a - b).abs();
    d.min(1.0 - d)
}

fn led(c: Color) -> Color {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    c.map(|v| ((v - lo * 0.8) / (hi - lo * 0.8)).powf(2.2))
}

pub fn vivid(palette: &[Color]) -> [Color; COUNT] {
    let mut hues: Vec<f32> = vec![];
    let mut out: Vec<Color> = vec![];
    for &c in palette {
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        if hi < DARK || (hi - lo) / hi < GRAY || hues.iter().any(|&h| apart(h, hue(c)) < NEIGHBOR) {
            continue;
        }
        hues.push(hue(c));
        out.push(led(c));
        if out.len() == COUNT {
            break;
        }
    }
    if out.is_empty() {
        out.push(WARM);
    }
    std::array::from_fn(|i| out[i % out.len()])
}

pub fn mix(a: Color, b: Color, k: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_distinct_vivid_colors_in_order() {
        let gray = [0.5, 0.5, 0.52];
        let black = [0.05, 0.0, 0.0];
        let [a, b, c] = vivid(&[gray, black, [0.6, 0.2, 0.1], [0.62, 0.2, 0.12], [0.1, 0.2, 0.7]]);
        assert!(a[0] == 1.0 && a[1] < 0.2 && a[2] < 0.1, "orange red, at full brightness: {a:?}");
        assert!(b[2] == 1.0 && b[0] < 0.1, "blue: {b:?}");
        assert_eq!(a, c, "repeats when there are only two");
    }

    #[test]
    fn a_gray_cover_lights_warm() {
        assert_eq!(vivid(&[[0.3; 3], [0.8; 3]]), [WARM; COUNT]);
        assert_eq!(vivid(&[]), [WARM; COUNT]);
    }
}
