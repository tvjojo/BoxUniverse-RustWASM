//! WebXR frame data for the Rust WebGL2 renderer (P4-8, P4-9).
//!
//! The browser owns the XR session, reference space, viewer pose and input
//! sources — those APIs live in JS/TS, as the plan requires. This module only
//! consumes their numeric output:
//!
//! * per-eye **view** and **projection** matrices (column-major, exactly what
//!   `XRView.transform.inverse.matrix` / `XRView.projectionMatrix` expose),
//! * per-eye viewports (`XRWebGLLayer.getViewport(view)`),
//! * controller grip poses (`XRFrame.getPose(inputSource.gripSpace, refSpace)`),
//! * AR hit-test poses (`XRHitTestResult.getPose(refSpace).transform.matrix`).
//!
//! It is deliberately free of `web-sys`: every function here runs in native
//! unit tests, so flat-array parsing, matrix validation, stereo viewport
//! splitting and overlay placement are covered without a browser or headset.

use glam::{Mat4, Vec3};

use crate::webgl2::{SceneCamera, SceneMesh};

/// Floats in one column-major 4×4 matrix.
pub const MAT4_FLOATS: usize = 16;
/// Integers in one `(x, y, width, height)` viewport.
pub const VIEWPORT_INTS: usize = 4;
/// Floats per controller record: 16 pose + handedness + select + 2 reserved.
pub const CONTROLLER_FLOATS: usize = 20;
/// Floats in a hit-test pose matrix (P4-9).
pub const RETICLE_FLOATS: usize = 16;

/// One eye's rendering parameters for a single XR frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XrEye {
    /// World (reference-space) → eye-space transform.
    pub view: Mat4,
    /// Eye-space → clip-space transform supplied by the runtime.
    pub projection: Mat4,
    pub viewport: XrViewport,
}

/// Pixel rectangle inside the XR framebuffer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct XrViewport {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

impl XrViewport {
    pub fn is_valid(self) -> bool {
        self.x >= 0 && self.y >= 0 && self.width > 0 && self.height > 0
    }

    /// `(x, y, width, height)` for the GL scissor/viewport calls.
    pub fn as_array(self) -> [i32; 4] {
        [self.x, self.y, self.width, self.height]
    }
}

/// One controller grip pose for the current frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XrController {
    /// Grip-space → reference-space matrix.
    pub grip: Mat4,
    /// `0.0` = left, `1.0` = right, `0.5` = unknown (JS normalises the string).
    pub handedness: f32,
    /// True while the primary select action is held.
    pub select: bool,
}

impl XrController {
    /// `(r, g, b)` used for the grip cube and pointer ray.
    pub fn color(&self) -> [f32; 3] {
        if self.handedness < 0.5 {
            [0.32, 0.58, 1.0]
        } else {
            [1.0, 0.55, 0.28]
        }
    }
}

/// One frame of XR input, parsed and validated from the JS flat arrays.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct XrFrame {
    pub eyes: Vec<XrEye>,
    pub controllers: Vec<XrController>,
}

