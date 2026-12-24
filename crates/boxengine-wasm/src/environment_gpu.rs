//! GPU half of the PMREM pipeline (P3-10).
//!
//! Given an [`EnvironmentSource`] (linear RGB equirectangular radiance), this
//! module bakes everything the scene shader needs to do image-based lighting:
//!
//! * `specular` — a cubemap with one GGX-prefiltered roughness step per mip
//!   (`SPECULAR_LEVELS` levels starting at `SPECULAR_BASE_SIZE`),
//! * `irradiance` — a small cosine-convolved cubemap for diffuse,
//! * `brdf` — the split-sum integration LUT,
//! * `source` — the original equirect, kept for the optional sky background.
//!
//! Rendering happens once at load time. Every pass is a fullscreen triangle
//! from `post_vs`; the fragment shaders live in `boxengine-shader` and were
//! transpiled from WGSL at build time, so this module never contains GLSL.
//!
//! **Fallback**: rendering to `RGBA16F` needs `EXT_color_buffer_float`. When
//! that is missing the same passes run into `RGBA8` targets — the environment
//! is then clipped to 1.0 (no HDR highlights) but IBL still works, which is
//! much better than dropping reflections on those devices.

use web_sys::{
    WebGl2RenderingContext as Gl, WebGlFramebuffer, WebGlProgram, WebGlTexture,
    WebGlUniformLocation, WebGlVertexArrayObject,
};

use crate::environment::{
    level_roughness, EnvironmentSource, BRDF_SIZE, IRRADIANCE_SIZE, SPECULAR_BASE_SIZE,
    SPECULAR_LEVELS,
};
use crate::webgl2::{link_program, uniform};

/// Texture rectangle rendered per pass, in pixels.
struct RenderTargetPass {
    face: i32,
    level: u32,
    size: u32,
    samples: i32,
}

/// Baked environment resources. Owned by [`crate::webgl2::WebGl2Renderer`].
pub(crate) struct Environment {
    /// The equirectangular source, `RGBA16F`, for the sky background.
    pub source: WebGlTexture,
    /// GGX-prefiltered radiance cubemap (one roughness per mip).
    pub specular: WebGlTexture,
    /// Cosine-convolved irradiance cubemap.
    pub irradiance: WebGlTexture,
    /// Split-sum BRDF LUT (`RGBA8`, 128×128).
    pub brdf: WebGlTexture,
    /// Fullscreen program that draws the equirect sky.
    pub background_program: WebGlProgram,
    pub u_background_equirect: Option<WebGlUniformLocation>,
    pub u_background_inv_view_proj: Option<WebGlUniformLocation>,
    pub u_background_intensity: Option<WebGlUniformLocation>,
    /// Empty VAO for the fullscreen triangle (`gl_VertexID` only).
    pub vao: WebGlVertexArrayObject,
    pub specular_levels: u32,
    pub specular_base_size: u32,
    pub irradiance_size: u32,
    pub brdf_size: u32,
    pub source_width: u32,
    pub source_height: u32,
    /// True when the cubemaps were baked into `RGBA16F` targets.
    pub hdr: bool,
}

impl Environment {
    /// Bake an environment from an equirectangular source.
    ///
    /// Tries `RGBA16F` first and silently retries with `RGBA8` when the
    /// framebuffer is incomplete (no `EXT_color_buffer_float`).
    pub fn create(gl: &Gl, source: &EnvironmentSource) -> Result<Self, String> {
        let hdr = gl
            .get_extension("EXT_color_buffer_float")
            .ok()
            .flatten()
            .is_some();

        if hdr {
            match Self::create_with_format(gl, source, true) {
                Ok(environment) => return Ok(environment),
                Err(error) => {
                    web_sys::console::warn_1(
                        &format!("environment: HDR bake failed ({error}); retrying in RGBA8").into(),
                    );
                }
            }
        }
        Self::create_with_format(gl, source, false)
    }

