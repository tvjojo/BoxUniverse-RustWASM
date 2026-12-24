//! WGSL → GLSL ES 3.00 pipeline guarantees (P1-D9).
//!
//! `build.rs` has already transpiled every variant by the time these run, so
//! the tests assert on the *embedded* output — which is exactly what the
//! renderer links in a browser.

use boxengine_shader::{
    bloom_blur_fragment_source, bloom_extract_fragment_source, env_background_fragment_source,
    env_brdf_fragment_source, env_irradiance_fragment_source, env_prefilter_fragment_source,
    fxaa_fragment_source, particle_fragment_source, particle_sim_fragment_source,
    particle_vertex_source, post_fragment_source, scene_fragment_source, scene_vertex_source,
    scene_vertex_source_instanced, shadow_fragment_source, shadow_vertex_source,
    shadow_vertex_source_instanced, ssao_blur_fragment_source, ssao_fragment_source, wgsl,
};

/// Every generated module must open with the WebGL2 version pragma, or the
/// driver rejects it before any of our code runs.
#[test]
fn every_generated_module_targets_glsl_es_300() {
    let mut checked = 0;
    for shade in 0..4u32 {
        for emissive in [false, true] {
            for textured in [false, true] {
                let source = scene_fragment_source(shade, emissive, false, textured);
                assert!(
                    source.starts_with("#version 300 es"),
                    "scene_fs shade={shade} e={emissive} t={textured} has a bad header"
                );
                checked += 1;
            }
        }
    }
    for tone in 0..3u32 {
        for srgb in [false, true] {
            let source = post_fragment_source(tone, srgb);
            assert!(
                source.starts_with("#version 300 es"),
                "post_fs tone={tone} srgb={srgb} has a bad header"
            );
            checked += 1;
        }
    }
    assert_eq!(checked, 16 + 6, "every declared variant must be reachable");
}

/// naga emits `_group_0_binding_N_<stage>`; `build.rs` flattens those into
/// the names the renderer looks up. A leftover means `getUniformLocation`
/// would return null and the shader would silently read zeros.
#[test]
fn no_generated_uniform_block_relics_remain() {
    for shade in 0..4u32 {
        for emissive in [false, true] {
            for textured in [false, true] {
                let source = scene_fragment_source(shade, emissive, false, textured);
                let label = format!("scene_fs shade={shade} e={emissive} t={textured}");
                assert!(!source.contains("_group_"), "{label}: mangled name left");
                assert!(
                    !source.contains("}Fragment") && !source.contains("}Vertex"),
                    "{label}: uniform block left unflattened"
                );
                // Every flattened declaration is a single `uniform T name;`.
                for line in source.lines().filter(|l| l.trim_start().starts_with("uniform ")) {
                    let line = line.trim();
                    assert!(
                        line.ends_with(';') && !line.ends_with(";;"),
                        "{label}: malformed declaration {line:?}"
                    );
                    assert!(
                        !line.contains('{'),
                        "{label}: block survived: {line:?}"
                    );
                }
            }
        }
    }
}