impl XrFrame {
    /// Parse `XRFrame` data for the Rust renderer.
    ///
    /// `views` / `projections` are `16 × eye_count` column-major floats;
    /// `viewports` is `4 × eye_count` integers; `controllers` is
    /// `20 × controller_count` (see [`CONTROLLER_FLOATS`]).
    pub fn from_arrays(
        views: &[f32],
        projections: &[f32],
        viewports: &[i32],
        controllers: &[f32],
    ) -> Result<Self, String> {
        if views.is_empty() {
            return Err("XR frame must contain at least one eye".into());
        }
        if views.len() % MAT4_FLOATS != 0 || projections.len() % MAT4_FLOATS != 0 {
            return Err("XR matrices must be whole 4×4 column-major arrays".into());
        }
        if views.len() != projections.len() {
            return Err(format!(
                "XR view/projection count mismatch: {} vs {} floats",
                views.len(),
                projections.len()
            ));
        }
        if viewports.len() % VIEWPORT_INTS != 0 {
            return Err("XR viewports must be (x, y, width, height) tuples".into());
        }
        let eye_count = views.len() / MAT4_FLOATS;
        if viewports.len() / VIEWPORT_INTS != eye_count {
            return Err(format!(
                "XR viewport count mismatch: {} eyes, {} viewports",
                eye_count,
                viewports.len() / VIEWPORT_INTS
            ));
        }

        let mut eyes = Vec::with_capacity(eye_count);
        for index in 0..eye_count {
            let offset = index * MAT4_FLOATS;
            let view = matrix(&views[offset..offset + MAT4_FLOATS], "view", index)?;
            let projection = matrix(
                &projections[offset..offset + MAT4_FLOATS],
                "projection",
                index,
            )?;
            let vp = &viewports[index * VIEWPORT_INTS..(index + 1) * VIEWPORT_INTS];
            let viewport = XrViewport {
                x: vp[0],
                y: vp[1],
                width: vp[2],
                height: vp[3],
            };
            if !viewport.is_valid() {
                return Err(format!(
                    "XR eye {index} has an invalid viewport ({}, {}, {}, {})",
                    viewport.x, viewport.y, viewport.width, viewport.height
                ));
            }
            eyes.push(XrEye {
                view,
                projection,
                viewport,
            });
        }

        if controllers.len() % CONTROLLER_FLOATS != 0 {
            return Err(format!(
                "XR controller data must be {CONTROLLER_FLOATS} floats per controller"
            ));
        }
        let mut parsed_controllers = Vec::with_capacity(controllers.len() / CONTROLLER_FLOATS);
        for (index, record) in controllers.chunks_exact(CONTROLLER_FLOATS).enumerate() {
            let grip = matrix(&record[..MAT4_FLOATS], "controller", index)?;
            let handedness = record[MAT4_FLOATS].clamp(0.0, 1.0);
            let select = record[MAT4_FLOATS + 1] >= 0.5;
            parsed_controllers.push(XrController {
                grip,
                handedness,
                select,
            });
        }

        Ok(Self {
            eyes,
            controllers: parsed_controllers,
        })
    }

    /// A `SceneCamera` whose position/forward match the first eye.
    ///
    /// Only the lighting path consumes this (specular needs the eye position,
    /// light-slot selection needs a camera). The actual rasterisation uses the
    /// runtime's view/projection matrices verbatim.
    pub fn camera(&self) -> Option<SceneCamera> {
        self.eyes.first().and_then(eye_camera)
    }
}

/// Derive the lighting camera for one eye from its inverse view matrix.
pub fn eye_camera(eye: &XrEye) -> Option<SceneCamera> {
    let inverse = eye.view.inverse();
    if !inverse.is_finite() {
        return None;
    }
    let position = inverse.transform_point3(Vec3::ZERO);
    let forward = inverse.transform_vector3(Vec3::NEG_Z).normalize_or_zero();
    if forward.length_squared() < 1.0e-8 {
        return None;
    }
    let target = position + forward;
    Some(SceneCamera {
        position: position.to_array(),
        target: target.to_array(),
        up: [0.0, 1.0, 0.0],
        fov_degrees: 60.0,
        near: 0.1,
        far: 500.0,
    })
}

/// Left/right half-screen viewports used by the synthetic session in tests
/// and by the desktop preview: a 960×540 canvas renders two 480×540 eyes.
pub fn stereo_viewports(width: i32, height: i32) -> [XrViewport; 2] {
    let width = width.max(2);
    let height = height.max(1);
    let left = width / 2;
    [
        XrViewport {
            x: 0,
            y: 0,
            width: left,
            height,
        },
        XrViewport {
            x: left,
            y: 0,
            width: width - left,
            height,
        },
    ]
}

/// A mesh drawn on top of the XR scene with a caller-supplied model matrix.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XrOverlay {
    pub mesh: SceneMesh,
    pub model: Mat4,
    pub color: [f32; 3],
    pub emissive: [f32; 3],
}

