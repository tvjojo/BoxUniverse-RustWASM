//! Build-time WGSL → GLSL ES 3.00 transpilation (P1-D9).
//!
//! Every `.wgsl` file under `src/wgsl/` is the source of truth for one shader
//! stage. Variants are materialised by substituting `{{PLACEHOLDER}}` tokens,
//! so the preprocessor never has to run on the generated GLSL.
//!
//! Generated files land in `OUT_DIR` and are embedded by `include_str!`, which
//! means **naga is a build dependency only** — none of it reaches the WASM
//! binary.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("manifest dir"));
    let wgsl_dir = manifest_dir.join("src").join("wgsl");
    let out_dir = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));

    println!("cargo:rerun-if-changed={}", wgsl_dir.display());

    // Every variant always carries the shadow sampling block; the renderer
    // gates it with `u_dir_shadow_enabled` / `u_light_shadow` at runtime.
    // Keeping a separate shadow-free copy duplicated the ~9.7 KB shadow block
    // 16 times (~131 KB of WASM) to save one uniform branch per light.
    let shades = ["basic", "lambert", "phong", "standard"];
    for shade in shades {
        // Emissive is runtime-gated by `u_emissive` (zero for normal
        // materials), so one source serves both ProgramKey emissive flags.
        // This halves the embedded scene shader library without changing
        // pixels or the program cache keys.
        for emissive in [0u32] {
            for texture in [0u32, 1] {
                // PBR map slots (normal/metallicRoughness/occlusion/emissive)
                // are only compiled into the Standard+textured variants. glTF
                // materials always use Standard; keeping the map block out of
                // Basic/Lambert/Phong avoids duplicating ~15 KB of generated
                // GLSL six times and keeps the core WASM under budget.
                let material_maps = shade == "standard" && texture == 1;
                let replacements = [
                    ("{{SHADE_ID}}", shade_id(shade).to_string()),
                    ("{{USE_EMISSIVE}}", "1".to_string()),
                    ("{{SHADOW_UNIFORMS}}", SHADOW_UNIFORMS.to_string()),
                    ("{{SHADOW_FN}}", SHADOW_FN.to_string()),
                    ("{{SHADOW_APPLY}}", SHADOW_APPLY.to_string()),
                    (
                        "{{TEXTURE_UNIFORMS}}",
                        if texture == 1 {
                            TEXTURE_UNIFORMS.to_string()
                        } else {
                            String::new()
                        },
                    ),
                    (
                        "{{MATERIAL_MAP_UNIFORMS}}",
                        if material_maps {
                            MATERIAL_MAP_UNIFORMS.to_string()
                        } else {
                            String::new()
                        },
                    ),
                    (
                        "{{TEXTURE_ALBEDO}}",
                        if texture == 1 {
                            if material_maps {
                                TEXTURE_ALBEDO.to_string()
                            } else {
                                TEXTURE_ALBEDO_BASE.to_string()
                            }
                        } else {
                            String::new()
                        },
                    ),
                    (
                        "{{MATERIAL_MAP_FN}}",
                        if material_maps {
                            MATERIAL_MAP_FN.to_string()
                        } else {
                            String::new()
                        },
                    ),
                    (
                        "{{MATERIAL_NORMAL}}",
                        if material_maps {
                            MATERIAL_NORMAL.to_string()
                        } else {
                            String::new()
                        },
                    ),
                    (
                        "{{MATERIAL_ALPHA}}",
                        if material_maps {
                            MATERIAL_ALPHA.to_string()
                        } else {
                            String::new()
                        },
                    ),
                    (
                        "{{EMISSIVE_TEXTURE}}",
                        if material_maps {
                            EMISSIVE_TEXTURE.to_string()
                        } else {
                            String::new()
                        },
                    ),
                    (
                        "{{MATERIAL_MR}}",
                        if material_maps {
                            MATERIAL_MR.to_string()
                        } else {
                            String::new()
                        },
                    ),
                    (
                        "{{MATERIAL_AO}}",
                        if material_maps {
                            MATERIAL_AO.to_string()
                        } else {
                            String::new()
                        },
                    ),
                    // P3-10: image-based lighting is injected from the shade
                    // model, not from a new variant flag. Basic/unlit has no
                    // lighting at all, so it gets no uniforms and no code —
                    // which also keeps samplerCube out of its program.
                    (
                        "{{ENV_UNIFORMS}}",
                        if shade == "basic" {
                            String::new()
                        } else {
                            ENV_UNIFORMS.to_string()
                        },
                    ),
                    (
                        "{{ENV_APPLY}}",
                        if shade == "basic" {
                            String::new()
                        } else if shade == "standard" {
                            ENV_APPLY_STANDARD.to_string()
                        } else {
                            ENV_APPLY_DIFFUSE.to_string()
                        },
                    ),
                ];
                emit(
                    &wgsl_dir,
                    &out_dir,
                    "scene_fs",
                    &format!("{shade}_e{emissive}_s1_t{texture}"),
                    &replacements,
                );
            }
        }
    }

    // The post pass varies on tone mapping and output colour space.
    for tone in ["none", "reinhard", "aces"] {
        for space in ["linear", "srgb"] {
            let replacements = [
                ("{{TONE_MAP_BODY}}", tone_body(tone).to_string()),
                ("{{OUTPUT_SRGB_BODY}}", space_body(space).to_string()),
            ];
            emit(
                &wgsl_dir,
                &out_dir,
                "post_fs",
                &format!("{tone}_{space}"),
                &replacements,
            );
        }
    }

    // Stage shaders with no variants are copied through unchanged.
    for name in [
        "scene_vs",
        "scene_vs_instanced",
        "shadow_vs",
        "shadow_vs_instanced",
        "shadow_fs",
        "post_vs",
        // P3-10: environment prefilter / irradiance / BRDF LUT / sky.
        "env_prefilter_fs",
        "env_irradiance_fs",
        "env_brdf_fs",
        "env_background_fs",
        // P3-14 + V1014/V966 adaptation: SSAO, HDAO and their bilateral blur.
        "ssao_fs",
        "hdao_fs",
        "ssao_blur_fs",
        // Display-space color grading / LUT / chromatic / grain filter.
        "filter_fs",
        // P3-15: bloom bright-pass and separable blur.
        "bloom_extract_fs",
        "bloom_blur_fs",
        // P3-16: final display-space anti-aliasing.
        "fxaa_fs",
        // P3-17: GPU particle simulation and instanced quads.
        "particle_sim_fs",
        "particle_vs",
        "particle_fs",
    ] {
        emit(&wgsl_dir, &out_dir, name, "", &[]);
    }

    write_dispatch(&out_dir);
}

