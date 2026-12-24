// Vertex shader for basic mesh rendering
export const MESH_BASIC_VERTEX = `#version 300 es
precision highp float;

// Attributes
layout(location = 0) in vec3 a_position;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec2 a_uv;

// Uniforms
uniform mat4 u_modelMatrix;
uniform mat4 u_viewMatrix;
uniform mat4 u_projectionMatrix;

// Outputs to fragment shader
out vec3 v_worldPosition;
out vec3 v_normal;
out vec2 v_uv;

void main() {
    vec4 worldPos = u_modelMatrix * vec4(a_position, 1.0);
    v_worldPosition = worldPos.xyz;
    
    // Transform normal to world space (simplified - should use inverse transpose)
    v_normal = mat3(u_modelMatrix) * a_normal;
    
    v_uv = a_uv;
    
    gl_Position = u_projectionMatrix * u_viewMatrix * worldPos;
}
`;

// Fragment shader for basic mesh rendering (no lighting)
export const MESH_BASIC_FRAGMENT = `#version 300 es
precision highp float;

// Inputs from vertex shader
in vec3 v_worldPosition;
in vec3 v_normal;
in vec2 v_uv;

// Uniforms
uniform vec4 u_color;
uniform float u_opacity;

// Output
out vec4 fragColor;

void main() {
    fragColor = vec4(u_color.rgb, u_color.a * u_opacity);
}
`;

// Vertex shader for Phong lighting
export const MESH_PHONG_VERTEX = `#version 300 es
precision highp float;

// Attributes
layout(location = 0) in vec3 a_position;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec2 a_uv;

// Uniforms
uniform mat4 u_modelMatrix;
uniform mat4 u_viewMatrix;
uniform mat4 u_projectionMatrix;
uniform mat3 u_normalMatrix;

// Outputs to fragment shader
out vec3 v_worldPosition;
out vec3 v_normal;
out vec2 v_uv;

void main() {
    vec4 worldPos = u_modelMatrix * vec4(a_position, 1.0);
    v_worldPosition = worldPos.xyz;
    
    // Transform normal to world space
    v_normal = normalize(u_normalMatrix * a_normal);
    
    v_uv = a_uv;
    
    gl_Position = u_projectionMatrix * u_viewMatrix * worldPos;
}
`;

// Fragment shader for Phong lighting
export const MESH_PHONG_FRAGMENT = `#version 300 es
precision highp float;

// Inputs from vertex shader
in vec3 v_worldPosition;
in vec3 v_normal;
in vec2 v_uv;

// Material uniforms
uniform vec4 u_color;
uniform float u_roughness;
uniform float u_metallic;
uniform vec3 u_emissive;
uniform float u_emissiveIntensity;
uniform float u_opacity;

// Light uniforms
const int MAX_LIGHTS = 8;
uniform int u_numLights;
uniform vec3 u_lightPositions[MAX_LIGHTS];
uniform vec3 u_lightDirections[MAX_LIGHTS];
uniform vec3 u_lightColors[MAX_LIGHTS];
uniform float u_lightIntensities[MAX_LIGHTS];
uniform int u_lightTypes[MAX_LIGHTS]; // 0 = directional, 1 = point, 2 = spot

// Camera uniform
uniform vec3 u_cameraPosition;

// Output
out vec4 fragColor;

vec3 calculateDirectionalLight(vec3 normal, vec3 lightDir, vec3 lightColor, float intensity) {
    float diff = max(dot(normal, -lightDir), 0.0);
    return lightColor * diff * intensity;
}

vec3 calculatePointLight(vec3 normal, vec3 lightPos, vec3 lightColor, float intensity) {
    vec3 lightDir = normalize(lightPos - v_worldPosition);
    float diff = max(dot(normal, lightDir), 0.0);
    
    // Attenuation
    float distance = length(lightPos - v_worldPosition);
    float attenuation = 1.0 / (1.0 + 0.09 * distance + 0.032 * distance * distance);
    
    return lightColor * diff * intensity * attenuation;
}

void main() {
    vec3 normal = normalize(v_normal);
    vec3 color = u_color.rgb;
    
    // Ambient
    vec3 ambient = color * 0.1;
    vec3 diffuse = vec3(0.0);
    vec3 specular = vec3(0.0);
    
    // Calculate lighting from all lights
    for (int i = 0; i < u_numLights && i < MAX_LIGHTS; i++) {
        if (u_lightTypes[i] == 0) {
            // Directional light
            diffuse += calculateDirectionalLight(normal, u_lightDirections[i], u_lightColors[i], u_lightIntensities[i]);
        } else if (u_lightTypes[i] == 1) {
            // Point light
            diffuse += calculatePointLight(normal, u_lightPositions[i], u_lightColors[i], u_lightIntensities[i]);
        }
    }
    
    // Combine
    vec3 result = ambient + diffuse * color;
    
    // Add emissive
    result += u_emissive * u_emissiveIntensity;
    
    // Apply opacity
    fragColor = vec4(result, u_opacity);
}
`;