    fn create_with_format(
        gl: &Gl,
        source: &EnvironmentSource,
        hdr: bool,
    ) -> Result<Self, String> {
        let mut guard = Rollback::new(gl);

        // --- Fullscreen programs ------------------------------------------
        let vertex = boxengine_shader::post_vertex_source();
        let prefilter_program = link_program_guarded(
            gl,
            &mut guard,
            vertex,
            boxengine_shader::env_prefilter_fragment_source(),
        )?;
        let irradiance_program = link_program_guarded(
            gl,
            &mut guard,
            vertex,
            boxengine_shader::env_irradiance_fragment_source(),
        )?;
        let brdf_program = link_program_guarded(
            gl,
            &mut guard,
            vertex,
            boxengine_shader::env_brdf_fragment_source(),
        )?;
        let background_program = link_program_guarded(
            gl,
            &mut guard,
            vertex,
            boxengine_shader::env_background_fragment_source(),
        )?;

        let u_prefilter = PrefilterUniforms {
            equirect: uniform(gl, &prefilter_program, "u_equirect"),
            face: uniform(gl, &prefilter_program, "u_face"),
            roughness: uniform(gl, &prefilter_program, "u_roughness"),
            sample_count: uniform(gl, &prefilter_program, "u_sample_count"),
            source_size: uniform(gl, &prefilter_program, "u_source_size"),
            source_max_lod: uniform(gl, &prefilter_program, "u_source_max_lod"),
        };
        let u_irradiance = IrradianceUniforms {
            equirect: uniform(gl, &irradiance_program, "u_equirect"),
            face: uniform(gl, &irradiance_program, "u_face"),
            sample_count: uniform(gl, &irradiance_program, "u_sample_count"),
            source_max_lod: uniform(gl, &irradiance_program, "u_source_max_lod"),
        };
        let u_background_inv_view_proj =
            uniform(gl, &background_program, "u_inv_view_proj");
        let u_background_intensity = uniform(gl, &background_program, "u_intensity");
        let u_background_equirect = uniform(gl, &background_program, "u_equirect");

        // --- Source equirect ----------------------------------------------
        let source_texture = create_texture(gl, &mut guard)?;
        gl.bind_texture(Gl::TEXTURE_2D, Some(&source_texture));
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::REPEAT as i32);
        gl.tex_parameteri(
            Gl::TEXTURE_2D,
            Gl::TEXTURE_WRAP_T,
            Gl::CLAMP_TO_EDGE as i32,
        );
        gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);

        let half = source.to_half_float_rgba();
        let data = js_sys::Uint16Array::new_from_slice(&half);
        gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_array_buffer_view(
            Gl::TEXTURE_2D,
            0,
            Gl::RGBA16F as i32,
            source.width as i32,
            source.height as i32,
            0,
            Gl::RGBA,
            Gl::HALF_FLOAT,
            Some(&*data),
        )
        .map_err(|error| format!("environment source upload failed: {error:?}"))?;

        // Mipmaps let the prefilter pick a specular-lobe-sized footprint
        // instead of point-sampling a noisy equirect. Half-float mipmap
        // generation is core WebGL2, but a driver may still refuse it, so
        // the failure path clamps every lookup to level 0.
        let lod_levels = source.width.max(source.height).max(1);
        let max_lod = (lod_levels as f32).log2().floor().max(0.0);
        drain_errors(gl);
        gl.generate_mipmap(Gl::TEXTURE_2D);
        let mip_ok = gl.get_error() == Gl::NO_ERROR;
        if mip_ok {
            gl.tex_parameteri(
                Gl::TEXTURE_2D,
                Gl::TEXTURE_MIN_FILTER,
                Gl::LINEAR_MIPMAP_LINEAR as i32,
            );
        } else {
            gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
        }
        let source_max_lod = if mip_ok { max_lod } else { 0.0 };

        // --- Render targets ------------------------------------------------
        let format = if hdr {
            Gl::RGBA16F as u32
        } else {
            Gl::RGBA8 as u32
        };
        let specular = create_cube(gl, &mut guard, SPECULAR_BASE_SIZE, SPECULAR_LEVELS, format)?;
        let irradiance = create_cube(gl, &mut guard, IRRADIANCE_SIZE, 1, format)?;
        // The LUT is pure [0,1] data, so 8-bit is plenty on every device.
        let brdf = create_2d_target(gl, &mut guard, BRDF_SIZE, Gl::RGBA8 as u32)?;

        let fbo = gl
            .create_framebuffer()
            .ok_or_else(|| "create_framebuffer returned None".to_string())?;
        guard.framebuffers.push(fbo.clone());
        let vao = gl
            .create_vertex_array()
            .ok_or_else(|| "create_vertex_array returned None".to_string())?;
        guard.vaos.push(vao.clone());

        // Baking must not disturb the scene's depth/cull state.
        let depth_was_on = gl.is_enabled(Gl::DEPTH_TEST);
        let cull_was_on = gl.is_enabled(Gl::CULL_FACE);
        gl.disable(Gl::DEPTH_TEST);
        gl.disable(Gl::CULL_FACE);
        gl.disable(Gl::BLEND);
        gl.depth_mask(false);
        gl.bind_vertex_array(Some(&vao));
        gl.active_texture(Gl::TEXTURE3);
        gl.bind_texture(Gl::TEXTURE_2D, Some(&source_texture));
        gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(&fbo));

        // --- Specular cube: every face, every roughness level --------------
        gl.use_program(Some(&prefilter_program));
        if let Some(loc) = &u_prefilter.equirect {
            gl.uniform1i(Some(loc), 3);
        }
        if let Some(loc) = &u_prefilter.source_size {
            gl.uniform2f(Some(loc), source.width as f32, source.height as f32);
        }
        if let Some(loc) = &u_prefilter.source_max_lod {
            gl.uniform1f(Some(loc), source_max_lod);
        }
        for level in 0..SPECULAR_LEVELS {
            let size = crate::environment::specular_size(SPECULAR_BASE_SIZE, level);
            let pass = RenderTargetPass {
                face: 0,
                level,
                size,
                samples: specular_samples(level),
            };
            render_cube_level(
                gl,
                &fbo,
                &specular,
                &prefilter_program,
                &u_prefilter.face,
                &u_prefilter.roughness,
                &u_prefilter.sample_count,
                &pass,
                level_roughness(level, SPECULAR_LEVELS),
            )?;
        }

        // --- Diffuse irradiance cube ---------------------------------------
        gl.use_program(Some(&irradiance_program));
        if let Some(loc) = &u_irradiance.equirect {
            gl.uniform1i(Some(loc), 3);
        }
        if let Some(loc) = &u_irradiance.source_max_lod {
            gl.uniform1f(Some(loc), source_max_lod);
        }
        let pass = RenderTargetPass {
            face: 0,
            level: 0,
            size: IRRADIANCE_SIZE,
            samples: 64,
        };
        render_cube_level(
            gl,
            &fbo,
            &irradiance,
            &irradiance_program,
            &u_irradiance.face,
            &None,
            &u_irradiance.sample_count,
            &pass,
            0.0,
        )?;

        // --- BRDF LUT ------------------------------------------------------
        gl.use_program(Some(&brdf_program));
        gl.viewport(0, 0, BRDF_SIZE as i32, BRDF_SIZE as i32);
        gl.framebuffer_texture_2d(
            Gl::FRAMEBUFFER,
            Gl::COLOR_ATTACHMENT0,
            Gl::TEXTURE_2D,
            Some(&brdf),
            0,
        );
        ensure_complete(gl, "BRDF LUT")?;
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);

        // --- Restore state --------------------------------------------------
        gl.bind_framebuffer(Gl::FRAMEBUFFER, None);
        gl.bind_vertex_array(None);
        gl.bind_texture(Gl::TEXTURE_2D, None);
        gl.bind_texture(Gl::TEXTURE_CUBE_MAP, None);
        gl.active_texture(Gl::TEXTURE0);
        gl.depth_mask(true);
        if depth_was_on {
            gl.enable(Gl::DEPTH_TEST);
        }
        if cull_was_on {
            gl.enable(Gl::CULL_FACE);
        }
        gl.use_program(None);

        // The three bake programs and the temporary FBO are one-shot. Only
        // the sky program and the empty VAO survive inside `Environment`;
        // deleting the rest here keeps `renderer_info()` honest and stops
        // three programs leaking per baked environment.
        gl.delete_program(Some(&prefilter_program));
        gl.delete_program(Some(&irradiance_program));
        gl.delete_program(Some(&brdf_program));
        gl.delete_framebuffer(Some(&fbo));

        // The background program samples the equirect source on unit 3.
        guard.disarm();
        Ok(Environment {
            source: source_texture,
            specular,
            irradiance,
            brdf,
            background_program,
            u_background_equirect,
            u_background_inv_view_proj,
            u_background_intensity,
            vao,
            specular_levels: SPECULAR_LEVELS,
            specular_base_size: SPECULAR_BASE_SIZE,
            irradiance_size: IRRADIANCE_SIZE,
            brdf_size: BRDF_SIZE,
            source_width: source.width,
            source_height: source.height,
            hdr,
        })
    }

    /// Delete every GL object the environment owns.
    pub fn dispose(self, gl: &Gl) {
        gl.delete_program(Some(&self.background_program));
        gl.delete_vertex_array(Some(&self.vao));
        gl.delete_texture(Some(&self.source));
        gl.delete_texture(Some(&self.specular));
        gl.delete_texture(Some(&self.irradiance));
        gl.delete_texture(Some(&self.brdf));
    }
}

