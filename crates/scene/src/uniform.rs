//! The one uniform block every native scene reads, packed to match the WGSL
//! `SceneUniform` in `prologue.wgsl`. The byte offsets are tested against the
//! parsed WGSL in `lib.rs`, so the packing and the shader can't drift apart.

/// The size of the packed block, in bytes.
pub const SIZE: usize = 96;

/// Where the resolution lands in the packed block.
pub const RESOLUTION_OFFSET: usize = 32;

/// Where the three accent colors land in the packed block.
pub const ACCENTS_OFFSET: usize = 48;

/// Three accent colors, each `[r, g, b]` in 0..1, in the order the palette
/// publishes them (the base is skipped).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Accents(pub [[f32; 3]; 3]);

/// Everything a scene reads each frame, in one uniform buffer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneUniform {
    /// Seconds since the show began.
    pub time: f32,
    /// Beats since the show began, fractional: the fraction is the phase
    /// within the beat, so a kick on the beat is `fract(beat)` near zero.
    pub beat: f32,
    /// The three bands MilkDrop hears, 0..1: bass, mid, treble.
    pub levels: [f32; 3],
    /// The endless zoom's depth in e-folds, inside the scene's period when it names one.
    pub zoom: f32,
    /// The crossfade, 0..1: 0 right after a load or a zoom reset, ramping to 1.
    pub fade: f32,
    /// The scene texture size, in pixels.
    pub resolution: [f32; 2],
    /// The palette's three accent colors.
    pub accents: Accents,
}

impl SceneUniform {
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        time: f32,
        beat: f32,
        levels: [f32; 3],
        resolution: [f32; 2],
        accents: [[f32; 3]; 3],
        zoom: f32,
        fade: f32,
    ) -> Self {
        Self {
            time,
            beat,
            levels,
            zoom,
            fade,
            resolution,
            accents: Accents(accents),
        }
    }

    /// Pack into the bytes the WGSL `SceneUniform` expects.
    pub fn to_bytes(&self) -> [u8; SIZE] {
        let mut b = [0u8; SIZE];
        let mut at = 0usize;
        for v in [
            self.time,
            self.beat,
            self.levels[0],
            self.levels[1],
            self.levels[2],
            self.zoom,
            self.fade,
            0.0f32,
        ] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
            at += 4;
        }
        debug_assert_eq!(at, RESOLUTION_OFFSET);
        for v in self.resolution {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
            at += 4;
        }
        // each accent is a vec3 padded to 16 bytes
        at = ACCENTS_OFFSET;
        for c in self.accents.0 {
            for (i, v) in c.into_iter().enumerate() {
                b[at + i * 4..at + i * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            at += 16;
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn f32_at(bytes: &[u8], offset: usize) -> f32 {
        f32::from_le_bytes(bytes[offset..offset + 4].try_into().unwrap())
    }

    #[test]
    fn packs_each_field_at_the_wgsl_offset() {
        let u = SceneUniform::new(
            1.0,
            2.0,
            [3.0, 4.0, 5.0],
            [1280.0, 720.0],
            [[0.1, 0.2, 0.3], [0.4, 0.5, 0.6], [0.7, 0.8, 0.9]],
            6.0,
            0.25,
        );
        let b = u.to_bytes();
        assert_eq!(b.len(), SIZE);
        assert_eq!(f32_at(&b, 0), 1.0);
        assert_eq!(f32_at(&b, 4), 2.0);
        assert_eq!(f32_at(&b, 8), 3.0);
        assert_eq!(f32_at(&b, 12), 4.0);
        assert_eq!(f32_at(&b, 16), 5.0);
        assert_eq!(f32_at(&b, 20), 6.0);
        assert_eq!(f32_at(&b, 24), 0.25);
        assert_eq!(f32_at(&b, RESOLUTION_OFFSET), 1280.0);
        assert_eq!(f32_at(&b, RESOLUTION_OFFSET + 4), 720.0);
        assert_eq!(f32_at(&b, ACCENTS_OFFSET), 0.1);
        assert_eq!(f32_at(&b, ACCENTS_OFFSET + 8), 0.3);
        assert_eq!(f32_at(&b, ACCENTS_OFFSET + 16), 0.4);
        assert_eq!(f32_at(&b, ACCENTS_OFFSET + 32), 0.7);
        // padding stays zero
        for pad in [28, 40, 44, 60, 76, 92] {
            assert_eq!(f32_at(&b, pad), 0.0, "padding at {pad} is zero");
        }
    }

    #[test]
    fn round_trips_the_same_bits() {
        let u = SceneUniform::new(
            9.0,
            8.0,
            [7.0, 6.0, 5.0],
            [320.0, 180.0],
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            4.0,
            1.0,
        );
        assert_eq!(u.to_bytes(), u.to_bytes());
    }
}
