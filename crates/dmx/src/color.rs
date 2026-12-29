pub type Color = [f32; 3];

pub const COUNT: usize = 3;

pub fn led(c: Color) -> Color {
    let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
    c.map(|v| ((v - lo * 0.8) / (hi - lo * 0.8).max(f32::EPSILON)).powf(2.2))
}

pub fn mix(a: Color, b: Color, k: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}