/// Uniform locations for the prefilter program.
struct PrefilterUniforms {
    equirect: Option<WebGlUniformLocation>,
    face: Option<WebGlUniformLocation>,
    roughness: Option<WebGlUniformLocation>,
    sample_count: Option<WebGlUniformLocation>,
    source_size: Option<WebGlUniformLocation>,
    source_max_lod: Option<WebGlUniformLocation>,
}

struct IrradianceUniforms {
    equirect: Option<WebGlUniformLocation>,
    face: Option<WebGlUniformLocation>,
    sample_count: Option<WebGlUniformLocation>,
    source_max_lod: Option<WebGlUniformLocation>,
}

/// Sample budget per specular level: level 0 is a straight copy (the shader
/// short-circuits), the rest ramp up as the lobe widens.
fn specular_samples(level: u32) -> i32 {
    if level == 0 {
        1
    } else {
        32 + level as i32 * 16
    }
}

#[allow(clippy::too_many_arguments)]
fn render_cube_level(
    gl: &Gl,
    fbo: &WebGlFramebuffer,
    texture: &WebGlTexture,
    program: &WebGlProgram,
    u_face: &Option<WebGlUniformLocation>,
    u_roughness: &Option<WebGlUniformLocation>,
    u_sample_count: &Option<WebGlUniformLocation>,
    pass: &RenderTargetPass,
    roughness: f32,
) -> Result<(), String> {
    gl.use_program(Some(program));
    gl.viewport(0, 0, pass.size as i32, pass.size as i32);
    if let Some(loc) = u_face {
        gl.uniform1i(Some(loc), pass.face);
    }
    if let Some(loc) = u_roughness {
        gl.uniform1f(Some(loc), roughness);
    }
    if let Some(loc) = u_sample_count {
        gl.uniform1i(Some(loc), pass.samples);
    }

    for face in 0..6i32 {
        gl.framebuffer_texture_2d(
            Gl::FRAMEBUFFER,
            Gl::COLOR_ATTACHMENT0,
            (Gl::TEXTURE_CUBE_MAP_POSITIVE_X + face as u32) as u32,
            Some(texture),
            pass.level as i32,
        );
        gl.clear_color(0.0, 0.0, 0.0, 1.0);
        gl.clear(Gl::COLOR_BUFFER_BIT);
        if let Some(loc) = u_face {
            gl.uniform1i(Some(loc), face);
        }
        ensure_complete(gl, "environment cube")?;
        gl.draw_arrays(Gl::TRIANGLES, 0, 3);
    }
    gl.bind_framebuffer(Gl::FRAMEBUFFER, Some(fbo));
    Ok(())
}