/// Uniform bindings per stage, mapping naga's `_group_0_binding_N_<stage>`
/// back to the names the renderer looks up.
///
/// naga wraps every WGSL `var<uniform>` in a GLSL uniform block with a
/// generated name; the renderer uses `getUniformLocation`, so the block has to
/// be flattened and the members renamed. Two entries are deliberately absent:
/// samplers are not block members, and naga drops `u_sampler` /
/// `shadow_sampler` because it folds them into the combined `sampler2D`.
const SCENE_VS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_model"),
    (1, "u_view"),
    (2, "u_proj"),
    (3, "u_normal_matrix"),
    (4, "u_uv_transform"),
    (5, "u_uv_rotation"),
];

const SCENE_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_base_color"),
    (1, "u_view_pos"),
    (2, "u_ambient"),
    (3, "u_material"),
    (4, "u_light_count"),
    (5, "u_light_type"),
    (6, "u_light_pos"),
    (7, "u_light_dir"),
    (8, "u_light_color"),
    (9, "u_light_param"),
    (10, "u_hemi_sky"),
    (11, "u_hemi_ground"),
    (12, "u_hemi_intensity"),
    // P2-B2: emissive variants tint the self-lit term independently of albedo.
    (31, "u_emissive"),
    // P3-13: the directional map is a 2×2 cascade atlas; each cascade has
    // its own view-projection and view-space split distance.
    (14, "u_shadow_map"),
    (25, "u_cascade_matrices"),
    (26, "u_cascade_splits"),
    (27, "u_cascade_count"),
    (28, "u_cascade_grid"),
    (29, "u_cascade_forward"),
    (30, "u_cascade_blend"),
    // P3-12: punctual shadows live in one depth atlas so spot and point
    // lights reuse the same sampler type and the 2D depth-fetch patch.
    (18, "u_shadow_atlas"),
    (20, "u_light_shadow"),
    (21, "u_point_shadow_matrix"),
    (22, "u_spot_shadow_matrix"),
    (23, "u_dir_shadow_enabled"),
    (24, "u_shadow_atlas_grid"),
    // P2-A2: `u_base_color_texture` + its sampler are folded into one binding.
    // Combined `sampler2D` produced by naga from the texture + sampler pair;
    // the sampler binding (17) itself never appears in the output.
    (16, "u_base_color_texture"),
    // glTF material map slots (metallicRoughness / normal / occlusion / emissive),
    // with per-map UV set selection and KHR_texture_transform tables.
    (43, "u_metallic_roughness_texture"),
    (45, "u_normal_texture"),
    (47, "u_occlusion_texture"),
    (49, "u_emissive_texture"),
    (51, "u_map_flags"),
    (52, "u_map_uv_mask"),
    (53, "u_map_uv_a"),
    (54, "u_map_uv_b"),
    (55, "u_normal_scale"),
    (56, "u_occlusion_strength"),
    (57, "u_tangent_ready"),
    // Compat PBR maps: separate roughness / metalness / alpha textures.
    (58, "u_roughness_texture"),
    (60, "u_metalness_texture"),
    (62, "u_alpha_texture"),
    (64, "u_extra_map_flags"),
    // P3-1: 1 when the program draws GPU instances (runtime, not a variant).
    (32, "u_instanced"),
    // Alpha test / cutout threshold (runtime, not a variant).
    (42, "u_alpha_cutoff"),
    // P3-10: IBL. Binding 33-38 are the environment textures/uniforms; all
    // are opt-in at runtime behind `u_env_enabled`, so an environment-less
    // frame pays only the branch. The enum values are packed by
    // `build_scene_program` into the scene program.
    (33, "u_env_irradiance"),
    (35, "u_env_specular"),
    (37, "u_env_brdf"),
    (39, "u_env_enabled"),
    (40, "u_env_intensity"),
    (41, "u_env_specular_lods"),
];

/// Environment passes (P3-10). Every one of these folds the equirect texture
/// + sampler pair into a combined `sampler2D` named after binding 0.
const ENV_PREFILTER_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_equirect"),
    (2, "u_face"),
    (3, "u_roughness"),
    (4, "u_sample_count"),
    (5, "u_source_size"),
    (6, "u_source_max_lod"),
];

const ENV_IRRADIANCE_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_equirect"),
    (2, "u_face"),
    (3, "u_sample_count"),
    (4, "u_source_max_lod"),
];

const ENV_BRDF_FS_BINDINGS: &[(u32, &str)] = &[];

const ENV_BACKGROUND_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_equirect"),
    (2, "u_inv_view_proj"),
    (3, "u_intensity"),
];

const SHADOW_VS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_model"),
    (1, "u_light_view_proj"),
    (2, "u_uv_transform"),
    (3, "u_uv_rotation"),
];

/// Shadow fragment: base-colour texture + cutout threshold and material alpha.
/// Naga folds the texture/sampler pair into binding 0; binding 2 is the scalar
/// cutoff and binding 3 the material opacity multiplier.
const SHADOW_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_base_color_texture"),
    (2, "u_alpha_cutoff"),
    (3, "u_material_alpha"),
];

const POST_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_source"),
    (2, "u_exposure"),
    // P3-14: blurred SSAO; the sampler at binding 4 folds into `u_ao`.
    (3, "u_ao"),
    (5, "u_ao_strength"),
    // P3-15: bloom, scene depth and the DOF/outline/vignette parameters.
    (6, "u_bloom"),
    (8, "u_bloom_intensity"),
    (9, "u_depth"),
    (11, "u_dof"),
    (12, "u_dof_depth"),
    (13, "u_outline"),
    (14, "u_vignette"),
    (15, "u_resolution"),
];