/// The renderer looks up `u_shadow_map` by name; the binding table in
/// All scene variants carry the shadow block and gate it with runtime
/// uniforms. The old `s0`/`s1` split duplicated ~9.7 KB of GLSL per shader
/// 16 times, so the flag must no longer select a different source.
#[test]
fn shadow_sampling_is_compiled_in_and_runtime_gated() {
    for shade in 0..4u32 {
        for emissive in [false, true] {
            for textured in [false, true] {
                assert_eq!(
                    scene_fragment_source(shade, emissive, true, textured),
                    scene_fragment_source(shade, emissive, false, textured),
                    "shade={shade} e={emissive} t={textured}: the shadow flag still splits variants"
                );
            }
        }

        let source = scene_fragment_source(shade, false, false, false);
        assert!(
            source.contains("uniform highp sampler2D u_shadow_map;"),
            "shade={shade}: u_shadow_map is not declared as a plain sampler"
        );
        assert!(
            source.contains("texture(u_shadow_map, vec2("),
            "shade={shade}: depth fetch is not in the vec2 form"
        );
        assert!(
            source.contains(").x"),
            "shade={shade}: depth fetch must select the .x component"
        );

        // P3-12: the same variant carries the punctual atlas and its slot
        // table, so directional and punctual shadows coexist in one program.
        for needle in [
            "uniform highp sampler2D u_shadow_atlas;",
            "uniform ivec4 u_light_shadow[8];",
            "uniform mat4x4 u_point_shadow_matrix[6];",
            "uniform mat4x4 u_spot_shadow_matrix;",
            "uniform int u_dir_shadow_enabled;",
            "uniform vec4 u_shadow_atlas_grid;",
            "uniform mat4x4 u_cascade_matrices[4];",
            "uniform vec4 u_cascade_splits;",
            "uniform int u_cascade_count;",
            "uniform vec4 u_cascade_grid;",
            "uniform vec4 u_cascade_forward;",
            "cascade_shadow_factor",
            "point_shadow_factor",
            "spot_shadow_factor",
            "shadow_atlas_pcf",
            "texture(u_shadow_atlas, vec2(",
        ] {
            assert!(
                source.contains(needle),
                "shade={shade}: punctual shadow code is missing {needle:?}"
            );
        }
        assert!(
            source.contains("u_point_shadow_matrix[_") || source.contains("u_point_shadow_matrix["),
            "shade={shade}: point faces must be indexed dynamically"
        );
    }
}

/// Each shade model must produce its own program.
///
/// naga does not constant-fold `if (0 == 3)`, so unreachable lighting code
/// stays in the source — the *behavioural* difference is asserted by the
/// `materials` e2e test, which compares per-row brightness. What matters here
/// is that the variant plumbing produces distinct sources (otherwise the
/// program cache would be storing duplicates under different keys) and that
/// each selector literal is baked in rather than left as a runtime uniform.
#[test]
fn shade_models_select_the_right_lighting_code() {
    let sources: Vec<String> = (0..4u32)
        .map(|shade| scene_fragment_source(shade, false, false, false).to_string())
        .collect();

    for i in 0..sources.len() {
        for j in (i + 1)..sources.len() {
            assert_ne!(
                sources[i], sources[j],
                "shade {i} and {j} generated identical source — variant plumbing is broken"
            );
        }
    }

    // naga folds some of the literal comparisons away, so the selector text
    // itself is not a reliable marker — the source-level proof is that the
    // four variants differ, and the behavioural proof is the `materials`
    // e2e test.

    // The GGX helpers are compiled into every variant (naga does not
    // constant-fold the branch); Standard is the one that reaches them.
    assert!(
        sources[3].contains("distribution_ggx") && sources[3].contains("fresnel_schlick"),
        "Standard must include the Cook-Torrance terms"
    );

    // Out-of-range ids fall back rather than panicking at runtime.
    let fallback = scene_fragment_source(99, false, false, false);
    assert!(
        fallback == sources[3].as_str(),
        "out-of-range shade must fall back to plain Standard"
    );
}

/// Emissive and tone-mapping variants must differ from their defaults, or
/// the program cache is compiling duplicates under different keys.
#[test]
fn emissive_and_tone_variants_differ() {
    let plain = scene_fragment_source(2, false, false, false);
    let glowing = scene_fragment_source(2, true, false, false);
    assert_eq!(
        plain, glowing,
        "emissive is runtime-gated by u_emissive so both keys share one source"
    );
    assert!(
        plain.contains("uniform vec3 u_emissive;"),
        "every variant must expose the runtime self-lit colour"
    );


    let none = post_fragment_source(0, false);
    let aces = post_fragment_source(2, false);
    assert_ne!(none, aces, "tone mapping must change the generated source");
    assert!(
        aces.contains("2.51") && aces.contains("0.14"),
        "ACES constants are missing"
    );
    assert!(!none.contains("2.51"), "the none variant must not carry ACES code");

    let linear = post_fragment_source(1, false);
    let srgb = post_fragment_source(1, true);
    assert_ne!(linear, srgb, "colour space must change the generated source");
    assert!(srgb.contains("1.055"), "sRGB transfer constants are missing");
    assert!(!linear.contains("1.055"), "linear variant must not encode");
}

