//! Mobile quality presets and adaptive render-scale control (P3-19).
//!
//! Both pieces are pure Rust so the thresholds and clamps can be unit-tested
//! without a browser. The renderer applies the chosen preset to MSAA, CSM,
//! SSAO/DOF/Bloom/FXAA/vignette and the render scale.

use crate::capabilities::DeviceCapabilities;

/// One named quality tier.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QualityPreset {
    pub name: &'static str,
    pub msaa: u32,
    pub cascades: u32,
    pub shadow_distance: f32,
    pub ssao: bool,
    pub ssao_strength: f32,
    pub ssao_radius: f32,
    pub bloom: bool,
    pub bloom_intensity: f32,
    pub bloom_threshold: f32,
    pub dof: bool,
    pub fxaa: bool,
    pub vignette: bool,
    pub render_scale: f32,
}

const PRESETS: [QualityPreset; 4] = [
    QualityPreset {
        name: "high",
        msaa: 4,
        cascades: 4,
        shadow_distance: 200.0,
        ssao: true,
        ssao_strength: 0.8,
        ssao_radius: 0.7,
        bloom: true,
        bloom_intensity: 0.65,
        bloom_threshold: 0.72,
        dof: true,
        fxaa: true,
        vignette: true,
        render_scale: 1.0,
    },
    QualityPreset {
        name: "balanced",
        msaa: 2,
        cascades: 2,
        shadow_distance: 120.0,
        ssao: true,
        ssao_strength: 0.6,
        ssao_radius: 0.7,
        bloom: true,
        bloom_intensity: 0.5,
        bloom_threshold: 0.78,
        dof: false,
        fxaa: true,
        vignette: true,
        render_scale: 0.85,
    },
    QualityPreset {
        name: "mobile",
        msaa: 1,
        cascades: 1,
        shadow_distance: 80.0,
        ssao: false,
        ssao_strength: 0.0,
        ssao_radius: 0.6,
        bloom: true,
        bloom_intensity: 0.4,
        bloom_threshold: 0.82,
        dof: false,
        fxaa: true,
        vignette: true,
        render_scale: 0.7,
    },
    QualityPreset {
        name: "low",
        msaa: 1,
        cascades: 1,
        shadow_distance: 60.0,
        ssao: false,
        ssao_strength: 0.0,
        ssao_radius: 0.6,
        bloom: false,
        bloom_intensity: 0.0,
        bloom_threshold: 1.0,
        dof: false,
        fxaa: false,
        vignette: true,
        render_scale: 0.55,
    },
];

impl QualityPreset {
    pub fn parse(name: &str) -> Option<Self> {
        match name.to_ascii_lowercase().as_str() {
            "high" => Some(PRESETS[0]),
            "balanced" => Some(PRESETS[1]),
            "mobile" => Some(PRESETS[2]),
            "low" => Some(PRESETS[3]),
            _ => None,
        }
    }

    pub fn all() -> &'static [QualityPreset] {
        &PRESETS
    }

    /// Pick a conservative tier from device facts and a page-provided mobile
    /// hint. `high` is never chosen automatically — it stays an explicit
    /// opt-in so weak cooling/thermals cannot be pushed by a heuristic.
    ///
    /// - very weak (small textures, no float colour and no MSAA) → `low`
    /// - mobile / 2k–4k textures / no float colour → `mobile`
    /// - capable desktop → `balanced`
    pub fn auto(device: &DeviceCapabilities, mobile_hint: bool) -> Self {
        if device.max_texture_size < 2048
            || (device.max_samples == 0 && !device.supports_float_color)
        {
            PRESETS[3] // low
        } else if mobile_hint || device.max_texture_size < 4096 || !device.supports_float_color
        {
            PRESETS[2] // mobile
        } else {
            PRESETS[1] // balanced
        }
    }
}

/// Frame-time driven render-scale controller.
///
/// The scale drops after 20 sustained slow frames and only rises after 90
/// sustained fast frames, with a cooldown after each change. That asymmetry
/// avoids oscillating around the target while still recovering when headroom
/// returns (for example after the user stops moving the camera).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdaptiveResolution {
    enabled: bool,
    scale: f32,
    min_scale: f32,
    max_scale: f32,
    target_ms: f32,
    slow_frames: u32,
    fast_frames: u32,
    cooldown: u32,
}