const BLOOM_EXTRACT_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_source"),
    (2, "u_threshold"),
    (3, "u_source_texel"),
];

const BLOOM_BLUR_FS_BINDINGS: &[(u32, &str)] = &[(0, "u_source"), (2, "u_blur")];

const FXAA_FS_BINDINGS: &[(u32, &str)] = &[(0, "u_source"), (2, "u_inv_resolution")];

const PARTICLE_SIM_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_position"),
    (1, "u_velocity"),
    (2, "u_dt"),
    (3, "u_emitter"),
    (4, "u_physics"),
    (5, "u_time"),
];

const PARTICLE_VS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_position"),
    (1, "u_velocity"),
    (2, "u_view_proj"),
    (3, "u_camera_right"),
    (4, "u_camera_up"),
    (5, "u_render"),
];

/// SSAO (P3-14). The depth texture is sampled through a regular `sampler2D`
/// (depth textures are readable as `vec4` in WebGL2), so no depth-fetch patch
/// is needed.
const SSAO_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_depth"),
    (2, "u_inv_proj"),
    (3, "u_proj"),
    (4, "u_resolution"),
    (5, "u_radius"),
    (6, "u_bias"),
    (7, "u_power"),
];

const HDAO_FS_BINDINGS: &[(u32, &str)] = SSAO_FS_BINDINGS;

const SSAO_BLUR_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_ao"),
    (2, "u_texel"),
    (3, "u_depth"),
    (5, "u_depth_range"),
];

const FILTER_FS_BINDINGS: &[(u32, &str)] = &[
    (0, "u_source"),
    (2, "u_grading_a"),
    (3, "u_grading_b"),
    (4, "u_lut_params"),
    (5, "u_lut"),
];

fn bindings_for(stage: &str) -> &'static [(u32, &'static str)] {
    match stage {
        "scene_vs" | "scene_vs_instanced" => SCENE_VS_BINDINGS,
        "scene_fs" => SCENE_FS_BINDINGS,
        "shadow_vs" | "shadow_vs_instanced" => SHADOW_VS_BINDINGS,
        "shadow_fs" => SHADOW_FS_BINDINGS,
        "post_fs" => POST_FS_BINDINGS,
        "env_prefilter_fs" => ENV_PREFILTER_FS_BINDINGS,
        "env_irradiance_fs" => ENV_IRRADIANCE_FS_BINDINGS,
        "env_brdf_fs" => ENV_BRDF_FS_BINDINGS,
        "env_background_fs" => ENV_BACKGROUND_FS_BINDINGS,
        "ssao_fs" => SSAO_FS_BINDINGS,
        "hdao_fs" => HDAO_FS_BINDINGS,
        "ssao_blur_fs" => SSAO_BLUR_FS_BINDINGS,
        "filter_fs" => FILTER_FS_BINDINGS,
        "bloom_extract_fs" => BLOOM_EXTRACT_FS_BINDINGS,
        "bloom_blur_fs" => BLOOM_BLUR_FS_BINDINGS,
        "fxaa_fs" => FXAA_FS_BINDINGS,
        "particle_sim_fs" => PARTICLE_SIM_FS_BINDINGS,
        "particle_vs" => PARTICLE_VS_BINDINGS,
        _ => &[],
    }
}

/// Rewrite naga's GLSL into something the WebGL renderer can consume.
///
/// Three transforms, each asserted afterwards:
///
/// 1. **Flatten uniform blocks** — `uniform T { T mangled; };` becomes
///    `uniform T canonical;`, and every reference is renamed. Without this
///    `getUniformLocation("u_model")` returns null.
/// 2. **Depth sampler** — naga declares `sampler2DShadow` but emits the
///    `texture(s, vec2)` form, which only type-checks as `sampler2D`.
/// 3. **Depth fetch** — `texture(sampler2D, vec2)` returns `vec4`, so the
///    `.x` component (the depth) has to be selected explicitly.
fn deblock(source: &str, stage: &str) -> String {
    let bindings = bindings_for(stage);
    // `scene_vs_instanced` contains "_vs" but does not end with it.
    let suffix = if stage.contains("_vs") { "vs" } else { "fs" };

    let mut flattened = String::with_capacity(source.len());
    for line in source.lines() {
        let trimmed = line.trim();

        // 1. Uniform block declaration -> plain uniform.
        if trimmed.starts_with("uniform ") && trimmed.contains(" { ") && trimmed.ends_with(" };") {
            let open = trimmed.find(" { ").expect("checked above");
            let close = trimmed.rfind(" };").expect("checked above");
            let declaration = trimmed[open + 3..close].trim();
            // `mat4x4 u_model;` or `ivec4 u_light_type[8];`
            if let Some(space) = declaration.find(' ') {
                let (kind, rest) = declaration.split_at(space);
                let rest = rest.trim().trim_end_matches(';').trim();
                flattened.push_str("uniform ");
                flattened.push_str(kind);
                flattened.push(' ');
                flattened.push_str(rest);
                flattened.push_str(";\n");
                continue;
            }
        }
        flattened.push_str(line);
        flattened.push('\n');
    }

    // Rename every generated identifier to its canonical name.
    let mut renamed = flattened;
    for (binding, canonical) in bindings {
        let generated = format!("_group_0_binding_{binding}_{suffix}");
        renamed = renamed.replace(&generated, canonical);
    }

    // 2 + 3. Depth sampler fixes.
    let renamed = renamed.replace("sampler2DShadow", "sampler2D");
    let renamed = patch_depth_fetch(&renamed);

    assert!(
        !renamed.contains("_group_"),
        "{stage}: generated identifiers remain after renaming — the binding \
         table is missing an entry:\n{renamed}"
    );
    assert!(
        !renamed.contains("sampler2DShadow"),
        "{stage}: depth sampler was not rewritten"
    );
    renamed
}