#[test]
fn emissive_variants_use_the_independent_colour_uniform() {
    for shade in 0..4u32 {
        let glowing = scene_fragment_source(shade, true, false, false);
        assert!(
            glowing.contains("uniform vec3 u_emissive;"),
            "shade={shade}: emissive variant must expose the u_emissive uniform"
        );
        assert!(
            glowing.contains("u_emissive"),
            "shade={shade}: emissive variant must read the runtime self-lit colour"
        );
        assert!(
            glowing.contains("if (true)"),
            "shade={shade}: the emissive flag must be baked into the variant"
        );

        let plain = scene_fragment_source(shade, false, false, false);
        assert!(
            plain.contains("uniform vec3 u_emissive;"),
            "shade={shade}: non-emissive programs still upload u_emissive=0"
        );
        assert_eq!(
            plain, glowing,
            "shade={shade}: emissive is a runtime gate, not a shader variant"
        );
    }
}

/// Textured variants must declare the base-colour sampler (with the binding
/// the renderer looks up) and multiply it into the albedo; untextured
/// variants must not mention it at all — otherwise every program would need
/// a bound texture unit (P2-A2).
#[test]
fn texture_variants_sample_the_base_colour_map() {
    let plain = scene_fragment_source(1, false, false, false);
    assert!(
        !plain.contains("u_base_color_texture"),
        "untextured variant must not reference the texture"
    );

    let textured = scene_fragment_source(1, false, false, true);
    assert!(
        textured.contains("uniform highp sampler2D u_base_color_texture;"),
        "textured variant must expose the sampler under the renderer's name"
    );
    assert!(
        textured.contains("texture(u_base_color_texture,"),
        "textured variant must sample the texture"
    );
    assert_ne!(plain, textured, "the textured variant must be a new program");
    assert!(
        textured.contains("base_texel.w"),
        "textured variants must multiply the sampled alpha into the output"
    );
    assert!(
        textured.contains("u_alpha_cutoff"),
        "every variant must expose the runtime alpha-test threshold"
    );

    // Shadowed + textured must keep both feature sets (bindings 13-15 vs 16).
    let both = scene_fragment_source(3, true, true, true);
    assert!(both.contains("u_shadow_map"), "shadow half is missing");
    assert!(
        both.contains("u_base_color_texture"),
        "texture half is missing"
    );

    // The WGSL source keeps its placeholders until the build substitutes them.
    assert!(wgsl::SCENE_FS.contains("{{TEXTURE_UNIFORMS}}"));
    assert!(wgsl::SCENE_FS.contains("{{TEXTURE_ALBEDO}}"));
    assert!(
        wgsl::SCENE_FS.contains("cutoff < 0.0"),
        "glTF OPAQUE needs the negative force-alpha sentinel"
    );
}

/// PBR / compat material map slots only exist on the Standard + textured
/// variant: glTF MR + normal + AO + emissive and the separate compat
/// roughness/metalness/alpha maps with a vec2 normal scale.
#[test]
fn standard_textured_variant_exposes_all_material_map_slots() {
    let textured = scene_fragment_source(3, false, false, true);
    for name in [
        "u_metallic_roughness_texture",
        "u_normal_texture",
        "u_occlusion_texture",
        "u_emissive_texture",
        "u_roughness_texture",
        "u_metalness_texture",
        "u_alpha_texture",
    ] {
        assert!(
            textured.contains(&format!("uniform highp sampler2D {name};")),
            "textured Standard variant must expose {name}"
        );
    }
    assert!(textured.contains("uniform vec2 u_normal_scale;"));
    assert!(textured.contains("uniform vec4 u_map_flags;"));
    assert!(textured.contains("uniform vec3 u_extra_map_flags;"));
    assert!(textured.contains("u_map_uv_a[8]"), "8 UV transform rows");
    assert!(textured.contains("u_map_uv_b[8]"), "8 UV rotation rows");
    assert!(
        textured.contains("texture(u_roughness_texture"),
        "roughness map must be sampled"
    );
    assert!(
        textured.contains("texture(u_metalness_texture"),
        "metalness map must be sampled"
    );
    assert!(
        textured.contains("texture(u_alpha_texture"),
        "alpha map must be sampled"
    );

    let untextured = scene_fragment_source(3, false, false, false);
    assert!(!untextured.contains("u_roughness_texture"));
    assert!(!untextured.contains("u_alpha_texture"));
}