impl Default for AdaptiveResolution {
    fn default() -> Self {
        Self {
            enabled: false,
            scale: 1.0,
            min_scale: 0.4,
            max_scale: 1.0,
            target_ms: 1000.0 / 60.0,
            slow_frames: 0,
            fast_frames: 0,
            cooldown: 0,
        }
    }
}

impl AdaptiveResolution {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        self.slow_frames = 0;
        self.fast_frames = 0;
        self.cooldown = 0;
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn set_target_fps(&mut self, fps: f32) {
        let fps = if fps.is_finite() {
            fps.clamp(24.0, 120.0)
        } else {
            60.0
        };
        self.target_ms = 1000.0 / fps;
        self.slow_frames = 0;
        self.fast_frames = 0;
    }

    pub fn target_fps(&self) -> f32 {
        1000.0 / self.target_ms
    }

    /// Reset to a manual scale (preset switch or an explicit slider change).
    pub fn reset(&mut self, scale: f32) {
        self.scale = if scale.is_finite() {
            scale.clamp(self.min_scale, self.max_scale)
        } else {
            self.max_scale
        };
        self.slow_frames = 0;
        self.fast_frames = 0;
        self.cooldown = 0;
    }

    /// Feed one frame time. Returns the new scale when it changed.
    ///
    /// Values above 500 ms are treated as a tab-resume hiccup and ignored.
    pub fn update(&mut self, frame_ms: f32) -> Option<f32> {
        if !self.enabled || !frame_ms.is_finite() || frame_ms <= 0.0 || frame_ms > 500.0 {
            return None;
        }
        if self.cooldown > 0 {
            self.cooldown -= 1;
            return None;
        }

        let slow_threshold = self.target_ms * 1.12;
        let fast_threshold = self.target_ms * 0.82;
        if frame_ms > slow_threshold {
            self.slow_frames = self.slow_frames.saturating_add(1);
            self.fast_frames = 0;
        } else if frame_ms < fast_threshold {
            self.fast_frames = self.fast_frames.saturating_add(1);
            self.slow_frames = 0;
        } else {
            self.slow_frames = 0;
            self.fast_frames = 0;
        }

        if self.slow_frames >= 20 {
            self.slow_frames = 0;
            let next = (self.scale - 0.1).max(self.min_scale);
            if next < self.scale - 1.0e-4 {
                self.scale = next;
                self.cooldown = 45;
                return Some(next);
            }
            self.cooldown = 45;
            return None;
        }

        if self.fast_frames >= 90 {
            self.fast_frames = 0;
            let next = (self.scale + 0.05).min(self.max_scale);
            if next > self.scale + 1.0e-4 {
                self.scale = next;
                self.cooldown = 90;
                return Some(next);
            }
            self.cooldown = 90;
            return None;
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_parse_and_are_ordered_by_cost() {
        let high = QualityPreset::parse("high").unwrap();
        let balanced = QualityPreset::parse("balanced").unwrap();
        let mobile = QualityPreset::parse("mobile").unwrap();
        let low = QualityPreset::parse("low").unwrap();

        assert_eq!(high.msaa, 4);
        assert_eq!(mobile.msaa, 1);
        assert!(mobile.render_scale < balanced.render_scale);
        assert!(balanced.render_scale < high.render_scale);
        assert!(high.ssao && high.dof && high.bloom && high.fxaa);
        assert!(!mobile.ssao && !mobile.dof);
        assert!(!low.bloom && !low.fxaa);
        assert!(QualityPreset::parse("HIGH").is_some());
        assert!(QualityPreset::parse("ultra").is_none());
        assert_eq!(QualityPreset::all().len(), 4);
    }

    #[test]
fn auto_tier_is_conservative_and_never_picks_high() {
        let strong = crate::capabilities::DeviceCapabilities {
            max_texture_size: 16384,
            max_samples: 8,
            supports_depth_texture: true,
            supports_float_color: true,
            supports_gpu_timer: true,
            max_anisotropy: 16,
        };
        assert_eq!(QualityPreset::auto(&strong, false).name, "balanced");
        assert_eq!(QualityPreset::auto(&strong, true).name, "mobile");

        let mid = crate::capabilities::DeviceCapabilities {
            max_texture_size: 2048,
            ..strong
        };
        assert_eq!(QualityPreset::auto(&mid, false).name, "mobile");

        let weak = crate::capabilities::DeviceCapabilities {
            max_texture_size: 2048,
            max_samples: 0,
            supports_float_color: false,
            ..strong
        };
        assert_eq!(QualityPreset::auto(&weak, false).name, "low");

        let no_float = crate::capabilities::DeviceCapabilities {
            supports_float_color: false,
            ..strong
        };
        assert_eq!(QualityPreset::auto(&no_float, false).name, "mobile");
        assert_ne!(QualityPreset::auto(&strong, false).name, "high");
    }

    #[test]
    fn slow_frames_lower_the_scale_after_the_window() {
        let mut controller = AdaptiveResolution::new();
        controller.set_enabled(true);
        controller.set_target_fps(30.0);
        controller.reset(0.7);
        let mut change = None;
        for _ in 0..20 {
            change = controller.update(40.0);
        }
        assert!((change.unwrap() - 0.6).abs() < 1e-5);
        assert!((controller.scale() - 0.6).abs() < 1e-5);
    }

    #[test]
    fn fast_frames_raise_the_scale_after_the_window() {
        let mut controller = AdaptiveResolution::new();
        controller.set_enabled(true);
        controller.set_target_fps(30.0);
        controller.reset(0.6);
        let mut change = None;
        for _ in 0..90 {
            change = controller.update(10.0);
        }
        assert!((change.unwrap() - 0.65).abs() < 1e-5);
        assert!((controller.scale() - 0.65).abs() < 1e-5);
    }

    #[test]
    fn mid_range_frames_do_not_oscillate() {
        let mut controller = AdaptiveResolution::new();
        controller.set_enabled(true);
        controller.set_target_fps(30.0);
        controller.reset(0.7);
        for _ in 0..200 {
            assert_eq!(controller.update(33.0), None);
        }
        assert!((controller.scale() - 0.7).abs() < 1e-5);
    }

    #[test]
    fn cooldown_blocks_rapid_second_changes() {
        let mut controller = AdaptiveResolution::new();
        controller.set_enabled(true);
        controller.set_target_fps(30.0);
        controller.reset(0.8);
        for _ in 0..20 {
            controller.update(45.0);
        }
        assert!((controller.scale() - 0.7).abs() < 1e-5);
        // The next 45 frames are cooldown; a second drop must wait.
        for _ in 0..45 {
            assert_eq!(controller.update(45.0), None);
        }
        for _ in 0..20 {
            controller.update(45.0);
        }
        assert!((controller.scale() - 0.6).abs() < 1e-5);
    }

    #[test]
    fn scale_is_clamped_at_both_ends() {
        let mut controller = AdaptiveResolution::new();
        controller.set_enabled(true);
        controller.set_target_fps(30.0);
        controller.reset(0.4);
        for _ in 0..60 {
            controller.update(100.0);
        }
        assert!((controller.scale() - 0.4).abs() < 1e-5);

        controller.reset(1.0);
        for _ in 0..200 {
            controller.update(5.0);
        }
        assert!((controller.scale() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn disabled_controller_and_resume_hiccups_are_ignored() {
        let mut controller = AdaptiveResolution::new();
        controller.set_target_fps(30.0);
        controller.reset(0.7);
        for _ in 0..120 {
            assert_eq!(controller.update(40.0), None);
        }
        controller.set_enabled(true);
        assert_eq!(controller.update(900.0), None);
        assert!((controller.scale() - 0.7).abs() < 1e-5);
    }

    #[test]
    fn target_fps_is_clamped() {
        let mut controller = AdaptiveResolution::new();
        controller.set_target_fps(30.0);
        assert!((controller.target_fps() - 30.0).abs() < 1e-4);
        controller.set_target_fps(1.0);
        assert!((controller.target_fps() - 24.0).abs() < 1e-4);
        controller.set_target_fps(1000.0);
        assert!((controller.target_fps() - 120.0).abs() < 1e-4);
    }
}