/// Add the missing `.x` to every depth-texture fetch.
///
/// naga's depth-texture path declares the result as `f32` (WGSL semantics)
/// but emits the vec4-returning `texture(sampler2D, ...)` call, so the GLSL
/// does not type-check without selecting the component. Both the directional
/// map and the P3-12 punctual atlas need the same rewrite.
fn patch_depth_fetch(source: &str) -> String {
    let mut output = source.to_string();
    for texture in ["u_shadow_map", "u_shadow_atlas"] {
        output = patch_single_depth_fetch(&output, texture);
    }
    output
}

fn patch_single_depth_fetch(source: &str, texture: &str) -> String {
    let needle = format!("texture({texture}, vec2(");
    let mut output = String::with_capacity(source.len());
    let mut rest = source;

    while let Some(start) = rest.find(&needle) {
        let inner_start = start + needle.len();
        let bytes = rest.as_bytes();

        // Walk to the paren that closes `vec2(`.
        let mut depth = 1usize;
        let mut index = inner_start;
        while index < bytes.len() && depth > 0 {
            match bytes[index] {
                b'(' => depth += 1,
                b')' => depth -= 1,
                _ => {}
            }
            index += 1;
        }
        // `index` now sits just past the `)` that closed `vec2(`; the next
        // character must be `)` closing `texture(`.
        assert_eq!(
            bytes.get(index),
            Some(&b')'),
            "expected texture() to close right after vec2()"
        );
        let call_end = index + 1;

        output.push_str(&rest[..call_end]);
        output.push_str(".x");
        rest = &rest[call_end..];
    }
    output.push_str(rest);
    output
}

/// Generate the `include_str!` dispatch table.
///
/// `concat!` only accepts literals, so the shade/tone match arms cannot be
/// written by hand in `lib.rs` without repeating all 16 + 6 combinations.
/// Generating them keeps the two lists from drifting apart.
fn write_dispatch(out_dir: &Path) {
    let mut scene = String::from(
        "// @generated by build.rs — do not edit.\n\
         /// Scene pass fragment shader for one material variant.\n\
         ///\n\
         /// `shadow` is accepted for API compatibility but no longer selects a\n\
         /// source: every variant carries the shadow block and the renderer gates\n\
         /// it with runtime uniforms, which removed 16 duplicate programs.\n\
         pub fn scene_fragment_source(shade_id: u32, emissive: bool, _shadow: bool, textured: bool) -> &'static str {\n\
         \x20   match (shade_id, emissive, textured) {\n",
    );
    for (shade_id, shade) in ["basic", "lambert", "phong", "standard"].iter().enumerate() {
        for emissive in [false, true] {
            for textured in [false, true] {
                let _ = writeln!(
                    scene,
                    "        ({shade_id}, {emissive}, {textured}) => include_str!(concat!(env!(\"OUT_DIR\"), \
                     \"/scene_fs_{shade}_e0_s1_t{t}.glsl\")),",
                    t = textured as u8,
                );
            }
        }
    }
    scene.push_str(
        "        // Out-of-range shade ids fall back to plain Standard.\n\
         \x20   _ => include_str!(concat!(env!(\"OUT_DIR\"), \"/scene_fs_standard_e0_s1_t0.glsl\")),\n\
         \x20   }\n}\n\n",
    );

    scene.push_str(
        "// @generated by build.rs — do not edit.\n\
         /// Post pass fragment shader for one variant.\n\
         pub fn post_fragment_source(tone_map_id: u32, srgb: bool) -> &'static str {\n\
         \x20   match (tone_map_id, srgb) {\n",
    );
    for (tone_id, tone) in ["none", "reinhard", "aces"].iter().enumerate() {
        for srgb in [false, true] {
            let _ = writeln!(
                scene,
                "        ({tone_id}, {srgb}) => include_str!(concat!(env!(\"OUT_DIR\"), \
                 \"/post_fs_{tone}_{space}.glsl\")),",
                space = if srgb { "srgb" } else { "linear" },
            );
        }
    }
    scene.push_str(
        "        _ => include_str!(concat!(env!(\"OUT_DIR\"), \"/post_fs_aces_srgb.glsl\")),\n\
         \x20   }\n}\n",
    );

    let destination = out_dir.join("variants.rs");
    fs::write(&destination, scene)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", destination.display()));
}

/// Depth-map uniforms, injected into every scene variant.
///
/// The directional map (13-15) and the punctual atlas (18-24) coexist so a
/// scene with a sun plus a lamp samples both from one program variant.
const SHADOW_UNIFORMS: &str = r#"
@group(0) @binding(14) var u_shadow_map : texture_depth_2d;
@group(0) @binding(15) var shadow_sampler : sampler;
// P3-13: four cascades packed into a 2×2 depth atlas.
@group(0) @binding(25) var<uniform> u_cascade_matrices : array<mat4x4<f32>, 4>;
@group(0) @binding(26) var<uniform> u_cascade_splits : vec4<f32>;
@group(0) @binding(27) var<uniform> u_cascade_count : i32;
@group(0) @binding(28) var<uniform> u_cascade_grid : vec4<f32>;
@group(0) @binding(29) var<uniform> u_cascade_forward : vec4<f32>;
@group(0) @binding(30) var<uniform> u_cascade_blend : f32;
// P3-12: spot/point shadows share one 2D depth atlas. Tile 6 is the spot
// map; tiles 0-5 are the six point-light cube faces (+X,-X,+Y,-Y,+Z,-Z).
@group(0) @binding(18) var u_shadow_atlas : texture_depth_2d;
@group(0) @binding(19) var shadow_atlas_sampler : sampler;
// Per selected light slot: x = mode (0 none, 1 spot, 2 point), y = tile.
@group(0) @binding(20) var<uniform> u_light_shadow : array<vec4<i32>, 8>;
@group(0) @binding(21) var<uniform> u_point_shadow_matrix : array<mat4x4<f32>, 6>;
@group(0) @binding(22) var<uniform> u_spot_shadow_matrix : mat4x4<f32>;
@group(0) @binding(23) var<uniform> u_dir_shadow_enabled : i32;
@group(0) @binding(24) var<uniform> u_shadow_atlas_grid : vec4<f32>;
"#;

