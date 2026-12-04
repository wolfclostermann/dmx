//! Lighting effect generators. All effects operate within a user-chosen hue
//! range so e.g. "blues through purples" can be selected and every effect
//! will stay inside that slice of the color wheel.

use crate::color::{hsv_to_rgb, triangle_wave, HueRange};
use crate::fixture::FixtureOutput;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    Static,
    Sweep,
    Pulse,
    Chase,
    Strobe,
    Twinkle,
}

impl EffectKind {
    pub const ALL: [EffectKind; 6] = [
        EffectKind::Static,
        EffectKind::Sweep,
        EffectKind::Pulse,
        EffectKind::Chase,
        EffectKind::Strobe,
        EffectKind::Twinkle,
    ];

    pub fn label(self) -> &'static str {
        match self {
            EffectKind::Static => "Static color",
            EffectKind::Sweep => "Sweep (ping-pong hue)",
            EffectKind::Pulse => "Pulse (breathe)",
            EffectKind::Chase => "Chase (alternate fixtures)",
            EffectKind::Strobe => "Strobe",
            EffectKind::Twinkle => "Twinkle (random)",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            EffectKind::Static => "Static",
            EffectKind::Sweep => "Sweep",
            EffectKind::Pulse => "Pulse",
            EffectKind::Chase => "Chase",
            EffectKind::Strobe => "Strobe",
            EffectKind::Twinkle => "Twinkle",
        }
    }

    pub fn default_settings(self) -> EffectSettings {
        let (speed, spread, duration_secs) = match self {
            EffectKind::Static => (0.0, 0.0, 30),
            // Full purple->orange->purple round trip every ~33s, fixtures a quarter-cycle apart.
            EffectKind::Sweep => (0.03, 0.5, 60),
            // One slow breath every 5s, fixtures breathing alternately.
            EffectKind::Pulse => (0.2, 1.0, 45),
            // Each fixture lit for 1s, then the other.
            EffectKind::Chase => (0.5, 1.0, 20),
            // Moderate hardware strobe, kept short since it's harsh.
            EffectKind::Strobe => (0.3, 0.0, 10),
            // New colour drift roughly every 5s.
            EffectKind::Twinkle => (0.05, 0.0, 90),
        };
        EffectSettings { speed, spread, duration_secs }
    }
}

/// Settings that belong to one effect rather than being shared by all.
#[derive(Debug, Clone, Copy)]
pub struct EffectSettings {
    /// Effect speed in cycles per second (roughly).
    pub speed: f32,
    /// 0.0 = both fixtures in sync, 1.0 = fully opposite phase.
    pub spread: f32,
    /// How long this effect runs before auto-cycle moves on.
    pub duration_secs: u32,
}

/// Colour settings shared by every effect, plus the active effect.
#[derive(Debug, Clone, Copy)]
pub struct EffectParams {
    pub kind: EffectKind,
    pub hue_range: HueRange,
    /// Position of the static color within hue_range, 0.0..=1.0.
    pub position: f32,
    pub saturation: f32,
    pub brightness: f32,
    /// Overall DMX master dimmer (8ch mode), 0..=255.
    pub master: u8,
    pub uv: u8,
    pub blackout: bool,
}

impl Default for EffectParams {
    fn default() -> Self {
        Self {
            kind: EffectKind::Twinkle,
            hue_range: HueRange::new(270.0, 35.0), // Halloween: purple, through magenta and red, to orange
            position: 0.5,
            saturation: 1.0,
            brightness: 1.0,
            master: 255,
            uv: 0,
            blackout: false,
        }
    }
}

