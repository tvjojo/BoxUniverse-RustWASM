//! Device capability detection and fallback policy (P4-10).
//!
//! The WebGL2 renderer already clamps individual features at the point of use
//! (MSAA samples, shadow tiles, floating-point targets). This module makes the
//! policy explicit and testable in native Rust:
//!
//! * [`DeviceCapabilities`] is the raw device fact sheet (limits + extensions),
//! * [`RenderPlan`] is the concrete quality the engine will actually use,
//! * [`DeviceCapabilities::report`] explains each decision for the HUD/docs.
//!
//! Nothing here touches `web-sys`; the browser-specific extension probes live in
//! `webgl2.rs`, and the demo page only renders the resulting JSON.

use serde::Serialize;

/// The engine requests 4× MSAA and clamps it to the device limit.
pub const MSAA_REQUEST: u32 = 4;
/// The engine requests 8× anisotropic filtering when available.
pub const ANISOTROPY_REQUEST: u32 = 8;
/// Below this texture size the particle state grid (400 columns) is not viable.
pub const PARTICLE_MIN_TEXTURE_SIZE: u32 = 512;

/// Raw device facts gathered once when the renderer is created.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceCapabilities {
    pub max_texture_size: u32,
    pub max_samples: u32,
    pub supports_depth_texture: bool,
    pub supports_float_color: bool,
    pub supports_gpu_timer: bool,
    pub max_anisotropy: u32,
}

impl Default for DeviceCapabilities {
    fn default() -> Self {
        // Conservative floor used before initialisation / when a query fails.
        Self {
            max_texture_size: 2048,
            max_samples: 0,
            supports_depth_texture: false,
            supports_float_color: false,
            supports_gpu_timer: false,
            max_anisotropy: 0,
        }
    }
}

/// Quality choices derived from [`DeviceCapabilities`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RenderPlan {
    /// 0 = MSAA unavailable/disabled.
    pub msaa_samples: u32,
    /// `"RGBA16F"` when `EXT_color_buffer_float` exists, else `"RGBA8"`.
    pub color_target: &'static str,
    /// Directional shadow map edge in pixels; 0 = shadows disabled.
    pub shadow_map_size: u32,
    pub particles: bool,
    /// HDR cubemaps / RGBA16F environment targets.
    pub hdr_environment: bool,
    pub gpu_timer: bool,
    /// Effective anisotropy (0 = extension missing).
    pub anisotropy: u32,
}

impl DeviceCapabilities {
    /// Concrete render quality for this device.
    pub fn plan(&self) -> RenderPlan {
        let msaa_samples = if self.max_samples == 0 {
            0
        } else {
            MSAA_REQUEST.min(self.max_samples)
        };
        let shadow_map_size = if !self.supports_depth_texture {
            0
        } else if self.max_texture_size >= 4096 {
            1024
        } else if self.max_texture_size >= 2048 {
            512
        } else {
            0
        };
        RenderPlan {
            msaa_samples,
            color_target: if self.supports_float_color {
                "RGBA16F"
            } else {
                "RGBA8"
            },
            shadow_map_size,
            particles: self.supports_float_color
                && self.max_texture_size >= PARTICLE_MIN_TEXTURE_SIZE,
            hdr_environment: self.supports_float_color,
            gpu_timer: self.supports_gpu_timer,
            anisotropy: if self.max_anisotropy == 0 {
                0
            } else {
                ANISOTROPY_REQUEST.min(self.max_anisotropy)
            },
        }
    }

    /// One row per decision, with a machine-readable status.
    ///
    /// Status is `"on"`, `"fallback"` (feature exists in reduced form) or
    /// `"off"` (feature is disabled).
    pub fn report(&self) -> Vec<CapabilityRow> {
        let plan = self.plan();
        vec![
            CapabilityRow {
                feature: "depthTexture",
                status: if self.supports_depth_texture {
                    "on"
                } else {
                    "off"
                },
                detail: "depth textures are required for shadow maps".into(),
            },
            CapabilityRow {
                feature: "floatColor",
                status: if self.supports_float_color {
                    "on"
                } else {
                    "fallback"
                },
                detail: "EXT_color_buffer_float -> RGBA16F, else RGBA8".into(),
            },
            CapabilityRow {
                feature: "msaa",
                status: if plan.msaa_samples > 0 { "on" } else { "off" },
                detail: format!(
                    "requested {}x, using {}x (device max {}x)",
                    MSAA_REQUEST, plan.msaa_samples, self.max_samples
                ),
            },
            CapabilityRow {
                feature: "shadows",
                status: if plan.shadow_map_size > 0 {
                    "on"
                } else {
                    "off"
                },
                detail: if plan.shadow_map_size > 0 {
                    format!("{}x{} directional shadow map", plan.shadow_map_size, plan.shadow_map_size)
                } else {
                    "disabled: no depth texture or texture size below 2048".into()
                },
            },
            CapabilityRow {
                feature: "particles",
                status: if plan.particles { "on" } else { "off" },
                detail: "100k GPU particles need float color targets and a 512px texture".into(),
            },
            CapabilityRow {
                feature: "ibl",
                status: if plan.hdr_environment {
                    "on"
                } else {
                    "fallback"
                },
                detail: "HDR cubemaps use RGBA16F when available, else RGBA8".into(),
            },
            CapabilityRow {
                feature: "gpuTimer",
                status: if plan.gpu_timer { "on" } else { "off" },
                detail: "EXT_disjoint_timer_query_webgl2".into(),
            },
            CapabilityRow {
                feature: "anisotropy",
                status: if plan.anisotropy > 0 { "on" } else { "off" },
                detail: format!(
                    "requested {}x, using {}x (device max {}x)",
                    ANISOTROPY_REQUEST, plan.anisotropy, self.max_anisotropy
                ),
            },
        ]
    }
}