fn create_texture(gl: &Gl, guard: &mut Rollback) -> Result<WebGlTexture, String> {
    let texture = gl
        .create_texture()
        .ok_or_else(|| "create_texture returned None".to_string())?;
    guard.textures.push(texture.clone());
    Ok(texture)
}

fn create_cube(
    gl: &Gl,
    guard: &mut Rollback,
    size: u32,
    levels: u32,
    format: u32,
) -> Result<WebGlTexture, String> {
    let texture = create_texture(gl, guard)?;
    gl.bind_texture(Gl::TEXTURE_CUBE_MAP, Some(&texture));
    gl.tex_parameteri(
        Gl::TEXTURE_CUBE_MAP,
        Gl::TEXTURE_MIN_FILTER,
        if levels > 1 {
            Gl::LINEAR_MIPMAP_LINEAR as i32
        } else {
            Gl::LINEAR as i32
        },
    );
    gl.tex_parameteri(Gl::TEXTURE_CUBE_MAP, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
    for axis in [Gl::TEXTURE_WRAP_S, Gl::TEXTURE_WRAP_T, Gl::TEXTURE_WRAP_R] {
        gl.tex_parameteri(Gl::TEXTURE_CUBE_MAP, axis, Gl::CLAMP_TO_EDGE as i32);
    }
    gl.tex_storage_2d(Gl::TEXTURE_CUBE_MAP, levels as i32, format, size as i32, size as i32);
    Ok(texture)
}

fn create_2d_target(
    gl: &Gl,
    guard: &mut Rollback,
    size: u32,
    format: u32,
) -> Result<WebGlTexture, String> {
    let texture = create_texture(gl, guard)?;
    gl.bind_texture(Gl::TEXTURE_2D, Some(&texture));
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MIN_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_MAG_FILTER, Gl::LINEAR as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_S, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_parameteri(Gl::TEXTURE_2D, Gl::TEXTURE_WRAP_T, Gl::CLAMP_TO_EDGE as i32);
    gl.tex_storage_2d(Gl::TEXTURE_2D, 1, format, size as i32, size as i32);
    Ok(texture)
}

fn ensure_complete(gl: &Gl, what: &str) -> Result<(), String> {
    let status = gl.check_framebuffer_status(Gl::FRAMEBUFFER);
    if status != Gl::FRAMEBUFFER_COMPLETE {
        return Err(format!(
            "{what}: framebuffer incomplete (0x{status:04x})"
        ));
    }
    Ok(())
}

fn link_program_guarded(
    gl: &Gl,
    guard: &mut Rollback,
    vertex: &str,
    fragment: &str,
) -> Result<WebGlProgram, String> {
    let program = link_program(gl, vertex, fragment)?;
    guard.programs.push(program.clone());
    Ok(program)
}

fn drain_errors(gl: &Gl) {
    // Bounded so a lost context cannot trap us in a loop.
    for _ in 0..8 {
        if gl.get_error() == Gl::NO_ERROR {
            break;
        }
    }
}

/// Deletes every handle created so far unless the bake succeeds.
struct Rollback<'a> {
    gl: &'a Gl,
    programs: Vec<WebGlProgram>,
    textures: Vec<WebGlTexture>,
    framebuffers: Vec<WebGlFramebuffer>,
    vaos: Vec<WebGlVertexArrayObject>,
}

