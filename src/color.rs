//! HSV color helpers and hue-range utilities used by effects.

/// A range of hues (in degrees, 0..360) that effects are constrained to.
/// Supports wrapping ranges (e.g. min=320, max=20 sweeps through red/magenta).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HueRange {
    pub min_deg: f32,
    pub max_deg: f32,
}

impl HueRange {
    pub fn new(min_deg: f32, max_deg: f32) -> Self {
        Self {
            min_deg: min_deg.rem_euclid(360.0),
            max_deg: max_deg.rem_euclid(360.0),
        }
    }

    /// Span of the range in degrees, always positive, handling wraparound.
    pub fn span(&self) -> f32 {
        let d = self.max_deg - self.min_deg;
        if d <= 0.0 { d + 360.0 } else { d }
    }

    /// Map a 0.0..=1.0 position into a hue (degrees) within this range.
    pub fn hue_at(&self, pos: f32) -> f32 {
        let pos = pos.rem_euclid(1.0);
        (self.min_deg + self.span() * pos).rem_euclid(360.0)
    }
}

/// Convert HSV (h: 0..360, s: 0..1, v: 0..1) to 8-bit RGB.
pub fn hsv_to_rgb(h: f32, s: f32, v: f32) -> (u8, u8, u8) {
    let h = h.rem_euclid(360.0);
    let s = s.clamp(0.0, 1.0);
    let v = v.clamp(0.0, 1.0);

    let c = v * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = v - c;

    let (r1, g1, b1) = match h as u32 {
        0..=59 => (c, x, 0.0),
        60..=119 => (x, c, 0.0),
        120..=179 => (0.0, c, x),
        180..=239 => (0.0, x, c),
        240..=299 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };

    let to_u8 = |v: f32| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    (to_u8(r1), to_u8(g1), to_u8(b1))
}

/// Triangle wave in 0.0..=1.0 for ping-ponging a value back and forth.
pub fn triangle_wave(phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    if p < 0.5 { p * 2.0 } else { 2.0 - p * 2.0 }
}