/// One line in the capability report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityRow {
    pub feature: &'static str,
    pub status: &'static str,
    pub detail: String,
}

/// JSON payload shared by `capabilityReport()` and `capabilityPlan(...)`.
pub fn capability_json(capabilities: &DeviceCapabilities) -> String {
    serde_json::json!({
        "device": capabilities,
        "plan": capabilities.plan(),
        "rows": capabilities.report(),
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn high_end() -> DeviceCapabilities {
        DeviceCapabilities {
            max_texture_size: 8192,
            max_samples: 8,
            supports_depth_texture: true,
            supports_float_color: true,
            supports_gpu_timer: true,
            max_anisotropy: 16,
        }
    }

    #[test]
    fn high_end_device_uses_the_full_plan() {
        let plan = high_end().plan();
        assert_eq!(plan.msaa_samples, 4);
        assert_eq!(plan.color_target, "RGBA16F");
        assert_eq!(plan.shadow_map_size, 1024);
        assert!(plan.particles);
        assert!(plan.hdr_environment);
        assert!(plan.gpu_timer);
        assert_eq!(plan.anisotropy, 8);
    }

    #[test]
    fn low_end_device_degrades_instead_of_failing() {
        let plan = DeviceCapabilities {
            max_texture_size: 2048,
            max_samples: 0,
            supports_depth_texture: true,
            supports_float_color: false,
            supports_gpu_timer: false,
            max_anisotropy: 0,
        }
        .plan();
        assert_eq!(plan.msaa_samples, 0);
        assert_eq!(plan.color_target, "RGBA8");
        assert_eq!(plan.shadow_map_size, 512);
        assert!(!plan.particles);
        assert!(!plan.hdr_environment);
        assert!(!plan.gpu_timer);
        assert_eq!(plan.anisotropy, 0);
    }

    #[test]
    fn missing_depth_texture_disables_shadows_even_on_big_gpus() {
        let caps = DeviceCapabilities {
            supports_depth_texture: false,
            ..high_end()
        };
        assert_eq!(caps.plan().shadow_map_size, 0);
        let shadows = caps
            .report()
            .into_iter()
            .find(|row| row.feature == "shadows")
            .unwrap();
        assert_eq!(shadows.status, "off");
    }

    #[test]
    fn tiny_texture_and_no_float_color_disable_particles() {
        let caps = DeviceCapabilities {
            max_texture_size: 256,
            supports_float_color: true,
            ..high_end()
        };
        assert!(!caps.plan().particles);

        let caps = DeviceCapabilities {
            supports_float_color: false,
            ..high_end()
        };
        assert!(!caps.plan().particles);
        assert_eq!(caps.plan().color_target, "RGBA8");
    }

    #[test]
    fn anisotropy_and_msaa_are_clamped_to_the_device() {
        let caps = DeviceCapabilities {
            max_samples: 2,
            max_anisotropy: 4,
            ..high_end()
        };
        let plan = caps.plan();
        assert_eq!(plan.msaa_samples, 2);
        assert_eq!(plan.anisotropy, 4);
    }

    #[test]
    fn report_has_one_row_per_capability() {
        let caps = high_end();
        let rows = caps.report();
        assert_eq!(rows.len(), 8);
        let features: Vec<_> = rows.iter().map(|row| row.feature).collect();
        assert_eq!(
            features,
            vec![
                "depthTexture",
                "floatColor",
                "msaa",
                "shadows",
                "particles",
                "ibl",
                "gpuTimer",
                "anisotropy",
            ]
        );
        assert!(rows.iter().all(|row| matches!(row.status, "on" | "off" | "fallback")));
    }

    #[test]
    fn json_payload_contains_device_plan_and_rows() {
        let json = capability_json(&high_end());
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(value["device"]["maxTextureSize"], 8192);
        assert_eq!(value["plan"]["colorTarget"], "RGBA16F");
        assert_eq!(value["rows"].as_array().unwrap().len(), 8);
    }
}