/// Shadow helpers, injected into every scene variant.
const SHADOW_FN: &str = r#"

// Atlas-relative UV: `uv` is [0,1] inside one tile.
fn shadow_atlas_uv(tile : i32, uv : vec2<f32>) -> vec2<f32> {
    let grid = u_shadow_atlas_grid.xy;
    let cell = vec2<f32>(f32(tile % i32(grid.x)), f32(tile / i32(grid.x)));
    return (cell + uv) / grid;
}

// 3x3 PCF inside one atlas tile. Taps are clamped to the tile so neighbouring
// faces/tiles cannot bleed into the result.
fn shadow_atlas_pcf(tile : i32, uv : vec2<f32>, depth : f32, bias : f32) -> f32 {
    let grid = u_shadow_atlas_grid.xy;
    let dims = vec2<f32>(textureDimensions(u_shadow_atlas));
    let tile_px = dims / grid;
    let texel = vec2<f32>(1.0) / tile_px;
    let lo = texel * 0.5;
    let hi = vec2<f32>(1.0) - lo;
    let base = clamp(uv, lo, hi);
    var lit = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let tap = clamp(base + vec2<f32>(f32(x), f32(y)) * texel, lo, hi);
            let closest = textureSample(
                u_shadow_atlas,
                shadow_atlas_sampler,
                shadow_atlas_uv(tile, tap),
            );
            if (depth - bias <= closest) {
                lit = lit + 1.0;
            }
        }
    }
    return lit / 9.0;
}

// Sample one cascade's depth map with 3x3 PCF.
fn cascade_factor_at(
    cascade : i32,
    n : vec3<f32>,
    to_light : vec3<f32>,
    world : vec3<f32>,
) -> f32 {
    let clip = u_cascade_matrices[cascade] * vec4<f32>(world, 1.0);
    let proj = clip.xyz / max(clip.w, 1e-6);
    let uv = proj.xy * 0.5 + 0.5;
    let depth = proj.z * 0.5 + 0.5;
    if (proj.z > 1.0 || proj.z < -1.0 || uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return 1.0;
    }

    let grid = u_cascade_grid.xy;
    let dims = vec2<f32>(textureDimensions(u_shadow_map));
    let tile_px = dims / grid;
    let texel = vec2<f32>(1.0) / tile_px;
    let lo = texel * 0.5;
    let hi = vec2<f32>(1.0) - lo;
    let base = clamp(uv, lo, hi);
    let cell = vec2<f32>(f32(cascade % i32(grid.x)), f32(cascade / i32(grid.x)));
    let bias = max(0.0035 * (1.0 - dot(n, to_light)), 0.0008);
    var lit = 0.0;
    for (var y = -1; y <= 1; y = y + 1) {
        for (var x = -1; x <= 1; x = x + 1) {
            let tap = clamp(base + vec2<f32>(f32(x), f32(y)) * texel, lo, hi);
            let closest = textureSample(u_shadow_map, shadow_sampler, (cell + tap) / grid);
            if (depth - bias <= closest) {
                lit = lit + 1.0;
            }
        }
    }
    return lit / 9.0;
}

// P3-13: pick the cascade whose view-space slice contains the fragment, then
// run 3x3 PCF inside that cascade's atlas tile. Returns 1.0 (fully lit) when
// no directional map rendered or the fragment falls outside every cascade.
//
// CSM blend: within a short band after a cascade split the previous and current
// cascades are mixed, hiding the resolution jump at the hard boundary.
fn cascade_shadow_factor(n : vec3<f32>, to_light : vec3<f32>, world : vec3<f32>) -> f32 {
    if (u_dir_shadow_enabled == 0 || u_cascade_count <= 0) {
        return 1.0;
    }

    let view_depth = dot(world - u_view_pos, u_cascade_forward.xyz);
    var cascade = 0;
    if (view_depth > u_cascade_splits.x) {
        cascade = 1;
    }
    if (view_depth > u_cascade_splits.y) {
        cascade = 2;
    }
    if (view_depth > u_cascade_splits.z) {
        cascade = 3;
    }
    cascade = min(cascade, u_cascade_count - 1);

    let current = cascade_factor_at(cascade, n, to_light, world);
    if (u_cascade_blend <= 0.5 || cascade == 0) {
        return current;
    }

    var split = 0.0;
    var previous_split = 0.0;
    if (cascade == 1) {
        split = u_cascade_splits.x;
    }
    if (cascade == 2) {
        split = u_cascade_splits.y;
        previous_split = u_cascade_splits.x;
    }
    if (cascade == 3) {
        split = u_cascade_splits.z;
        previous_split = u_cascade_splits.y;
    }
    let band = max((split - previous_split) * 0.1, 0.5);
    if (view_depth >= split + band) {
        return current;
    }
    let t = smoothstep(split, split + band, view_depth);
    return mix(cascade_factor_at(cascade - 1, n, to_light, world), current, t);
}

fn spot_shadow_factor(
    tile : i32,
    matrix : mat4x4<f32>,
    n : vec3<f32>,
    to_light : vec3<f32>,
    world : vec3<f32>,
) -> f32 {
    let clip = matrix * vec4<f32>(world, 1.0);
    if (clip.w <= 0.0) {
        return 1.0;
    }
    let proj = clip.xyz / clip.w;
    let uv = proj.xy * 0.5 + 0.5;
    if (proj.z > 1.0 || proj.z < -1.0 || uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return 1.0;
    }
    let bias = max(0.0035 * (1.0 - dot(n, to_light)), 0.0008);
    return shadow_atlas_pcf(tile, uv, proj.z * 0.5 + 0.5, bias);
}