fn hash(seed: u32, i: i64) -> f32 {
    let mut h = (i as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (seed as u64).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 31;
    h = h.wrapping_mul(0x94D0_49BB_1331_11EB);
    h ^= h >> 29;
    (h >> 40) as f32 / (1u32 << 24) as f32
}

/// Smooth value noise in 0.0..1.0: a new random target at each integer step
/// of `x`, eased between, so low speeds give slow drifts rather than jitter.
fn noise(seed: u32, x: f32) -> f32 {
    let i = x.floor();
    let f = x - i;
    let a = hash(seed, i as i64);
    let b = hash(seed, i as i64 + 1);
    a + (b - a) * (f * f * (3.0 - 2.0 * f))
}

/// Compute outputs for both fixtures at time `t` (seconds since start).
pub fn tick(params: &EffectParams, settings: &EffectSettings, t: f32) -> [FixtureOutput; 2] {
    if params.blackout {
        return [FixtureOutput::default(), FixtureOutput::default()];
    }

    let speed = settings.speed;
    // Waves repeat every 1.0 of phase, so fully opposite is a 0.5 offset.
    let phase_b = settings.spread * 0.5;

    match params.kind {
        EffectKind::Static => {
            let hue = params.hue_range.hue_at(params.position);
            let (r, g, b) = hsv_to_rgb(hue, params.saturation, params.brightness);
            let out = FixtureOutput { r, g, b, uv: params.uv, master: params.master, strobe: 0 };
            [out, out]
        }
        EffectKind::Sweep => {
            let make = |phase_offset: f32| {
                let pos = triangle_wave(t * speed + phase_offset);
                let hue = params.hue_range.hue_at(pos);
                let (r, g, b) = hsv_to_rgb(hue, params.saturation, params.brightness);
                FixtureOutput { r, g, b, uv: params.uv, master: params.master, strobe: 0 }
            };
            [make(0.0), make(phase_b)]
        }
        EffectKind::Pulse => {
            let hue = params.hue_range.hue_at(params.position);
            let make = |phase_offset: f32| {
                let wave = triangle_wave(t * speed + phase_offset);
                let (r, g, b) = hsv_to_rgb(hue, params.saturation, params.brightness * wave);
                let master = (params.master as f32 * wave).round() as u8;
                FixtureOutput { r, g, b, uv: params.uv, master, strobe: 0 }
            };
            [make(0.0), make(phase_b)]
        }
        EffectKind::Chase => {
            let hue = params.hue_range.hue_at(params.position);
            let (r, g, b) = hsv_to_rgb(hue, params.saturation, params.brightness);
            let make = |phase_offset: f32| {
                let on = triangle_wave(t * speed + phase_offset) > 0.5;
                if on {
                    FixtureOutput { r, g, b, uv: params.uv, master: params.master, strobe: 0 }
                } else {
                    FixtureOutput { r, g, b, uv: 0, master: 0, strobe: 0 }
                }
            };
            [make(0.0), make(phase_b)]
        }
        EffectKind::Strobe => {
            let hue = params.hue_range.hue_at(params.position);
            let (r, g, b) = hsv_to_rgb(hue, params.saturation, params.brightness);
            // Hardware strobe byte (CH8 on 8ch fixtures): map speed to 1..=255.
            let strobe_byte = (speed.clamp(0.0, 1.0) * 254.0 + 1.0).round() as u8;
            let out = FixtureOutput { r, g, b, uv: params.uv, master: params.master, strobe: strobe_byte };
            [out, out]
        }
        EffectKind::Twinkle => {
            let make = |seed: u32| {
                let n = noise(seed, t * speed * 4.0);
                let hue = params.hue_range.hue_at(n);
                let flicker = 0.15 + 0.85 * noise(seed + 97, t * speed * 9.0);
                let v = params.brightness * flicker;
                let (r, g, b) = hsv_to_rgb(hue, params.saturation, v);
                let master = (params.master as f32 * flicker).round() as u8;
                FixtureOutput { r, g, b, uv: params.uv, master, strobe: 0 }
            };
            [make(1), make(2)]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chase_default_lights_exactly_one_fixture() {
        let params = EffectParams { kind: EffectKind::Chase, ..Default::default() };
        let settings = EffectKind::Chase.default_settings();
        for step in 0..100 {
            let t = step as f32 * 0.037;
            let [a, b] = tick(&params, &settings, t);
            assert_ne!(a.master > 0, b.master > 0, "t={t}: both fixtures in the same state");
        }
    }
}