// Vertex shader for Cook-Torrance GGX PBR with directional shadow coordinates
export const MESH_PBR_VERTEX = `#version 300 es
precision highp float;

layout(location = 0) in vec3 a_position;
layout(location = 1) in vec3 a_normal;
layout(location = 2) in vec2 a_uv;

uniform mat4 u_modelMatrix;
uniform mat4 u_viewMatrix;
uniform mat4 u_projectionMatrix;
uniform mat3 u_normalMatrix;
uniform mat4 u_lightViewProj;

out vec3 v_worldPosition;
out vec3 v_normal;
out vec2 v_uv;
out vec4 v_lightSpacePosition;

void main() {
    vec4 worldPos = u_modelMatrix * vec4(a_position, 1.0);
    v_worldPosition = worldPos.xyz;
    vec3 worldNormal = normalize(u_normalMatrix * a_normal);
    v_normal = worldNormal;
    v_uv = a_uv;
    // Normal offset reduces self-shadowing acne on sloped surfaces.
    v_lightSpacePosition = u_lightViewProj * vec4(worldPos.xyz + worldNormal * 0.02, 1.0);
    gl_Position = u_projectionMatrix * u_viewMatrix * worldPos;
}
`;

// Fragment shader for Cook-Torrance GGX PBR with multi-light + 3x3 PCF shadows
export const MESH_PBR_FRAGMENT = `#version 300 es
precision highp float;
precision highp sampler2DShadow;

in vec3 v_worldPosition;
in vec3 v_normal;
in vec2 v_uv;
in vec4 v_lightSpacePosition;

// Material uniforms
uniform vec4 u_color;
uniform float u_roughness;
uniform float u_metallic;
uniform vec3 u_emissive;
uniform float u_emissiveIntensity;
uniform float u_opacity;

// Light uniforms
const int MAX_LIGHTS = 8;
uniform int u_numLights;
uniform vec3 u_lightPositions[MAX_LIGHTS];
uniform vec3 u_lightDirections[MAX_LIGHTS];
uniform vec3 u_lightColors[MAX_LIGHTS];
uniform float u_lightIntensities[MAX_LIGHTS];
uniform float u_lightRanges[MAX_LIGHTS];
uniform float u_lightSpotCos[MAX_LIGHTS];
uniform int u_lightTypes[MAX_LIGHTS]; // 0 = directional, 1 = point, 2 = spot
uniform vec3 u_cameraPosition;

// Ambient contribution accumulated from ambient-type lights
uniform vec3 u_ambientColor;

// Shadow uniforms
uniform sampler2DShadow u_shadowMap;
uniform int u_shadowEnabled;
uniform int u_shadowLightIndex;
uniform float u_shadowBias;

// Material map uniforms (unit 0 is the shadow map; units 1..6 are material maps)
// Each slot carries its own UV transform (xy = repeat, zw = offset).
uniform sampler2D u_albedoMap;      // unit 1, sRGB base colour × u_color
uniform int u_hasAlbedoMap;
uniform vec4 u_uvTransform;

uniform sampler2D u_normalMap;      // unit 2, tangent-space normal (linear)
uniform int u_hasNormalMap;
uniform vec4 u_normalUvTransform;
uniform float u_normalScale;

uniform sampler2D u_roughnessMap;   // unit 3, roughness factor in G (linear)
uniform int u_hasRoughnessMap;
uniform vec4 u_roughnessUvTransform;

uniform sampler2D u_metallicMap;    // unit 4, metallic factor in B (linear)
uniform int u_hasMetallicMap;
uniform vec4 u_metallicUvTransform;

uniform sampler2D u_emissiveMap;    // unit 5, sRGB emissive × u_emissive
uniform int u_hasEmissiveMap;
uniform vec4 u_emissiveUvTransform;

uniform sampler2D u_occlusionMap;   // unit 6, ambient occlusion in R (linear)
uniform int u_hasOcclusionMap;
uniform vec4 u_occlusionUvTransform;
uniform float u_occlusionStrength;

out vec4 fragColor;

const float PI = 3.14159265359;

float distributionGGX(vec3 N, vec3 H, float roughness) {
    float a = roughness * roughness;
    float a2 = a * a;
    float NdotH = max(dot(N, H), 0.0);
    float denom = NdotH * NdotH * (a2 - 1.0) + 1.0;
    return a2 / max(PI * denom * denom, 1e-5);
}

float geometrySchlickGGX(float NdotV, float roughness) {
    float r = roughness + 1.0;
    float k = (r * r) / 8.0;
    return NdotV / max(NdotV * (1.0 - k) + k, 1e-5);
}

float geometrySmith(vec3 N, vec3 V, vec3 L, float roughness) {
    return geometrySchlickGGX(max(dot(N, V), 0.0), roughness) *
           geometrySchlickGGX(max(dot(N, L), 0.0), roughness);
}

vec3 fresnelSchlick(float cosTheta, vec3 F0) {
    return F0 + (1.0 - F0) * pow(clamp(1.0 - cosTheta, 0.0, 1.0), 5.0);
}

float sampleShadow(vec3 N, vec3 L) {
    if (u_shadowEnabled == 0) return 1.0;
    vec3 proj = v_lightSpacePosition.xyz / v_lightSpacePosition.w;
    vec3 uv = proj * 0.5 + 0.5;
    if (uv.x <= 0.0 || uv.x >= 1.0 || uv.y <= 0.0 || uv.y >= 1.0 || uv.z <= 0.0 || uv.z >= 1.0) {
        return 1.0;
    }
    float NdotL = max(dot(N, L), 0.0);
    float bias = max(u_shadowBias * (1.0 - NdotL), u_shadowBias * 0.25);
    vec2 texel = vec2(1.0) / vec2(textureSize(u_shadowMap, 0));
    float shadow = 0.0;
    for (int x = -1; x <= 1; x++) {
        for (int y = -1; y <= 1; y++) {
            shadow += texture(u_shadowMap, vec3(uv.xy + vec2(float(x), float(y)) * texel, uv.z - bias));
        }
    }
    return shadow / 9.0;
}

// Tangent-space normal perturbation using screen-space derivatives, so the
// legacy vertex format (position/normal/uv, no tangents) can use normal maps.
vec3 applyNormalMap(vec3 N, vec2 uv) {
    if (u_hasNormalMap == 0 || u_normalScale <= 0.0) return N;
    vec3 ts = texture(u_normalMap, uv).xyz * 2.0 - 1.0;
    ts.xy *= u_normalScale;
    ts = normalize(ts);
    vec3 dp1 = dFdx(v_worldPosition);
    vec3 dp2 = dFdy(v_worldPosition);
    vec2 duv1 = dFdx(uv);
    vec2 duv2 = dFdy(uv);
    vec3 dp2perp = cross(dp2, N);
    vec3 dp1perp = cross(N, dp1);
    vec3 T = dp2perp * duv1.x + dp1perp * duv2.x;
    vec3 B = dp2perp * duv1.y + dp1perp * duv2.y;
    float denom = max(dot(T, T), dot(B, B));
    if (denom < 1e-10) return N;
    float invmax = inversesqrt(denom);
    return normalize(mat3(T * invmax, B * invmax, N) * ts);
}

vec3 acesTonemap(vec3 x) {
    const float a = 2.51;
    const float b = 0.03;
    const float c = 2.43;
    const float d = 0.59;
    const float e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), 0.0, 1.0);
}

void main() {
    vec3 N = normalize(v_normal);
    vec3 V = normalize(u_cameraPosition - v_worldPosition);
    vec4 texel = vec4(1.0);
    if (u_hasAlbedoMap == 1) {
        vec2 uv = v_uv * u_uvTransform.xy + u_uvTransform.zw;
        texel = texture(u_albedoMap, uv);
    }
    if (u_hasNormalMap == 1) {
        vec2 nuv = v_uv * u_normalUvTransform.xy + u_normalUvTransform.zw;
        N = applyNormalMap(N, nuv);
    }
    vec3 albedo = pow(max(u_color.rgb * texel.rgb, vec3(0.0)), vec3(2.2));
    float roughness = clamp(u_roughness, 0.045, 1.0);
    if (u_hasRoughnessMap == 1) {
        vec2 ruv = v_uv * u_roughnessUvTransform.xy + u_roughnessUvTransform.zw;
        roughness = clamp(u_roughness * texture(u_roughnessMap, ruv).g, 0.045, 1.0);
    }
    float metallic = clamp(u_metallic, 0.0, 1.0);
    if (u_hasMetallicMap == 1) {
        vec2 muv = v_uv * u_metallicUvTransform.xy + u_metallicUvTransform.zw;
        metallic = clamp(u_metallic * texture(u_metallicMap, muv).b, 0.0, 1.0);
    }
    vec3 F0 = mix(vec3(0.04), albedo, metallic);

    vec3 Lo = vec3(0.0);
    for (int i = 0; i < u_numLights && i < MAX_LIGHTS; i++) {
        vec3 L;
        float attenuation = 1.0;
        int lightType = u_lightTypes[i];
        if (lightType == 0) {
            L = normalize(-u_lightDirections[i]);
        } else {
            vec3 toLight = u_lightPositions[i] - v_worldPosition;
            float dist = length(toLight);
            L = dist > 1e-4 ? toLight / dist : vec3(0.0, 1.0, 0.0);
            float range = max(u_lightRanges[i], 0.001);
            attenuation = 1.0 / (1.0 + 0.09 * dist + 0.032 * dist * dist);
            attenuation *= clamp(1.0 - pow(dist / range, 4.0), 0.0, 1.0);
            if (lightType == 2) {
                float cosAngle = dot(-L, normalize(u_lightDirections[i]));
                attenuation *= smoothstep(u_lightSpotCos[i], min(u_lightSpotCos[i] + 0.15, 1.0), cosAngle);
            }
        }
        float NdotL = max(dot(N, L), 0.0);
        if (NdotL <= 0.0) continue;

        vec3 H = normalize(V + L);
        float NdotV = max(dot(N, V), 0.001);
        float D = distributionGGX(N, H, roughness);
        float G = geometrySmith(N, V, L, roughness);
        vec3 F = fresnelSchlick(max(dot(H, V), 0.0), F0);
        vec3 specular = (D * G * F) / max(4.0 * NdotV * NdotL, 1e-4);
        vec3 kD = (vec3(1.0) - F) * (1.0 - metallic);
        vec3 radiance = u_lightColors[i] * u_lightIntensities[i] * PI * attenuation;

        float shadow = (i == u_shadowLightIndex) ? sampleShadow(N, L) : 1.0;
        Lo += (kD * albedo / PI + specular) * radiance * NdotL * shadow;
    }

    float ao = 1.0;
    if (u_hasOcclusionMap == 1) {
        vec2 ouv = v_uv * u_occlusionUvTransform.xy + u_occlusionUvTransform.zw;
        ao = mix(1.0, texture(u_occlusionMap, ouv).r, clamp(u_occlusionStrength, 0.0, 1.0));
    }
    float hemi = 0.5 + 0.5 * N.y;
    vec3 ambient = (albedo * (u_ambientColor + mix(0.04, 0.12, hemi)) * (1.0 - metallic)
                 + F0 * (u_ambientColor * 0.5 + mix(0.03, 0.09, hemi))) * ao;
    vec3 emissive = pow(max(u_emissive, vec3(0.0)), vec3(2.2));
    if (u_hasEmissiveMap == 1) {
        vec2 euv = v_uv * u_emissiveUvTransform.xy + u_emissiveUvTransform.zw;
        emissive *= pow(max(texture(u_emissiveMap, euv).rgb, vec3(0.0)), vec3(2.2));
    }
    vec3 color = ambient + Lo + emissive * u_emissiveIntensity;
    color = acesTonemap(color);
    color = pow(color, vec3(1.0 / 2.2));
    fragColor = vec4(color, u_color.a * u_opacity * texel.a);
}
`;

// Depth-only pass for the directional shadow map.
export const SHADOW_DEPTH_VERTEX = `#version 300 es
precision highp float;

layout(location = 0) in vec3 a_position;

uniform mat4 u_modelMatrix;
uniform mat4 u_lightViewProj;

void main() {
    gl_Position = u_lightViewProj * u_modelMatrix * vec4(a_position, 1.0);
}
`;

export const SHADOW_DEPTH_FRAGMENT = `#version 300 es
precision highp float;

void main() {}
`;

// Shader source code collection
export const ShaderSources = {
  meshBasic: {
    vertex: MESH_BASIC_VERTEX,
    fragment: MESH_BASIC_FRAGMENT,
  },
  meshPhong: {
    vertex: MESH_PHONG_VERTEX,
    fragment: MESH_PHONG_FRAGMENT,
  },
  meshPbr: {
    vertex: MESH_PBR_VERTEX,
    fragment: MESH_PBR_FRAGMENT,
  },
  shadowDepth: {
    vertex: SHADOW_DEPTH_VERTEX,
    fragment: SHADOW_DEPTH_FRAGMENT,
  },
};