fn point_shadow_factor(
    tile_base : i32,
    light_pos : vec3<f32>,
    n : vec3<f32>,
    to_light : vec3<f32>,
    world : vec3<f32>,
) -> f32 {
    // Pick the cube face whose axis dominates the light-to-fragment vector.
    let d = world - light_pos;
    let ad = abs(d);
    var face = 4;
    if (ad.x >= ad.y && ad.x >= ad.z) {
        face = select(1, 0, d.x >= 0.0);
    } else if (ad.y >= ad.z) {
        face = select(3, 2, d.y >= 0.0);
    } else {
        face = select(5, 4, d.z >= 0.0);
    }
    let clip = u_point_shadow_matrix[face] * vec4<f32>(world, 1.0);
    if (clip.w <= 0.0) {
        return 1.0;
    }
    let proj = clip.xyz / clip.w;
    let uv = proj.xy * 0.5 + 0.5;
    if (proj.z > 1.0 || proj.z < -1.0 || uv.x < 0.0 || uv.x > 1.0 || uv.y < 0.0 || uv.y > 1.0) {
        return 1.0;
    }
    let bias = max(0.0035 * (1.0 - dot(n, to_light)), 0.0008);
    return shadow_atlas_pcf(tile_base + face, uv, proj.z * 0.5 + 0.5, bias);
}
"#;

/// Shadow application, injected into every scene variant.
///
/// A positional light with a shadow tile gets the atlas lookup; everything
/// else falls back to the directional map, which is itself gated by
/// `u_dir_shadow_enabled`.
const SHADOW_APPLY: &str = r#"
        if (u_light_shadow[i].x == 1) {
            radiance = radiance * spot_shadow_factor(
                u_light_shadow[i].y,
                u_spot_shadow_matrix,
                n,
                to_light,
                input.world_position,
            );
        } else if (u_light_shadow[i].x == 2) {
            radiance = radiance * point_shadow_factor(
                u_light_shadow[i].y,
                u_light_pos[i].xyz,
                n,
                to_light,
                input.world_position,
            );
        } else if (u_light_type[i].x == 0) {
            radiance = radiance * cascade_shadow_factor(n, to_light, input.world_position);
        }"#;

/// Material texture bindings, injected only into textured variants
/// (P2-A2). naga folds each texture + sampler pair into one combined
/// `sampler2D` named after the texture binding (16).
const TEXTURE_UNIFORMS: &str = r#"
@group(0) @binding(16) var u_base_color_texture : texture_2d<f32>;
@group(0) @binding(17) var base_color_sampler : sampler;
"#;

/// Basic base-colour sample used by textured variants without the Standard
/// PBR map block (Basic / Lambert / Phong).
const TEXTURE_ALBEDO_BASE: &str = r#"
    let base_texel = textureSample(u_base_color_texture, base_color_sampler, input.uv);
    albedo = albedo * base_texel.rgb;
    alpha = alpha * base_texel.a;"#;

/// glTF PBR map slots, injected only into Standard + textured variants.
/// Runtime flags keep the shader variant count unchanged: absent maps are
/// bound to the white fallback and gated off here.
const MATERIAL_MAP_UNIFORMS: &str = r#"
@group(0) @binding(43) var u_metallic_roughness_texture : texture_2d<f32>;
@group(0) @binding(44) var metallic_roughness_sampler : sampler;
@group(0) @binding(45) var u_normal_texture : texture_2d<f32>;
@group(0) @binding(46) var normal_sampler : sampler;
@group(0) @binding(47) var u_occlusion_texture : texture_2d<f32>;
@group(0) @binding(48) var occlusion_sampler : sampler;
@group(0) @binding(49) var u_emissive_texture : texture_2d<f32>;
@group(0) @binding(50) var emissive_sampler : sampler;
@group(0) @binding(58) var u_roughness_texture : texture_2d<f32>;
@group(0) @binding(59) var roughness_sampler : sampler;
@group(0) @binding(60) var u_metalness_texture : texture_2d<f32>;
@group(0) @binding(61) var metalness_sampler : sampler;
@group(0) @binding(62) var u_alpha_texture : texture_2d<f32>;
@group(0) @binding(63) var alpha_sampler : sampler;
// x = metallicRoughness, y = normal, z = occlusion, w = emissive.
@group(0) @binding(51) var<uniform> u_map_flags : vec4<f32>;
// x = roughnessMap, y = metalnessMap, z = alphaMap (compat layer).
@group(0) @binding(64) var<uniform> u_extra_map_flags : vec3<f32>;
// Bit 0 = base, 1 = metallicRoughness, 2 = normal, 3 = occlusion, 4 = emissive,
// 5 = roughness, 6 = metalness, 7 = alpha: set when the map samples TEXCOORD_1
// instead of TEXCOORD_0.
@group(0) @binding(52) var<uniform> u_map_uv_mask : i32;
// Per-map transform: a = (scale.x, scale.y, offset.x, offset.y),
// b = (cos(rotation), sin(rotation), 0, 0). Slot 0 is base colour, 1..7 the
// remaining maps.
@group(0) @binding(53) var<uniform> u_map_uv_a : array<vec4<f32>, 8>;
@group(0) @binding(54) var<uniform> u_map_uv_b : array<vec4<f32>, 8>;
@group(0) @binding(55) var<uniform> u_normal_scale : vec2<f32>;
@group(0) @binding(56) var<uniform> u_occlusion_strength : f32;
// 1 when the mesh supplies the TANGENT attribute, 0 for derivative tangents.
@group(0) @binding(57) var<uniform> u_tangent_ready : f32;
"#;

/// Sample-map UV helper injected only into textured variants.
const MATERIAL_MAP_FN: &str = r#"
fn material_map_uv(bit : i32, uv0 : vec2<f32>, uv1 : vec2<f32>, slot : i32) -> vec2<f32> {
    let use_second = (u_map_uv_mask & bit) != 0;
    let uv = select(uv0, uv1, use_second);
    let xform_a = u_map_uv_a[slot];
    let xform_b = u_map_uv_b[slot];
    let rotated = vec2<f32>(
        uv.x * xform_b.x + uv.y * xform_b.y,
        uv.y * xform_b.x - uv.x * xform_b.y,
    );
    return rotated * xform_a.xy + xform_a.zw;
}"#;

