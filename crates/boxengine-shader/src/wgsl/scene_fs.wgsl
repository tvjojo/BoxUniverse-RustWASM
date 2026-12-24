// Scene pass fragment shader (P1-D9): the material library.
//
// Variants are produced by textual substitution in `build.rs` (WGSL has no
// preprocessor), so every placeholder below becomes a literal before naga
// sees the source:
//
//   SHADE_ID         0 = Basic, 1 = Lambert, 2 = Phong, 3 = Standard
//   USE_EMISSIVE     1 adds a self-lit term
//   SHADOW_UNIFORMS  directional + punctual shadow uniforms, or nothing
//   SHADOW_FN        PCF helpers, or nothing
//   SHADOW_APPLY     the per-light shadow branch, or nothing
//   TEXTURE_UNIFORMS base-colour texture + sampler (P2-A2), or nothing
//   TEXTURE_ALBEDO   the texture sample multiplied into albedo, or nothing
//   ENV_UNIFORMS     IBL cubemaps/LUT uniforms (P3-10), or nothing for Basic
//   ENV_APPLY        the runtime-gated IBL term, or nothing for Basic
//
// Per-instance tinting (P3-1) is *not* a variant: `u_instanced` selects it at
// runtime so the instanced draw does not double the fragment shader library.

const PI : f32 = 3.14159265359;

@group(0) @binding(0) var<uniform> u_base_color : vec3<f32>;
@group(0) @binding(1) var<uniform> u_view_pos : vec3<f32>;
@group(0) @binding(2) var<uniform> u_ambient : vec3<f32>;
// `(metallic, roughness, shininess, alpha)`; alpha drives the blend pass.
@group(0) @binding(3) var<uniform> u_material : vec4<f32>;
@group(0) @binding(4) var<uniform> u_light_count : i32;
// Uniform address space requires 16-byte array stride, so the per-light
// values are packed into vec4 slots (type in .x, position in .xyz, ...).
@group(0) @binding(5) var<uniform> u_light_type : array<vec4<i32>, 8>;
@group(0) @binding(6) var<uniform> u_light_pos : array<vec4<f32>, 8>;
@group(0) @binding(7) var<uniform> u_light_dir : array<vec4<f32>, 8>;
@group(0) @binding(8) var<uniform> u_light_color : array<vec4<f32>, 8>;
@group(0) @binding(9) var<uniform> u_light_param : array<vec4<f32>, 8>;
@group(0) @binding(10) var<uniform> u_hemi_sky : vec3<f32>;
@group(0) @binding(11) var<uniform> u_hemi_ground : vec3<f32>;
@group(0) @binding(12) var<uniform> u_hemi_intensity : f32;
// Runtime-tintable self-lit term (P2-B2); unused by non-emissive variants.
@group(0) @binding(31) var<uniform> u_emissive : vec3<f32>;
// Alpha-test threshold (three.js `material.alphaTest`). Zero keeps the
// material on the blend path; > 0 discards sub-threshold fragments, writes
// depth and forces the surviving alpha to 1.
@group(0) @binding(42) var<uniform> u_alpha_cutoff : f32;
// 1 when the program is linked against `scene_vs_instanced` (P3-1): the
// per-instance tint then replaces the group colour and hidden instances are
// discarded. Always 0 for the regular path, whose varying is neutral white.
@group(0) @binding(32) var<uniform> u_instanced : i32;
{{SHADOW_UNIFORMS}}
// Bindings 13-15 belong to the shadow map; the base-colour texture starts
// at 16 so shadowed + textured variants can coexist.
{{TEXTURE_UNIFORMS}}
{{MATERIAL_MAP_UNIFORMS}}
{{ENV_UNIFORMS}}

struct FragmentInput {
    @builtin(position) clip_position : vec4<f32>,
    @location(0) world_position : vec3<f32>,
    @location(1) normal : vec3<f32>,
    @location(2) uv : vec2<f32>,
    @location(3) instance_tint : vec4<f32>,
    // Negative means "use the group-level `u_alpha_cutoff`".
    @location(4) @interpolate(flat) instance_cutoff : f32,
    @location(5) vertex_color : vec4<f32>,
    @location(6) uv1 : vec2<f32>,
    @location(7) vertex_tangent : vec4<f32>,
};

// --- Standard (Cook-Torrance GGX) helpers -------------------------------

fn distribution_ggx(n_dot_h : f32, roughness : f32) -> f32 {
    let a = roughness * roughness;
    let a2 = a * a;
    let d = n_dot_h * n_dot_h * (a2 - 1.0) + 1.0;
    return a2 / max(PI * d * d, 1e-6);
}

fn geometry_schlick_ggx(n_dot_v : f32, roughness : f32) -> f32 {
    let r = roughness + 1.0;
    let k = (r * r) / 8.0;
    return n_dot_v / max(n_dot_v * (1.0 - k) + k, 1e-6);
}

fn geometry_smith(n_dot_v : f32, n_dot_l : f32, roughness : f32) -> f32 {
    return geometry_schlick_ggx(n_dot_v, roughness)
        * geometry_schlick_ggx(n_dot_l, roughness);
}

fn fresnel_schlick(cos_theta : f32, f0 : vec3<f32>) -> vec3<f32> {
    let base = vec3<f32>(clamp(1.0 - cos_theta, 0.0, 1.0));
    return f0 + (vec3<f32>(1.0) - f0) * pow(base, vec3<f32>(5.0));
}
{{SHADOW_FN}}
{{MATERIAL_MAP_FN}}