/// Grip cube + pointer ray for one controller.
pub fn controller_overlays(controller: &XrController) -> [XrOverlay; 2] {
    let color = controller.color();
    let emissive = if controller.select {
        [0.55, 0.75, 1.0]
    } else {
        [0.12, 0.2, 0.35]
    };
    let grip = controller.grip;
    let cube = grip * Mat4::from_scale(Vec3::splat(0.075));
    // A 0.5 m ray that starts just in front of the grip and points along the
    // controller's forward axis (-Z in grip space).
    let ray = grip
        * Mat4::from_translation(Vec3::new(0.0, 0.0, -0.34))
        * Mat4::from_scale(Vec3::new(0.005, 0.005, 0.32));
    [
        XrOverlay {
            mesh: SceneMesh::Cube,
            model: cube,
            color,
            emissive,
        },
        XrOverlay {
            mesh: SceneMesh::Cube,
            model: ray,
            color,
            emissive,
        },
    ]
}

/// AR hit-test reticle (P4-9).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct XrReticle {
    /// Hit pose in reference space (column-major, as WebXR reports it).
    pub model: Mat4,
}

impl XrReticle {
    /// Parse `XRHitTestResult.getPose(refSpace).transform.matrix`.
    ///
    /// An empty slice means "no hit this frame" and yields `Ok(None)`, which
    /// lets JS pass the same flat-array channel whether or not tracking found a
    /// surface.
    pub fn from_array(values: &[f32]) -> Result<Option<Self>, String> {
        if values.is_empty() {
            return Ok(None);
        }
        if values.len() != RETICLE_FLOATS {
            return Err(format!(
                "XR reticle matrix must be {RETICLE_FLOATS} column-major floats"
            ));
        }
        let model = matrix(values, "reticle", 0)?;
        Ok(Some(Self { model }))
    }
}

/// Cyan ring plus centre dot drawn at the AR hit point.
pub fn reticle_overlays(reticle: &XrReticle) -> [XrOverlay; 2] {
    let color = [0.45, 0.95, 1.0];
    let emissive = [0.35, 0.8, 1.0];
    // The torus primitive already lies in the XZ plane (main radius 0.35,
    // tube 0.15), so a 0.4 scale gives a 0.2 m ring. Lift the overlays a
    // little above the detected surface to avoid z-fighting.
    let lift = reticle.model * Mat4::from_translation(Vec3::new(0.0, 0.012, 0.0));
    [
        XrOverlay {
            mesh: SceneMesh::Torus,
            model: lift * Mat4::from_scale(Vec3::splat(0.4)),
            color,
            emissive,
        },
        XrOverlay {
            mesh: SceneMesh::Sphere,
            model: lift * Mat4::from_scale(Vec3::splat(0.02)),
            color: [1.0, 1.0, 1.0],
            emissive,
        },
    ]
}