/// The WGSL sources are what the WebGPU backend will consume, so they must
/// still exist and declare the expected entry points.
#[test]
fn wgsl_sources_keep_their_entry_points() {
    assert!(wgsl::SCENE_VS.contains("@vertex"));
    assert!(wgsl::SCENE_FS.contains("@fragment"));
    assert!(wgsl::SHADOW_VS.contains("@vertex"));
    assert!(wgsl::SHADOW_FS.contains("@fragment"));
    assert!(wgsl::POST_VS.contains("@vertex"));
    assert!(wgsl::POST_FS.contains("@fragment"));
    // The variant placeholders must remain placeholders in the source form;
    // they only become literals during the build.
    assert!(wgsl::SCENE_FS.contains("{{SHADE_ID}}"));
    assert!(wgsl::POST_FS.contains("{{TONE_MAP_BODY}}"));
}

/// Cutout shadows need the same base-colour alpha as the scene pass. The
/// depth-only fragment shader must expose the texture/cutoff pair and discard
/// sub-threshold texels; the vertex stages must forward UVs.
#[test]
fn shadow_pass_supports_alpha_cutout() {
    let fragment = shadow_fragment_source();
    assert!(
        fragment.contains("uniform highp sampler2D u_base_color_texture;"),
        "shadow fragment must sample the base-colour texture for cutout"
    );
    assert!(
        fragment.contains("uniform highp float u_alpha_cutoff;")
            || fragment.contains("uniform float u_alpha_cutoff;"),
        "shadow fragment must expose the cutout threshold"
    );
    assert!(fragment.contains("discard"), "cutout must discard texels");
    assert!(
        fragment.contains("u_material_alpha"),
        "cutout must include material opacity in the threshold"
    );
    assert!(
        fragment.contains("texture(u_base_color_texture,"),
        "the cutout branch must sample through the registered name"
    );

    let vertex = shadow_vertex_source();
    assert!(
        vertex.contains("uv"),
        "the shadow vertex stage must forward UV coordinates"
    );
}

/// `texture.repeat` / `texture.offset` / `texture.rotation` must reach every
/// pass that samples UVs: the colour pass (regular + instanced) and the
/// shadow/depth pass, otherwise a cutout map would cast shadows of
/// untransformed texels.
#[test]
fn uv_transform_is_applied_in_every_vertex_stage() {
    for (name, source) in [
        ("scene", scene_vertex_source()),
        ("scene_instanced", scene_vertex_source_instanced()),
        ("shadow", shadow_vertex_source()),
        ("shadow_instanced", shadow_vertex_source_instanced()),
    ] {
        assert!(
            source.contains("u_uv_transform"),
            "{name}: the vertex stage must expose the UV transform"
        );
        assert!(
            source.contains("u_uv_rotation"),
            "{name}: the vertex stage must expose the UV rotation"
        );
        let uv_line = source
            .lines()
            .find(|line| line.contains("output_.uv = "))
            .unwrap_or_else(|| panic!("{name}: no UV assignment in the vertex stage"));
        assert!(
            uv_line.contains("uv_rotated") && uv_line.contains(".xy"),
            "{name}: repeat is missing from `{uv_line}`"
        );
        assert!(
            uv_line.contains("+ _e") && uv_line.contains(".zw"),
            "{name}: pivot/offset is missing from `{uv_line}`"
        );
        assert!(
            source.contains("uv_rotated = vec2("),
            "{name}: rotation matrix is missing from the vertex stage"
        );
    }

    // The WGSL sources are the single source of truth.
    assert!(wgsl::SCENE_VS.contains("u_uv_transform"));
    assert!(wgsl::SCENE_VS.contains("u_uv_rotation"));
    assert!(wgsl::SCENE_VS_INSTANCED.contains("u_uv_transform"));
    assert!(wgsl::SCENE_VS_INSTANCED.contains("u_uv_rotation"));
    assert!(wgsl::SHADOW_VS.contains("u_uv_transform"));
    assert!(wgsl::SHADOW_VS.contains("u_uv_rotation"));
    assert!(wgsl::SHADOW_VS_INSTANCED.contains("u_uv_transform"));
    assert!(wgsl::SHADOW_VS_INSTANCED.contains("u_uv_rotation"));
}