@fragment
fn main(input : FragmentInput) -> @location(0) vec4<f32> {
    var n = normalize(input.normal);
    // P4-follow-up: per-material opacity. One for every opaque draw, so the
    // blended pass can share the exact same programs. Textured variants also
    // multiply the sampled base-colour alpha into this value.
    var alpha = clamp(u_material.w, 0.0, 1.0);
    var albedo = u_base_color;
    // glTF COLOR_0 (or the neutral white generic attribute when absent).
    albedo = albedo * input.vertex_color.rgb;
    alpha = alpha * input.vertex_color.a;
    {{TEXTURE_ALBEDO}}
    {{MATERIAL_ALPHA}}
    {{MATERIAL_NORMAL}}

    // Alpha test / cutout: discard sub-threshold texels before lighting so the
    // object stays on the opaque path (depth writes, shadow casting). A
    // negative threshold is the glTF OPAQUE sentinel: alpha is forced to 1 and
    // neither base-colour nor texture alpha contributes. An instanced group can
    // override the threshold per instance; the negative varying value means
    // "no override" and keeps the group value.
    var cutoff = u_alpha_cutoff;
    if (u_instanced == 1 && input.instance_cutoff >= 0.0) {
        cutoff = input.instance_cutoff;
    }
    if (cutoff < 0.0) {
        alpha = 1.0;
    } else if (cutoff > 0.0) {
        if (alpha < cutoff) {
            discard;
        }
        alpha = 1.0;
    }

    // Per-instance tint + visibility (P3-1). `u_instanced` is 0 on the regular
    // path, whose varying is the neutral `vec4(1)`, so this branch is a no-op
    // there even before the uniform is consulted.
    if (u_instanced == 1) {
        albedo = albedo * input.instance_tint.rgb;
        if (input.instance_tint.a < 0.5) {
            discard;
        }
    }

    var emissive = vec3<f32>(0.0);
    if ({{USE_EMISSIVE}} == 1) {
        emissive = u_emissive;
        {{EMISSIVE_TEXTURE}}
    }

    if ({{SHADE_ID}} == 0) {
        // Basic / unlit: the fragment colour *is* the material.
        return vec4<f32>(albedo + emissive, alpha);
    }

    let view_dir = normalize(u_view_pos - input.world_position);
    var metallic = u_material.x;
    var roughness = clamp(u_material.y, 0.045, 1.0);
    {{MATERIAL_MR}}
    let shininess = max(u_material.z, 1.0);

    var result = albedo * u_ambient;
    if (u_hemi_intensity > 0.0) {
        let t = n.y * 0.5 + 0.5;
        result = result + albedo * mix(u_hemi_ground, u_hemi_sky, t) * u_hemi_intensity;
    }

    var f0 = vec3<f32>(0.04);
    var diffuse_weight = albedo;
    if ({{SHADE_ID}} == 3) {
        // Standard: dielectrics get a fixed 0.04 F0, metals reflect albedo.
        f0 = mix(vec3<f32>(0.04), albedo, metallic);
        diffuse_weight = albedo * (1.0 - metallic);
    }

    // P3-10: image-based lighting. A runtime uniform gate keeps a single
    // program valid before *and* after an environment is uploaded.
{{ENV_APPLY}}
    {{MATERIAL_AO}}

    for (var i = 0; i < 8; i = i + 1) {
        if (i >= u_light_count) {
            break;
        }

        var to_light : vec3<f32>;
        var attenuation = 1.0;
        if (u_light_type[i].x == 0) {
            // Directional: `u_light_dir` is the propagation direction, so the
            // vector towards the light is its negation.
            to_light = -normalize(u_light_dir[i].xyz);
        } else {
            let offset = u_light_pos[i].xyz - input.world_position;
            let distance = length(offset);
            to_light = offset / max(distance, 1e-4);
            let range = u_light_param[i].x;
            var falloff = 1.0 / (1.0 + distance * distance);
            if (range > 0.0) {
                let t = clamp(distance / range, 0.0, 1.0);
                let window = 1.0 - t * t * t * t;
                falloff = falloff * window * window;
            }
            attenuation = falloff;
            if (u_light_type[i].x == 2) {
                let cos_angle = dot(-to_light, normalize(u_light_dir[i].xyz));
                attenuation = attenuation * smoothstep(
                    u_light_param[i].z,
                    u_light_param[i].y,
                    cos_angle,
                );
            }
        }

        let n_dot_l = max(dot(n, to_light), 0.0);
        if (n_dot_l <= 0.0 || attenuation <= 0.0) {
            continue;
        }

        var radiance = u_light_color[i].xyz * attenuation;
        {{SHADOW_APPLY}}

        let half_vec = normalize(to_light + view_dir);
        let n_dot_v = max(dot(n, view_dir), 1e-6);
        let n_dot_h = max(dot(n, half_vec), 0.0);

        if ({{SHADE_ID}} == 1) {
            // Lambert: diffuse only, no specular lobe.
            result = result + diffuse_weight * radiance * n_dot_l;
        } else if ({{SHADE_ID}} == 2) {
            // Phong / Blinn: diffuse plus a tight highlight.
            let specular = pow(n_dot_h, shininess);
            result = result + diffuse_weight * radiance * n_dot_l
                + radiance * specular * 0.35;
        } else {
            // Standard: split energy between diffuse and the GGX specular lobe.
            let d = distribution_ggx(n_dot_h, roughness);
            let g = geometry_smith(n_dot_v, n_dot_l, roughness);
            let f = fresnel_schlick(max(dot(half_vec, view_dir), 0.0), f0);
            let specular = (d * g * f) / max(4.0 * n_dot_v * n_dot_l, 1e-6);
            let diffuse = (vec3<f32>(1.0) - f) * diffuse_weight;
            result = result + (diffuse + specular) * radiance * n_dot_l;
        }
    }

    return vec4<f32>(result + emissive, alpha);
}