/// The sample multiplied into the material colour and opacity (textured
/// variants only). Texture alpha participates in blending; the renderer sends
/// any texture with a non-255 alpha channel through the transparent pass.
const TEXTURE_ALBEDO: &str = r#"
    var base_uv = input.uv;
    if ((u_map_uv_mask & 1) != 0) {
        base_uv = material_map_uv(1, input.uv, input.uv1, 0);
    }
    let base_texel = textureSample(u_base_color_texture, base_color_sampler, base_uv);
    albedo = albedo * base_texel.rgb;
    alpha = alpha * base_texel.a;"#;

/// Normal map perturbation (textured variants only). Uses the authored
/// tangent when present and falls back to a screen-space cotangent frame.
const MATERIAL_NORMAL: &str = r#"
    if (u_map_flags.y > 0.5) {
        let normal_uv = material_map_uv(4, input.uv, input.uv1, 2);
        var tangent_normal = textureSample(u_normal_texture, normal_sampler, normal_uv).rgb * 2.0 - vec3<f32>(1.0);
        tangent_normal = vec3<f32>(tangent_normal.xy * u_normal_scale, tangent_normal.z);
        if (u_tangent_ready > 0.5) {
            let tangent = normalize(input.vertex_tangent.xyz - n * dot(n, input.vertex_tangent.xyz));
            let bitangent = cross(n, tangent) * input.vertex_tangent.w;
            n = normalize(
                tangent * tangent_normal.x + bitangent * tangent_normal.y + n * tangent_normal.z
            );
        } else {
            let dp1 = dpdx(input.world_position);
            let dp2 = dpdy(input.world_position);
            let duv1 = dpdx(normal_uv);
            let duv2 = dpdy(normal_uv);
            let q1 = cross(dp2, n);
            let q2 = cross(n, dp1);
            let t = q1 * duv1.x + q2 * duv2.x;
            let b = q1 * duv1.y + q2 * duv2.y;
            let inv_max = inverseSqrt(max(max(dot(t, t), dot(b, b)), 1e-12));
            n = normalize(
                (t * tangent_normal.x + b * tangent_normal.y) * inv_max + n * tangent_normal.z
            );
        }
    }"#;

/// Emissive texture multiplies the emissive factor (textured variants only).
const EMISSIVE_TEXTURE: &str = r#"
        if (u_map_flags.w > 0.5) {
            let emissive_uv = material_map_uv(16, input.uv, input.uv1, 4);
            emissive = emissive * textureSample(u_emissive_texture, emissive_sampler, emissive_uv).rgb;
        }"#;

/// Metallic/roughness textures: glTF packs roughness in G and metallic in B;
/// the compat layer can bind separate roughness (G) and metalness (B) maps.
const MATERIAL_MR: &str = r#"
    if (u_map_flags.x > 0.5) {
        let mr_uv = material_map_uv(2, input.uv, input.uv1, 1);
        let mr = textureSample(u_metallic_roughness_texture, metallic_roughness_sampler, mr_uv);
        roughness = clamp(roughness * mr.g, 0.045, 1.0);
        metallic = clamp(metallic * mr.b, 0.0, 1.0);
    }
    if (u_extra_map_flags.x > 0.5) {
        let r_uv = material_map_uv(32, input.uv, input.uv1, 5);
        let r_sample = textureSample(u_roughness_texture, roughness_sampler, r_uv);
        roughness = clamp(roughness * r_sample.g, 0.045, 1.0);
    }
    if (u_extra_map_flags.y > 0.5) {
        let m_uv = material_map_uv(64, input.uv, input.uv1, 6);
        let m_sample = textureSample(u_metalness_texture, metalness_sampler, m_uv);
        metallic = clamp(metallic * m_sample.b, 0.0, 1.0);
    }"#;

/// Occlusion scales the indirect (ambient + hemisphere + IBL) term only.
const MATERIAL_AO: &str = r#"
    if (u_map_flags.z > 0.5) {
        let ao_uv = material_map_uv(8, input.uv, input.uv1, 3);
        let ao = textureSample(u_occlusion_texture, occlusion_sampler, ao_uv).r;
        result = result * mix(1.0, ao, clamp(u_occlusion_strength, 0.0, 1.0));
    }"#;

/// Compat alpha map (green channel) multiplies into the fragment alpha before
/// the cutout/blend decision.
const MATERIAL_ALPHA: &str = r#"
    if (u_extra_map_flags.z > 0.5) {
        let alpha_uv = material_map_uv(128, input.uv, input.uv1, 7);
        alpha = alpha * textureSample(u_alpha_texture, alpha_sampler, alpha_uv).g;
    }"#;

/// Image-based lighting bindings, injected into every lit variant (P3-10).
///
/// The cubemaps are generated at load time from an equirectangular source:
/// `u_env_irradiance` is the cosine-convolved diffuse cube (32²),
/// `u_env_specular` is the GGX-prefiltered radiance cube with one roughness
/// step per mip, and `u_env_brdf` is the split-sum integration LUT.
const ENV_UNIFORMS: &str = r#"
// P3-10: image-based lighting. All of it is gated at runtime so a program
// linked before any environment was set can still be reused afterwards.
@group(0) @binding(33) var u_env_irradiance : texture_cube<f32>;
@group(0) @binding(34) var env_irradiance_sampler : sampler;
@group(0) @binding(35) var u_env_specular : texture_cube<f32>;
@group(0) @binding(36) var env_specular_sampler : sampler;
@group(0) @binding(37) var u_env_brdf : texture_2d<f32>;
@group(0) @binding(38) var env_brdf_sampler : sampler;
@group(0) @binding(39) var<uniform> u_env_enabled : i32;
@group(0) @binding(40) var<uniform> u_env_intensity : f32;
@group(0) @binding(41) var<uniform> u_env_specular_lods : f32;
"#;

/// Lambert/Phong environment term: diffuse irradiance only. Those shade models
/// predate metallic/roughness and have no F0 to drive a specular split-sum.
const ENV_APPLY_DIFFUSE: &str = r#"    if (u_env_enabled == 1) {
        let irradiance = textureSample(u_env_irradiance, env_irradiance_sampler, n).rgb;
        result = result + diffuse_weight * irradiance * u_env_intensity;
    }"#;