impl<'a> Rollback<'a> {
    fn new(gl: &'a Gl) -> Self {
        Self {
            gl,
            programs: Vec::new(),
            textures: Vec::new(),
            framebuffers: Vec::new(),
            vaos: Vec::new(),
        }
    }

    fn disarm(&mut self) {
        self.programs.clear();
        self.textures.clear();
        self.framebuffers.clear();
        self.vaos.clear();
    }
}

impl Drop for Rollback<'_> {
    fn drop(&mut self) {
        for program in &self.programs {
            self.gl.delete_program(Some(program));
        }
        for texture in &self.textures {
            self.gl.delete_texture(Some(texture));
        }
        for framebuffer in &self.framebuffers {
            self.gl.delete_framebuffer(Some(framebuffer));
        }
        for vao in &self.vaos {
            self.gl.delete_vertex_array(Some(vao));
        }
    }
}

/// Re-exported for diagnostics/tests.
#[allow(dead_code)]
pub(crate) fn hdr_targets_supported(gl: &Gl) -> bool {
    gl.get_extension("EXT_color_buffer_float")
        .ok()
        .flatten()
        .is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn specular_sample_budget_starts_at_one_and_grows() {
        assert_eq!(specular_samples(0), 1);
        for level in 1..SPECULAR_LEVELS {
            assert!(specular_samples(level) > specular_samples(level - 1));
        }
        assert!(specular_samples(SPECULAR_LEVELS - 1) <= 128);
    }
}
