#[derive(Clone, Debug, PartialEq)]
pub struct Bands(Vec<[f32; 3]>);

impl Bands {
    pub fn new(columns: &[u8]) -> Option<Self> {
        let (columns, _) = columns.as_chunks::<3>();
        let flat = columns.iter().all(|[low, mid, _]| low == mid);
        let heights = columns.iter().map(|c| if flat { [c[0].max(c[2]); 3] } else { *c });
        let mut loudest = [0u8; 3];
        for c in heights.clone() {
            loudest = std::array::from_fn(|i| loudest[i].max(c[i]));
        }
        let bands: Vec<[f32; 3]> = heights.map(|c| std::array::from_fn(|i| c[i] as f32 / loudest[i].max(1) as f32)).collect();
        (loudest != [0; 3]).then_some(Self(bands))
    }

    pub fn mean(&self, from: f64, to: f64) -> [f32; 3] {
        let column = |along: f64| (along.clamp(0.0, 1.0) * self.0.len() as f64).round() as usize;
        let start = column(from).min(self.0.len() - 1);
        let part = &self.0[start..column(to).max(start + 1)];
        std::array::from_fn(|i| part.iter().map(|c| c[i]).sum::<f32>() / part.len() as f32)
    }

    pub fn at(&self, along: f64) -> [f32; 3] {
        let x = (along * self.0.len() as f64 - 0.5).clamp(0.0, (self.0.len() - 1) as f64);
        let (i, k) = (x as usize, x.fract() as f32);
        let (a, b) = (self.0[i], self.0[(i + 1).min(self.0.len() - 1)]);
        std::array::from_fn(|n| a[n] + (b[n] - a[n]) * k)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_blue_waveform_has_one_height_for_every_band() {
        let bands = Bands::new(&[10, 10, 127, 0, 0, 64]).unwrap();
        assert_eq!(bands.at(0.0), [1.0; 3]);
        assert_eq!(bands.at(1.0), [64.0 / 127.0; 3]);
        assert_eq!((Bands::new(&[]), Bands::new(&[0; 6])), (None, None));
    }
}