/// Standard environment term: split-sum IBL (P3-10).
///
/// Diffuse comes from the cosine-convolved cube, specular from the
/// roughness-prefiltered cube at `roughness * (levels - 1)`, scaled by the
/// BRDF LUT integral `F0 * A + B`. The reflection vector is the view ray
/// mirrored around the shading normal.
const ENV_APPLY_STANDARD: &str = r#"    if (u_env_enabled == 1) {
        let env_n_dot_v = max(dot(n, view_dir), 1e-4);
        let reflection = reflect(-view_dir, n);
        let prefiltered = textureSampleLevel(
            u_env_specular,
            env_specular_sampler,
            reflection,
            roughness * u_env_specular_lods,
        ).rgb;
        let brdf = textureSample(
            u_env_brdf,
            env_brdf_sampler,
            vec2<f32>(env_n_dot_v, roughness),
        ).rg;
        let irradiance = textureSample(u_env_irradiance, env_irradiance_sampler, n).rgb;
        let diffuse_env = diffuse_weight * irradiance;
        let specular_env = prefiltered * (f0 * brdf.x + brdf.y);
        result = result + (diffuse_env + specular_env) * u_env_intensity;
    }"#;


fn shade_id(name: &str) -> u32 {
    match name {
        "basic" => 0,
        "lambert" => 1,
        "phong" => 2,
        _ => 3,
    }
}

fn tone_body(name: &str) -> String {
    match name {
        "reinhard" => "    return x / (1.0 + x);".to_string(),
        "aces" => r#"    // Narkowicz ACES fit.
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));"#
            .to_string(),
        _ => "    return x;".to_string(),
    }
}

fn space_body(name: &str) -> String {
    if name == "srgb" {
        r#"    // IEC 61966-2-1 transfer function.
    let lo = x * 12.92;
    let hi = 1.055 * pow(max(x, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return mix(hi, lo, step(x, vec3<f32>(0.0031308)));"#
            .to_string()
    } else {
        "    return x;".to_string()
    }
}

/// Substitute placeholders, transpile with naga, and write the GLSL out.
///
/// A failure here is a **build failure with a WGSL line number**, which is
/// exactly the "error must be localisable" requirement of P1-D9: the message
/// is printed as `cargo:warning` before panicking so it survives in build logs.
fn emit(
    wgsl_dir: &Path,
    out_dir: &Path,
    stage: &str,
    variant: &str,
    replacements: &[(&str, String)],
) {
    let source_path = wgsl_dir.join(format!("{stage}.wgsl"));
    let raw = fs::read_to_string(&source_path)
        .unwrap_or_else(|error| panic!("cannot read {}: {error}", source_path.display()));

    let mut source = raw;
    for (token, value) in replacements {
        if !source.contains(*token) {
            panic!(
                "{}: placeholder {token} is missing (variant {variant})",
                source_path.display()
            );
        }
        source = source.replace(*token, value);
    }
    if source.contains("{{") {
        panic!(
            "{}: unresolved placeholder remains in variant {variant}:\n{source}",
            source_path.display()
        );
    }

    let glsl = transpile(&source_path, &source, stage, variant);
    let glsl = deblock(&glsl, stage);

    let suffix = if variant.is_empty() {
        String::new()
    } else {
        format!("_{variant}")
    };
    let destination = out_dir.join(format!("{stage}{suffix}.glsl"));
    fs::write(&destination, glsl)
        .unwrap_or_else(|error| panic!("cannot write {}: {error}", destination.display()));
}

/// WGSL → GLSL ES 3.00 via naga.
fn transpile(path: &Path, source: &str, stage: &str, variant: &str) -> String {
    let module = naga::front::wgsl::parse_str(source).unwrap_or_else(|error| {
        panic!(
            "WGSL parse failed in {} (variant {variant}):\n{}",
            path.display(),
            emit_diagnostic(&error, source)
        )
    });

    let mut validator = naga::valid::Validator::new(
        naga::valid::ValidationFlags::all(),
        naga::valid::Capabilities::all(),
    );
    let info = validator.validate(&module).unwrap_or_else(|error| {
        panic!(
            "WGSL validation failed in {} (variant {variant}): {error:?}",
            path.display()
        )
    });

    let options = naga::back::glsl::Options {
        // WebGL2 == GLSL ES 3.00 with the WebGL relaxations.
        version: naga::back::glsl::Version::Embedded {
            version: 300,
            is_webgl: true,
        },
        writer_flags: naga::back::glsl::WriterFlags::empty(),
        binding_map: naga::back::glsl::BindingMap::default(),
        zero_initialize_workgroup_memory: false,
    };
    let pipeline = naga::back::glsl::PipelineOptions {
        shader_stage: match stage {
            "scene_vs" | "scene_vs_instanced" | "shadow_vs" | "shadow_vs_instanced" | "post_vs" | "particle_vs" => {
                naga::ShaderStage::Vertex
            }
            _ => naga::ShaderStage::Fragment,
        },
        entry_point: "main".to_string(),
        multiview: None,
    };

    let mut output = String::new();
    let mut writer = naga::back::glsl::Writer::new(
        &mut output,
        &module,
        &info,
        &options,
        &pipeline,
        naga::proc::BoundsCheckPolicies::default(),
    )
    .unwrap_or_else(|error| {
        panic!(
            "GLSL backend failed in {} (variant {variant}): {error}",
            path.display()
        )
    });
    writer
        .write()
        .unwrap_or_else(|error| panic!("GLSL write failed in {variant}: {error}"));

    assert!(
        output.starts_with("#version 300 es"),
        "generated GLSL for {variant} must open with '#version 300 es', got:\n{}",
        &output[..output.len().min(80)]
    );
    output
}

/// Render a naga parse error with its WGSL line, so the failure points at
/// source the shader author actually wrote.
fn emit_diagnostic(error: &naga::front::wgsl::ParseError, source: &str) -> String {
    let mut message = error.message().to_string();
    if let Some(location) = error.location(source) {
        let offset = location.offset as usize;
        let line = source[..offset].lines().count();
        let column = offset - source[..offset].rfind('\n').map_or(0, |i| i + 1);
        message = format!("{message} (at {line}:{column})");
    }
    message
}