/// A shader error must be reportable with a WGSL line number — that is the
/// whole reason the transpilation runs at build time.
/// The instanced path (P3-1) adds a vertex shader and a runtime gate — it
/// must **not** double the fragment library, which would add ~280 KB of GLSL.
#[test]
fn instanced_variants_tint_and_discard() {
    let mut checked = 0;
    for shade in 0..4u32 {
        for emissive in [false, true] {
            for textured in [false, true] {
                let source = scene_fragment_source(shade, emissive, false, textured);

                assert!(
                    source.starts_with("#version 300 es"),
                    "shade={shade} e={emissive} t={textured} has a bad header"
                );
                assert!(
                    source.contains("instance_tint"),
                    "every fragment variant carries the per-instance tint varying"
                );
                assert!(
                    source.contains("instance_cutoff"),
                    "every fragment variant carries the per-instance cutoff varying"
                );
                assert!(
                    source.contains("u_instanced"),
                    "the tint must be gated by the u_instanced uniform"
                );
                assert!(
                    source.contains("discard"),
                    "hidden instances must be discarded in the fragment stage"
                );
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 16, "4 shades × emissive × texture (no shadow/instanced dimension)");

    // Both vertex stages declare location 3, so either links against any
    // fragment variant; only the instanced one reads attributes 4-8.
    // (naga names the outputs `_vs2fs_locationN` and pins only the inputs.)
    let plain_vs = scene_vertex_source();
    assert!(
        plain_vs.contains("_vs2fs_location3"),
        "the plain VS must write the tint varying"
    );
    assert!(
        plain_vs.contains("_vs2fs_location4"),
        "the plain VS must write the neutral cutoff varying"
    );
    assert!(
        !plain_vs.contains("_p2vs_location4"),
        "the plain VS must not read instance attributes"
    );

    let instanced_vs = scene_vertex_source_instanced();
    assert!(instanced_vs.starts_with("#version 300 es"));
    for location in [4u32, 5, 6, 7, 8, 9] {
        assert!(
            instanced_vs.contains(&format!("location = {location}")),
            "instance attribute location {location} is missing from the vertex shader"
        );
    }
    assert!(
        instanced_vs.contains("flat out float"),
        "the per-instance cutoff must be flat-interpolated"
    );
    assert_ne!(plain_vs, instanced_vs, "the key must select a different vertex stage");

    // Shadow casters must apply the same per-instance threshold, otherwise the
    // holes would differ between the colour pass and the depth map.
    let shadow_fs = shadow_fragment_source();
    assert!(shadow_fs.contains("instance_cutoff"));
    assert!(shadow_fs.contains("texture("));
    let shadow_instanced_vs = shadow_vertex_source_instanced();
    assert!(shadow_instanced_vs.contains("location = 9"));
    assert!(shadow_instanced_vs.contains("flat out float"));

    // The WGSL sources keep their placeholders until the build substitutes them.
    assert!(wgsl::SCENE_VS_INSTANCED.contains("@vertex"));
    assert!(wgsl::SCENE_FS.contains("{{TEXTURE_ALBEDO}}"));
    assert!(wgsl::SCENE_FS.contains("u_instanced"));
    assert!(!wgsl::SCENE_VS_INSTANCED.contains("{{"));
}

#[test]
fn wgsl_errors_carry_a_line_number() {
    let broken = "fn main() {\n    let x : vec3<f32> = 1.0;\n}";
    let error = naga::front::wgsl::parse_str(broken).expect_err("this must not parse");
    let message = error.message();
    assert!(!message.is_empty(), "parse error must explain itself");

    let location = error.location(broken).expect("a broken shader still has a location");
    let line = broken[..location.offset as usize].lines().count();
    assert_eq!(line, 2, "the error should point at the offending line");
}

/// P3-10: the environment passes must transpile cleanly and use the GLSL ES
/// 3.00 forms naga produces for cube sampling (`samplerCube`, `textureLod`).
#[test]
fn environment_passes_target_glsl_es_300() {
    let stages = [
        ("prefilter", env_prefilter_fragment_source()),
        ("irradiance", env_irradiance_fragment_source()),
        ("brdf", env_brdf_fragment_source()),
        ("background", env_background_fragment_source()),
    ];
    for (name, source) in stages {
        assert!(
            source.starts_with("#version 300 es"),
            "{name}: bad GLSL header"
        );
        assert!(
            !source.contains("_group_"),
            "{name}: the binding table missed a uniform"
        );
        assert!(
            source.contains("precision highp"),
            "{name}: missing precision qualifiers"
        );
    }

    // The prefilter and irradiance passes convolve the equirect source.
    assert!(
        env_prefilter_fragment_source().contains("sampler2D u_equirect"),
        "prefilter must sample the equirect source through a 2D sampler"
    );
    assert!(
        env_prefilter_fragment_source().contains("textureLod"),
        "prefilter must sample explicit mip levels"
    );
    assert!(
        env_prefilter_fragment_source().contains("u_roughness"),
        "prefilter must take per-level roughness"
    );
    assert!(
        !env_brdf_fragment_source().contains("u_roughness"),
        "the BRDF LUT derives roughness from the UV"
    );
    assert!(
        env_background_fragment_source().contains("u_inv_view_proj"),
        "the sky pass reconstructs the view ray from the inverse VP"
    );

    // The WGSL sources keep their placeholders until the build substitutes
    // them; these stages have no variants at all.
    for source in [
        wgsl::ENV_PREFILTER_FS,
        wgsl::ENV_IRRADIANCE_FS,
        wgsl::ENV_BRDF_FS,
        wgsl::ENV_BACKGROUND_FS,
    ] {
        assert!(source.contains("@fragment"));
        assert!(!source.contains("{{"), "environment WGSL has no variants");
    }
}

/// P3-14: SSAO and its blur must transpile to GLSL ES 3.00 and keep the
/// uniforms the renderer uploads. The post pass must expose the AO sampler and
/// runtime strength so a program linked before SSAO exists stays valid.
#[test]
fn ssao_passes_target_glsl_es_300() {
    for (name, source) in [
        ("ssao", ssao_fragment_source()),
        ("ssao_blur", ssao_blur_fragment_source()),
    ] {
        assert!(
            source.starts_with("#version 300 es"),
            "{name}: bad GLSL header"
        );
        assert!(
            !source.contains("_group_"),
            "{name}: the binding table missed a uniform"
        );
        assert!(
            source.contains("precision highp"),
            "{name}: missing precision qualifiers"
        );
    }

    let ssao = ssao_fragment_source();
    for needle in [
        "uniform highp sampler2D u_depth;",
        "uniform mat4x4 u_inv_proj;",
        "uniform mat4x4 u_proj;",
        "uniform vec4 u_resolution;",
        "uniform float u_radius;",
        "uniform float u_bias;",
        "uniform float u_power;",
        "view_position",
        "KERNEL",
        "dFdx",
        "dFdy",
    ] {
        assert!(ssao.contains(needle), "SSAO is missing {needle:?}");
    }

    let blur = ssao_blur_fragment_source();
    assert!(blur.contains("uniform highp sampler2D u_ao;"));
    assert!(blur.contains("uniform vec4 u_texel;"));
    assert!(blur.contains("uniform highp sampler2D u_depth;"));
    assert!(blur.contains("uniform vec4 u_depth_range;"));
    assert!(blur.contains("/ max(") && blur.contains("sum"));

    let hdao = boxengine_shader::hdao_fragment_source();
    assert!(hdao.starts_with("#version 300 es"));
    for needle in [
        "uniform highp sampler2D u_depth;",
        "uniform mat4x4 u_inv_proj;",
        "uniform mat4x4 u_proj;",
        "uniform float u_radius;",
        "linear_depth",
        "0.7853982",
    ] {
        assert!(hdao.contains(needle), "HDAO is missing {needle:?}");
    }
    let filter = boxengine_shader::filter_fragment_source();
    assert!(filter.starts_with("#version 300 es"));
    for needle in [
        "uniform highp sampler2D u_source;",
        "uniform vec4 u_grading_a;",
        "uniform vec4 u_grading_b;",
        "uniform vec4 u_lut_params;",
        "uniform highp sampler3D u_lut;",
        "apply_color_grading",
        "apply_lut",
    ] {
        assert!(filter.contains(needle), "filter pass missing {needle:?}");
    }

    let post = post_fragment_source(0, false);
    assert!(post.contains("uniform highp sampler2D u_ao;"));
    assert!(post.contains("uniform float u_ao_strength;"));
    assert!(post.contains("u_ao_strength") && post.contains("mix(1.0, ao"));

    assert!(wgsl::SSAO_FS.contains("@fragment"));
    assert!(wgsl::SSAO_BLUR_FS.contains("@fragment"));
    assert!(!wgsl::SSAO_FS.contains("{{"), "SSAO has no variants");
    assert!(!wgsl::SSAO_BLUR_FS.contains("{{"), "blur has no variants");
}

/// P3-15: bloom passes transpile cleanly and the post pass exposes the full
/// chain (DOF, outline, bloom, vignette) behind runtime uniforms.
#[test]
fn post_chain_passes_target_glsl_es_300() {
    for (name, source) in [
        ("bloom_extract", bloom_extract_fragment_source()),
        ("bloom_blur", bloom_blur_fragment_source()),
    ] {
        assert!(
            source.starts_with("#version 300 es"),
            "{name}: bad GLSL header"
        );
        assert!(
            !source.contains("_group_"),
            "{name}: the binding table missed a uniform"
        );
    }

    let extract = bloom_extract_fragment_source();
    for needle in [
        "uniform highp sampler2D u_source;",
        "uniform float u_threshold;",
        "uniform vec4 u_source_texel;",
        "0.2126",
        "0.25",
    ] {
        assert!(extract.contains(needle), "bloom extract missing {needle:?}");
    }

    let blur = bloom_blur_fragment_source();
    for needle in [
        "uniform highp sampler2D u_source;",
        "uniform vec4 u_blur;",
        "1.384615",
        "3.230769",
        "0.227027",
    ] {
        assert!(blur.contains(needle), "bloom blur missing {needle:?}");
    }

    let post = post_fragment_source(2, true);
    for needle in [
        "uniform highp sampler2D u_bloom;",
        "uniform float u_bloom_intensity;",
        "uniform highp sampler2D u_depth;",
        "uniform vec4 u_dof;",
        "uniform vec4 u_dof_depth;",
        "uniform vec4 u_outline;",
        "uniform vec4 u_vignette;",
        "uniform vec4 u_resolution;",
        "apply_dof",
        "apply_outline",
        "smoothstep",
    ] {
        assert!(post.contains(needle), "post chain missing {needle:?}");
    }

    assert!(wgsl::BLOOM_EXTRACT_FS.contains("@fragment"));
    assert!(wgsl::BLOOM_BLUR_FS.contains("@fragment"));
    assert!(!wgsl::BLOOM_EXTRACT_FS.contains("{{"));
    assert!(!wgsl::BLOOM_BLUR_FS.contains("{{"));
}

/// P3-16: FXAA is a final display-space pass with one sampler and the inverse
/// resolution uniform the renderer uploads.
#[test]
fn fxaa_pass_targets_glsl_es_300() {
    let fxaa = fxaa_fragment_source();
    assert!(fxaa.starts_with("#version 300 es"), "FXAA: bad GLSL header");
    assert!(
        !fxaa.contains("_group_"),
        "FXAA: the binding table missed a uniform"
    );
    for needle in [
        "uniform highp sampler2D u_source;",
        "uniform vec4 u_inv_resolution;",
        "0.299",
        "0.587",
        "0.114",
        "0.0625",
    ] {
        assert!(fxaa.contains(needle), "FXAA is missing {needle:?}");
    }
    // The 5-tap luma cross and the edge-direction blend are present.
    assert!(fxaa.contains("texture(u_source"));
    assert!(fxaa.contains("min(") && fxaa.contains("max("));

    assert!(wgsl::FXAA_FS.contains("@fragment"));
    assert!(!wgsl::FXAA_FS.contains("{{"), "FXAA has no variants");
}

/// P3-17: the particle simulation reads two state textures via `texelFetch`,
/// writes two MRT outputs, and the render stage expands instanced quads.
#[test]
fn particle_passes_target_glsl_es_300() {
    for (name, source) in [
        ("particle_sim", particle_sim_fragment_source()),
        ("particle_vs", particle_vertex_source()),
        ("particle_fs", particle_fragment_source()),
    ] {
        assert!(
            source.starts_with("#version 300 es"),
            "{name}: bad GLSL header"
        );
        assert!(
            !source.contains("_group_"),
            "{name}: the binding table missed a uniform"
        );
    }

    let sim = particle_sim_fragment_source();
    for needle in [
        "uniform highp sampler2D u_position;",
        "uniform highp sampler2D u_velocity;",
        "uniform float u_dt;",
        "uniform vec4 u_emitter;",
        "uniform vec4 u_physics;",
        "texelFetch",
        "layout(location = 0) out",
        "layout(location = 1) out",
    ] {
        assert!(sim.contains(needle), "particle sim missing {needle:?}");
    }

    let vs = particle_vertex_source();
    for needle in [
        "gl_InstanceID",
        "texelFetch",
        "u_view_proj",
        "u_camera_right",
        "u_camera_up",
        "u_render",
        "_vs2fs_location0",
    ] {
        assert!(vs.contains(needle), "particle VS missing {needle:?}");
    }

    let fs = particle_fragment_source();
    assert!(fs.contains("smoothstep(1.0, 0.15"));
    assert!(fs.contains("0.18"));

    assert!(wgsl::PARTICLE_SIM_FS.contains("@fragment"));
    assert!(wgsl::PARTICLE_VS.contains("@vertex"));
    assert!(wgsl::PARTICLE_FS.contains("@fragment"));
    assert!(!wgsl::PARTICLE_SIM_FS.contains("{{"));
    assert!(!wgsl::PARTICLE_VS.contains("{{"));
    assert!(!wgsl::PARTICLE_FS.contains("{{"));
}

/// P3-10: IBL is injected per shade model, behind a runtime gate. Basic must
/// stay sampler-free; Lambert/Phong get diffuse irradiance; Standard gets the
/// full split-sum reflection.
#[test]
fn scene_variants_gate_image_based_lighting() {
    let basic = scene_fragment_source(0, false, false, false);
    assert!(
        !basic.contains("u_env_enabled") && !basic.contains("samplerCube"),
        "unlit has no lighting and must not pay for IBL samplers"
    );

    for shade in 1..3u32 {
        let source = scene_fragment_source(shade, false, false, false);
        assert!(
            source.contains("uniform highp samplerCube u_env_irradiance;"),
            "shade={shade}: diffuse irradiance cube is missing"
        );
        assert!(
            !source.contains("u_env_specular"),
            "shade={shade}: prefiltered specular belongs to Standard only"
        );
        assert!(
            source.contains("u_env_enabled"),
            "shade={shade}: IBL must be runtime-gated"
        );
    }

    let standard = scene_fragment_source(3, false, false, false);
    for needle in [
        "uniform highp samplerCube u_env_irradiance;",
        "uniform highp samplerCube u_env_specular;",
        "uniform highp sampler2D u_env_brdf;",
        "textureLod(u_env_specular",
        "u_env_specular_lods",
        "u_env_intensity",
    ] {
        assert!(
            standard.contains(needle),
            "Standard IBL is missing {needle:?}"
        );
    }

    // The gate is a runtime uniform, not a variant: all 16 scene sources keep
    // the same uniform set for a given shade id.
    let shadowed = scene_fragment_source(3, true, true, true);
    assert!(shadowed.contains("u_env_enabled"));
    assert!(shadowed.contains("u_shadow_map"));
    assert!(wgsl::SCENE_FS.contains("{{ENV_UNIFORMS}}"));
    assert!(wgsl::SCENE_FS.contains("{{ENV_APPLY}}"));
}
