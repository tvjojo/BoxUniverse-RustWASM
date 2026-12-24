//! Color-grading presets and built-in LUT library (adapted from BoxUniverse
//! V766 / B3): pure CPU data consumed by the renderer's display filter pass.

use crate::lut::{generate_lut, Lut3D};

/// Neutral five-parameter grading.
pub const COLOR_GRADING_DEFAULT: [f32; 5] = [0.0, 0.0, 1.0, 1.0, 0.0];

/// Five-parameter grading preset in `set_color_grading` order:
/// `(temperature, tint, contrast, saturation, brightness)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GradingPreset {
    pub temperature: f32,
    pub tint: f32,
    pub contrast: f32,
    pub saturation: f32,
    pub brightness: f32,
}

impl GradingPreset {
    pub const fn new(
        temperature: f32,
        tint: f32,
        contrast: f32,
        saturation: f32,
        brightness: f32,
    ) -> Self {
        Self {
            temperature,
            tint,
            contrast,
            saturation,
            brightness,
        }
    }

    pub const fn neutral() -> Self {
        Self::new(0.0, 0.0, 1.0, 1.0, 0.0)
    }

    pub fn as_array(self) -> [f32; 5] {
        [
            self.temperature,
            self.tint,
            self.contrast,
            self.saturation,
            self.brightness,
        ]
    }
}

pub const GRADING_PRESET_NAMES: [&str; 6] =
    ["dawn", "noon", "dusk", "night", "dungeon", "flashback"];

pub fn builtin_grading_preset(name: &str) -> Option<GradingPreset> {
    Some(match name {
        "dawn" => GradingPreset::new(0.15, 0.08, 0.92, 0.95, 0.02),
        "noon" => GradingPreset::neutral(),
        "dusk" => GradingPreset::new(0.32, 0.12, 1.05, 1.08, -0.02),
        "night" => GradingPreset::new(-0.28, -0.10, 1.12, 0.88, -0.10),
        "dungeon" => GradingPreset::new(-0.15, -0.05, 1.15, 0.62, -0.16),
        "flashback" => GradingPreset::new(0.05, 0.0, 0.88, 0.35, 0.14),
        _ => return None,
    })
}

/// Clamp grading parameters into the shader's supported ranges.
pub fn clamp_grading(params: [f32; 5]) -> [f32; 5] {
    let fix = |v: f32, min: f32, max: f32, default: f32| {
        if v.is_finite() {
            v.clamp(min, max)
        } else {
            default
        }
    };
    [
        fix(params[0], -1.0, 1.0, 0.0),
        fix(params[1], -1.0, 1.0, 0.0),
        fix(params[2], 0.0, 2.0, 1.0),
        fix(params[3], 0.0, 2.0, 1.0),
        fix(params[4], -1.0, 1.0, 0.0),
    ]
}

pub const BUILTIN_LUT_SIZE: u32 = 17;
pub const LUT_PRESET_NAMES: [&str; 8] = [
    "day",
    "dusk",
    "night",
    "map_verdant",
    "map_arid",
    "indoor_warm",
    "low_hp",
    "boss_cold",
];

/// Generate one built-in procedural LUT (17³, deterministic).
pub fn builtin_lut(name: &str) -> Option<Lut3D> {
    let lut = match name {
        "day" => generate_lut(BUILTIN_LUT_SIZE, |r, g, b| [r, g, b]),
        "dusk" => generate_lut(BUILTIN_LUT_SIZE, |r, g, b| {
            [(r * 1.06).min(1.0), g * 1.01, (b * 0.90).max(0.0)]
        }),
        "night" => generate_lut(BUILTIN_LUT_SIZE, |r, g, b| {
            [(r * 0.82).max(0.0), (g * 0.88).max(0.0), (b * 1.05).min(1.0)]
        }),
        "map_verdant" => generate_lut(BUILTIN_LUT_SIZE, |r, g, b| {
            [(r * 0.98).max(0.0), (g * 1.05).min(1.0), (b * 0.97).max(0.0)]
        }),
        "map_arid" => generate_lut(BUILTIN_LUT_SIZE, |r, g, b| {
            [(r * 1.02).min(1.0), g, (b * 0.88).max(0.0)]
        }),
        "indoor_warm" => generate_lut(BUILTIN_LUT_SIZE, |r, g, b| {
            [(r * 1.05).min(1.0), (g * 0.99).max(0.0), (b * 0.90).max(0.0)]
        }),
        "low_hp" => generate_lut(BUILTIN_LUT_SIZE, |r, g, b| {
            let luma = 0.2126 * r + 0.7152 * g + 0.0722 * b;
            [
                (luma + (r - luma) * 0.6 + 0.05).clamp(0.0, 1.0),
                (luma + (g - luma) * 0.6).clamp(0.0, 1.0),
                (luma + (b - luma) * 0.6).clamp(0.0, 1.0),
            ]
        }),
        "boss_cold" => generate_lut(BUILTIN_LUT_SIZE, |r, g, b| {
            [(r * 0.90).max(0.0), (g * 0.95).max(0.0), (b * 1.06).min(1.0)]
        }),
        _ => return None,
    };
    Some(lut)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grading_presets_cover_all_names() {
        for name in GRADING_PRESET_NAMES {
            assert!(builtin_grading_preset(name).is_some(), "{name}");
        }
        assert_eq!(
            builtin_grading_preset("noon"),
            Some(GradingPreset::neutral())
        );
        assert!(builtin_grading_preset("nope").is_none());
    }

    #[test]
    fn clamp_grading_is_finite_and_bounded() {
        let p = clamp_grading([99.0, -99.0, 0.0, 99.0, f32::NAN]);
        assert_eq!(p, [1.0, -1.0, 0.0, 2.0, 0.0]);
    }

    #[test]
    fn builtin_luts_are_deterministic_and_sized() {
        let a = builtin_lut("dusk").expect("dusk");
        let b = builtin_lut("dusk").expect("dusk");
        assert_eq!(a, b);
        assert_eq!(a.size, BUILTIN_LUT_SIZE);
        assert_eq!(a.rgba.len(), (BUILTIN_LUT_SIZE.pow(3) * 4) as usize);
        assert!(builtin_lut("day").is_some());
        assert!(builtin_lut("missing").is_none());
    }
}