fn matrix(values: &[f32], kind: &str, index: usize) -> Result<Mat4, String> {
    let mut columns = [0.0f32; MAT4_FLOATS];
    columns.copy_from_slice(values);
    let matrix = Mat4::from_cols_array(&columns);
    if !matrix.is_finite() {
        return Err(format!("XR {kind} matrix {index} contains NaN/Inf"));
    }
    if matrix.determinant().abs() < 1.0e-12 {
        return Err(format!("XR {kind} matrix {index} is singular"));
    }
    Ok(matrix)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn identity_eyes() -> (Vec<f32>, Vec<f32>, Vec<i32>) {
        (
            Mat4::IDENTITY.to_cols_array().to_vec(),
            Mat4::IDENTITY.to_cols_array().to_vec(),
            vec![0, 0, 480, 540],
        )
    }

    #[test]
    fn parses_two_eyes_and_viewports() {
        let [left, right] = stereo_viewports(960, 540);
        let mut views = Mat4::IDENTITY.to_cols_array().to_vec();
        views.extend_from_slice(&Mat4::from_translation(Vec3::new(0.03, 0.0, 0.0)).to_cols_array());
        let projections = Mat4::IDENTITY.to_cols_array().repeat(2);
        let viewports = [
            left.x, left.y, left.width, left.height,
            right.x, right.y, right.width, right.height,
        ];
        let frame = XrFrame::from_arrays(&views, &projections, &viewports, &[]).unwrap();
        assert_eq!(frame.eyes.len(), 2);
        assert_eq!(frame.eyes[0].viewport, left);
        assert_eq!(frame.eyes[1].viewport, right);
        assert!(frame.controllers.is_empty());
        assert_eq!(
            (frame.eyes[1].viewport.x, frame.eyes[1].viewport.width),
            (480, 480)
        );
    }

    #[test]
    fn stereo_viewports_split_odd_widths_without_gaps() {
        let [left, right] = stereo_viewports(961, 541);
        assert_eq!(left.width + right.width, 961);
        assert_eq!(right.x, left.width);
        assert_eq!(left.height, 541);
    }

    #[test]
    fn rejects_bad_eye_inputs() {
        let (views, projections, viewports) = identity_eyes();
        assert!(XrFrame::from_arrays(&[], &projections, &viewports, &[]).is_err());
        assert!(XrFrame::from_arrays(&views[..15], &projections, &viewports, &[]).is_err());
        assert!(XrFrame::from_arrays(&views, &projections[..15], &viewports, &[]).is_err());
        assert!(XrFrame::from_arrays(&views, &projections, &viewports[..3], &[]).is_err());
        assert!(XrFrame::from_arrays(&views, &projections, &[0, 0, 0, 540], &[]).is_err());
        assert!(XrFrame::from_arrays(&views, &projections, &[0, 0, 480, 540], &[0.0]).is_err());
    }

    #[test]
    fn rejects_nan_and_singular_matrices() {
        let (_, projections, viewports) = identity_eyes();
        let mut views = Mat4::IDENTITY.to_cols_array();
        views[0] = f32::NAN;
        let error = XrFrame::from_arrays(&views, &projections, &viewports, &[]).unwrap_err();
        assert!(error.contains("NaN"), "unexpected error: {error}");

        let singular = [0.0f32; 16];
        let error = XrFrame::from_arrays(&singular, &projections, &viewports, &[]).unwrap_err();
        assert!(error.contains("singular"), "unexpected error: {error}");
    }

    #[test]
    fn camera_matches_the_inverse_view_translation() {
        let (views, projections, viewports) = identity_eyes();
        let frame = XrFrame::from_arrays(&views, &projections, &viewports, &[]).unwrap();
        let camera = frame.camera().unwrap();
        assert_eq!(camera.position, [0.0, 0.0, 0.0]);
        // RH view looks down -Z, so the forward target is (0, 0, -1).
        assert_eq!(camera.target, [0.0, 0.0, -1.0]);
    }

    #[test]
    fn parses_controller_records_and_colours() {
        let view = Mat4::IDENTITY.to_cols_array();
        let projections = view.clone();
        let viewports = [0, 0, 480, 540];
        let mut controllers = Mat4::from_translation(Vec3::new(-0.3, 1.2, -0.4)).to_cols_array().to_vec();
        controllers.extend_from_slice(&[0.0, 1.0, 0.0, 0.0]);
        controllers.extend_from_slice(&Mat4::from_translation(Vec3::new(0.3, 1.2, -0.4)).to_cols_array());
        controllers.extend_from_slice(&[1.0, 0.0, 0.0, 0.0]);
        let frame = XrFrame::from_arrays(&view, &projections, &viewports, &controllers).unwrap();
        assert_eq!(frame.controllers.len(), 2);
        assert!(frame.controllers[0].handedness < 0.5);
        assert!(frame.controllers[0].select);
        assert_eq!(frame.controllers[0].color(), [0.32, 0.58, 1.0]);
        assert_eq!(frame.controllers[1].color(), [1.0, 0.55, 0.28]);
        assert_eq!(
            frame.controllers[1].grip.transform_point3(Vec3::ZERO),
            Vec3::new(0.3, 1.2, -0.4)
        );
    }

    #[test]
    fn controller_overlays_place_a_cube_and_a_forward_ray() {
        let controller = XrController {
            grip: Mat4::from_translation(Vec3::new(1.0, 1.5, -2.0)),
            handedness: 1.0,
            select: false,
        };
        let [cube, ray] = controller_overlays(&controller);
        assert_eq!(cube.mesh, SceneMesh::Cube);
        assert_eq!(ray.mesh, SceneMesh::Cube);
        assert_eq!(cube.model.transform_point3(Vec3::ZERO), Vec3::new(1.0, 1.5, -2.0));
        // The ray hangs in front of the grip on -Z and is longer than it is wide.
        let ray_mid = ray.model.transform_point3(Vec3::ZERO);
        assert!(ray_mid.z < -2.3, "ray midpoint should sit ahead of the grip: {ray_mid:?}");
        let ray_scale = ray.model.to_scale_rotation_translation().0;
        assert!(ray_scale.z > ray_scale.x * 10.0);
        assert!(cube.emissive[2] > cube.emissive[0]);
    }

    #[test]
    fn select_brightens_the_controller_emissive() {
        let base = XrController {
            grip: Mat4::IDENTITY,
            handedness: 1.0,
            select: false,
        };
        let pressed = XrController {
            select: true,
            ..base
        };
        let quiet = controller_overlays(&base)[0].emissive;
        let active = controller_overlays(&pressed)[0].emissive;
        assert!(active[1] > quiet[1]);
        assert!(active[2] > quiet[2]);
    }

    #[test]
    fn reticle_parses_empty_and_matrix_input() {
        assert_eq!(XrReticle::from_array(&[]).unwrap(), None);
        let hit = Mat4::from_translation(Vec3::new(0.4, 0.02, -1.6));
        let reticle = XrReticle::from_array(&hit.to_cols_array())
            .unwrap()
            .expect("hit pose");
        assert_eq!(
            reticle.model.transform_point3(Vec3::ZERO),
            Vec3::new(0.4, 0.02, -1.6)
        );
        let error = XrReticle::from_array(&[0.0; 15]).unwrap_err();
        assert!(error.contains("16"), "unexpected error: {error}");
    }

    #[test]
    fn reticle_rejects_nan_and_singular_matrices() {
        let mut values = Mat4::IDENTITY.to_cols_array();
        values[12] = f32::NAN;
        let error = XrReticle::from_array(&values).unwrap_err();
        assert!(error.contains("NaN"), "unexpected error: {error}");
        let error = XrReticle::from_array(&[0.0; 16]).unwrap_err();
        assert!(error.contains("singular"), "unexpected error: {error}");
    }

    #[test]
    fn reticle_overlays_sit_on_the_hit_pose() {
        let reticle = XrReticle {
            model: Mat4::from_translation(Vec3::new(-0.2, 0.0, -1.1)),
        };
        let [ring, dot] = reticle_overlays(&reticle);
        assert_eq!(ring.mesh, SceneMesh::Torus);
        assert_eq!(dot.mesh, SceneMesh::Sphere);
        for overlay in [ring, dot] {
            let centre = overlay.model.transform_point3(Vec3::ZERO);
            assert!((centre.x + 0.2).abs() < 1e-6);
            assert!((centre.z + 1.1).abs() < 1e-6);
            // The ring is lifted just above the surface.
            assert!(centre.y > 0.0 && centre.y < 0.05);
            assert!(overlay.emissive[2] > overlay.emissive[0]);
        }
        let ring_scale = ring.model.to_scale_rotation_translation().0;
        let dot_scale = dot.model.to_scale_rotation_translation().0;
        assert!(ring_scale.x > dot_scale.x * 10.0);
    }
}
