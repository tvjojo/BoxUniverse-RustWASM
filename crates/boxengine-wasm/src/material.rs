//! Material parameters, program keys and the shader program cache (P1-C5).
//!
//! Two ideas live here:
//!
//! * **[`ProgramKey`]** — a small bitset that fully describes a shader
//!   variant. Two materials that produce the same key share one compiled
//!   program, so adding a thousand rough red boxes never recompiles anything.
//! * **[`MaterialSoA`]** — materials stored struct-of-arrays so a batch of
//!   them can be uploaded to the GPU in one call instead of one call each.
//!
//! Everything in this module is pure Rust: the cache is generic over the
//! program type, so tests exercise the hit/miss accounting without a browser.

use std::collections::HashMap;

/// Shading model, ordered from cheapest to most expensive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub enum ShadeModel {
    /// Unlit: the fragment colour is the base colour.
    Basic,
    /// Lambert diffuse only (no specular).
    Lambert,
    /// Lambert + Blinn-Phong specular.
    #[default]
    Phong,
    /// Cook-Torrance microfacet (metallic / roughness).
    Standard,
}

impl ShadeModel {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "basic" | "unlit" => Some(Self::Basic),
            "lambert" | "diffuse" => Some(Self::Lambert),
            "phong" | "blinn" => Some(Self::Phong),
            "standard" | "pbr" | "physical" => Some(Self::Standard),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Basic => "basic",
            Self::Lambert => "lambert",
            Self::Phong => "phong",
            Self::Standard => "standard",
        }
    }

    /// Numeric id used as the shader's `SHADE` define.
    pub fn shader_id(self) -> u32 {
        match self {
            Self::Basic => 0,
            Self::Lambert => 1,
            Self::Phong => 2,
            Self::Standard => 3,
        }
    }
}

/// Bit layout of [`ProgramKey`].
const SHADE_SHIFT: u32 = 0;
const SHADE_MASK: u32 = 0b11;
const FLAG_EMISSIVE: u32 = 1 << 2;
const FLAG_ALPHA: u32 = 1 << 3;
const FLAG_VERTEX_COLOR: u32 = 1 << 4;
const FLAG_TEXTURED: u32 = 1 << 5;
const FLAG_SHADOW: u32 = 1 << 6;
/// The program is linked with `scene_vs_instanced` and reads the per-instance
/// tint varying (P3-1).
const FLAG_INSTANCED: u32 = 1 << 7;

/// Identity of a compiled shader program.
///
/// Materials with equal keys are guaranteed to compile to the same source, so
/// the key is exactly what a program cache hashes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ProgramKey(u32);

impl Default for ProgramKey {
    fn default() -> Self {
        Self::new(ShadeModel::Phong)
    }
}

impl ProgramKey {
    pub fn new(shade: ShadeModel) -> Self {
        Self(shade.shader_id() << SHADE_SHIFT)
    }

    pub fn shade(self) -> ShadeModel {
        match (self.0 >> SHADE_SHIFT) & SHADE_MASK {
            0 => ShadeModel::Basic,
            1 => ShadeModel::Lambert,
            2 => ShadeModel::Phong,
            _ => ShadeModel::Standard,
        }
    }

    pub fn with_emissive(mut self, enabled: bool) -> Self {
        self.set(FLAG_EMISSIVE, enabled);
        self
    }

    pub fn with_alpha(mut self, enabled: bool) -> Self {
        self.set(FLAG_ALPHA, enabled);
        self
    }

    pub fn with_vertex_color(mut self, enabled: bool) -> Self {
        self.set(FLAG_VERTEX_COLOR, enabled);
        self
    }

    pub fn with_texture(mut self, enabled: bool) -> Self {
        self.set(FLAG_TEXTURED, enabled);
        self
    }

    /// Whether this variant samples the shadow map (P1-D5).
    ///
    /// Shadow sampling is compiled into every scene variant and gated by
    /// runtime uniforms (`u_dir_shadow_enabled`, `u_light_shadow`), so the
    /// renderer now sets this bit on every program. It remains in the key so
    /// cache/sort semantics stay explicit.
    pub fn with_shadow(mut self, enabled: bool) -> Self {
        self.set(FLAG_SHADOW, enabled);
        self
    }

    /// Whether this variant draws GPU instances (P3-1).
    pub fn with_instanced(mut self, enabled: bool) -> Self {
        self.set(FLAG_INSTANCED, enabled);
        self
    }

    fn set(&mut self, flag: u32, enabled: bool) {
        if enabled {
            self.0 |= flag;
        } else {
            self.0 &= !flag;
        }
    }

    pub fn emissive(self) -> bool {
        self.0 & FLAG_EMISSIVE != 0
    }

    pub fn alpha(self) -> bool {
        self.0 & FLAG_ALPHA != 0
    }

    pub fn vertex_color(self) -> bool {
        self.0 & FLAG_VERTEX_COLOR != 0
    }

    pub fn textured(self) -> bool {
        self.0 & FLAG_TEXTURED != 0
    }

    pub fn shadow(self) -> bool {
        self.0 & FLAG_SHADOW != 0
    }

    /// Whether the program is linked against the instanced vertex shader.
    pub fn instanced(self) -> bool {
        self.0 & FLAG_INSTANCED != 0
    }

    /// Raw bits, useful as a stable identifier in reports.
    pub fn bits(self) -> u32 {
        self.0
    }

    /// The `#define` block this key needs prepended to the fragment source.
    pub fn defines(self) -> String {
        format!(
            "#define SHADE {}\n#define USE_EMISSIVE {}\n#define USE_ALPHA {}\n#define USE_VERTEX_COLOR {}\n#define USE_TEXTURE {}\n#define USE_SHADOW {}\n#define USE_INSTANCED {}\n",
            self.shade().shader_id(),
            self.emissive() as u32,
            self.alpha() as u32,
            self.vertex_color() as u32,
            self.textured() as u32,
            self.shadow() as u32,
            self.instanced() as u32,
        )
    }
}

/// Full material description; [`MaterialParams::program_key`] collapses it
/// into the variant it needs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MaterialParams {
    /// Linear RGBA; alpha only matters when the key has the alpha flag.
    pub base_color: [f32; 4],
    pub emissive: [f32; 3],
    /// 0 = dielectric, 1 = metal (Standard model only).
    pub metallic: f32,
    /// 0 = mirror, 1 = matte (Standard model only).
    pub roughness: f32,
    /// Blinn-Phong exponent (Phong model only).
    pub shininess: f32,
    pub shade: ShadeModel,
    pub textured: bool,
    /// True when an emissive texture map is bound (forces the emissive
    /// shader variant even if the scalar emissive factor is zero).
    pub emissive_textured: bool,
}

impl Default for MaterialParams {
    fn default() -> Self {
        Self {
            base_color: [1.0, 1.0, 1.0, 1.0],
            emissive: [0.0, 0.0, 0.0],
            metallic: 0.0,
            roughness: 0.5,
            shininess: 32.0,
            shade: ShadeModel::Phong,
            textured: false,
            emissive_textured: false,
        }
    }
}

impl MaterialParams {
    pub fn program_key(&self) -> ProgramKey {
        let mut key = ProgramKey::new(self.shade);
        let emissive = self.emissive_textured || self.emissive.iter().any(|&c| c > 0.0);
        key = key.with_emissive(emissive);
        key = key.with_alpha(self.base_color[3] < 0.999);
        key = key.with_texture(self.textured);
        key
    }

    /// Clamp parameters into ranges the shader can actually use.
    pub fn sanitised(mut self) -> Self {
        self.metallic = self.metallic.clamp(0.0, 1.0);
        self.roughness = self.roughness.clamp(0.045, 1.0); // 0 makes GGX NaN
        self.shininess = self.shininess.clamp(1.0, 512.0);
        for c in self.base_color.iter_mut() {
            *c = c.clamp(0.0, 1.0);
        }
        for c in self.emissive.iter_mut() {
            *c = c.max(0.0);
        }
        self
    }
}

/// Counters a program cache reports for the spike / capability report.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheStats {
    /// Times a key already had a compiled program.
    pub hits: u32,
    /// Times a key had to be compiled.
    pub misses: u32,
}

impl CacheStats {
    /// Miss ratio in 0..1; `0.0` when nothing has been requested yet.
    pub fn miss_ratio(&self) -> f64 {
        let total = (self.hits + self.misses) as f64;
        if total == 0.0 {
            0.0
        } else {
            self.misses as f64 / total
        }
    }
}

/// Key → compiled program map with hit/miss accounting.
///
/// Generic over the key and the program type so the (browser-only)
/// `WebGlProgram` wrapper and plain test doubles share the exact same
/// bookkeeping code.
#[derive(Debug)]
pub struct ProgramCache<K, T> {
    entries: HashMap<K, T>,
    stats: CacheStats,
}

impl<K, T> ProgramCache<K, T>
where
    K: std::hash::Hash + Eq + Copy,
{
    pub fn new() -> Self {
        Self {
            entries: HashMap::new(),
            stats: CacheStats::default(),
        }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: HashMap::with_capacity(capacity),
            stats: CacheStats::default(),
        }
    }

    /// Return the cached program for `key`, compiling it on a miss.
    ///
    /// A compile error is propagated and **not** cached, so the next call can
    /// retry (useful after the caller fixes its shader source).
    pub fn get_or_insert_with(
        &mut self,
        key: K,
        compile: impl FnOnce(K) -> Result<T, String>,
    ) -> Result<&T, String> {
        if self.entries.contains_key(&key) {
            self.stats.hits += 1;
            return Ok(&self.entries[&key]);
        }
        let program = compile(key)?;
        self.stats.misses += 1;
        Ok(self.entries.entry(key).or_insert(program))
    }

    pub fn get(&self, key: K) -> Option<&T> {
        self.entries.get(&key)
    }

    /// Every key currently cached (used by `dispose` to free GPU objects).
    pub fn keys(&self) -> impl Iterator<Item = &K> {
        self.entries.keys()
    }

    pub fn contains(&self, key: K) -> bool {
        self.entries.contains_key(&key)
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn stats(&self) -> CacheStats {
        self.stats
    }

    /// Drop every program (the caller is responsible for deleting GPU
    /// objects); counters are kept so totals stay meaningful across a reload.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

impl<K, T> Default for ProgramCache<K, T>
where
    K: std::hash::Hash + Eq + Copy,
{
    fn default() -> Self {
        Self::new()
    }
}

/// Materials packed as struct-of-arrays for batched upload (P1-C5).
///
/// Field `i` of every array describes material `i`, so a frame with `n`
/// materials uploads `n` contiguous runs instead of making `n` calls.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MaterialSoA {
    pub keys: Vec<ProgramKey>,
    pub base_color: Vec<[f32; 4]>,
    pub emissive: Vec<[f32; 3]>,
    /// `(metallic, roughness, shininess, 0)` packed per material.
    pub scalar: Vec<[f32; 4]>,
}

impl MaterialSoA {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            keys: Vec::with_capacity(capacity),
            base_color: Vec::with_capacity(capacity),
            emissive: Vec::with_capacity(capacity),
            scalar: Vec::with_capacity(capacity),
        }
    }

    pub fn push(&mut self, material: &MaterialParams) {
        let material = material.sanitised();
        self.keys.push(material.program_key());
        self.base_color.push(material.base_color);
        self.emissive.push(material.emissive);
        self.scalar.push([
            material.metallic,
            material.roughness,
            material.shininess,
            0.0,
        ]);
    }

    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    /// Every array must describe the same number of materials.
    pub fn is_consistent(&self) -> bool {
        let n = self.keys.len();
        self.base_color.len() == n && self.emissive.len() == n && self.scalar.len() == n
    }

    pub fn clear(&mut self) {
        self.keys.clear();
        self.base_color.clear();
        self.emissive.clear();
        self.scalar.clear();
    }

    /// Distinct shader variants this batch needs (what the cache must hold).
    pub fn distinct_keys(&self) -> Vec<ProgramKey> {
        let mut keys = self.keys.clone();
        keys.sort_unstable();
        keys.dedup();
        keys
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shade_models_round_trip_through_names() {
        for model in [
            ShadeModel::Basic,
            ShadeModel::Lambert,
            ShadeModel::Phong,
            ShadeModel::Standard,
        ] {
            assert_eq!(ShadeModel::parse(model.as_str()), Some(model));
        }
        assert_eq!(ShadeModel::parse("pbr"), Some(ShadeModel::Standard));
        assert_eq!(ShadeModel::parse("gouraud"), None);
        assert_eq!(ShadeModel::parse(""), None);
    }

    #[test]
    fn shade_ids_are_dense_and_ordered() {
        assert_eq!(ShadeModel::Basic.shader_id(), 0);
        assert_eq!(ShadeModel::Lambert.shader_id(), 1);
        assert_eq!(ShadeModel::Phong.shader_id(), 2);
        assert_eq!(ShadeModel::Standard.shader_id(), 3);
    }

    #[test]
    fn program_keys_differ_per_variant_and_match_on_flags() {
        let a = ProgramKey::new(ShadeModel::Phong);
        let b = ProgramKey::new(ShadeModel::Lambert);
        assert_ne!(a, b, "shade model must change the key");

        let with_emissive = a.with_emissive(true);
        assert_ne!(a, with_emissive, "emissive must change the key");
        assert!(with_emissive.emissive());
        assert!(!a.emissive());

        // Round trip through the flag setters.
        let rebuilt = ProgramKey::new(ShadeModel::Phong)
            .with_emissive(true)
            .with_alpha(true)
            .with_texture(true)
            .with_instanced(true);
        assert_eq!(rebuilt.emissive(), true);
        assert_eq!(rebuilt.alpha(), true);
        assert_eq!(rebuilt.textured(), true);
        assert_eq!(rebuilt.instanced(), true);
        assert_eq!(rebuilt.shade(), ShadeModel::Phong);
        assert_ne!(
            rebuilt,
            rebuilt.with_instanced(false),
            "the instanced bit must change the key"
        );

        // Clearing a flag returns to the original key.
        assert_eq!(
            rebuilt
                .with_emissive(false)
                .with_alpha(false)
                .with_texture(false)
                .with_instanced(false),
            a
        );
    }

    #[test]
    fn equal_params_produce_equal_keys() {
        let first = MaterialParams {
            base_color: [0.8, 0.2, 0.1, 1.0],
            roughness: 0.4,
            ..MaterialParams::default()
        };
        let second = MaterialParams {
            base_color: [0.1, 0.9, 0.3, 1.0],
            roughness: 0.9,
            ..MaterialParams::default()
        };
        // Colour and roughness live in uniforms, not in the program.
        assert_eq!(first.program_key(), second.program_key());

        let textured = MaterialParams {
            textured: true,
            ..first
        };
        assert_ne!(first.program_key(), textured.program_key());
    }

    #[test]
    fn emissive_and_alpha_toggle_the_key() {
        let plain = MaterialParams::default();
        let glow = MaterialParams {
            emissive: [1.0, 0.5, 0.0],
            ..MaterialParams::default()
        };
        let transparent = MaterialParams {
            base_color: [1.0, 1.0, 1.0, 0.5],
            ..MaterialParams::default()
        };

        assert!(!plain.program_key().emissive());
        assert!(glow.program_key().emissive());
        assert!(!plain.program_key().alpha());
        assert!(transparent.program_key().alpha());
    }

    #[test]
    fn sanitised_clamps_into_shader_safe_ranges() {
        let material = MaterialParams {
            metallic: 5.0,
            roughness: 0.0,
            shininess: 10_000.0,
            base_color: [2.0, -1.0, 0.5, 4.0],
            emissive: [-3.0, 1.0, 0.0],
            ..MaterialParams::default()
        }
        .sanitised();

        assert_eq!(material.metallic, 1.0);
        assert_eq!(material.roughness, 0.045, "roughness 0 makes the GGX term NaN");
        assert_eq!(material.shininess, 512.0);
        assert_eq!(material.base_color, [1.0, 0.0, 0.5, 1.0]);
        assert_eq!(material.emissive, [0.0, 1.0, 0.0]);
    }

    #[test]
    fn defines_block_covers_every_flag() {
        let key = ProgramKey::new(ShadeModel::Standard)
            .with_emissive(true)
            .with_alpha(true)
            .with_vertex_color(true)
            .with_texture(true);
        let defines = key.defines();
        assert!(defines.contains("#define SHADE 3"), "{defines}");
        assert!(defines.contains("#define USE_EMISSIVE 1"));
        assert!(defines.contains("#define USE_ALPHA 1"));
        assert!(defines.contains("#define USE_VERTEX_COLOR 1"));
        assert!(defines.contains("#define USE_TEXTURE 1"));
        // Every line must be a preprocessor directive (valid GLSL prefix).
        for line in defines.lines() {
            assert!(line.starts_with("#define "), "unexpected line {line}");
        }
    }

    #[test]
    fn cache_counts_hits_and_misses() {
        let mut cache: ProgramCache<ProgramKey, u32> = ProgramCache::new();
        let key = ProgramKey::new(ShadeModel::Phong);

        assert!(cache.is_empty());
        assert_eq!(cache.stats(), CacheStats::default());

        cache.get_or_insert_with(key, |_| Ok(10)).unwrap();
        assert_eq!(cache.stats().misses, 1);
        assert_eq!(cache.stats().hits, 0);

        cache.get_or_insert_with(key, |_| Ok(20)).unwrap();
        assert_eq!(cache.stats().hits, 1, "second request must hit the cache");
        assert_eq!(cache.stats().misses, 1);
        assert_eq!(cache.len(), 1);

        // A different shade compiles again.
        let other = ProgramKey::new(ShadeModel::Lambert);
        cache.get_or_insert_with(other, |_| Ok(30)).unwrap();
        assert_eq!(cache.stats().misses, 2);
        assert_eq!(cache.len(), 2);
        assert_eq!(*cache.get(key).unwrap(), 10, "cached value must be untouched");
    }

    #[test]
    fn cache_miss_ratio_is_zero_before_any_use() {
        assert_eq!(CacheStats::default().miss_ratio(), 0.0);
        let stats = CacheStats { hits: 3, misses: 1 };
        assert!((stats.miss_ratio() - 0.25).abs() < 1e-12);
    }

    #[test]
    fn failed_compiles_are_not_cached_and_do_not_count() {
        let mut cache: ProgramCache<ProgramKey, u32> = ProgramCache::new();
        let key = ProgramKey::new(ShadeModel::Standard);

        let result = cache.get_or_insert_with(key, |_| Err("boom".to_string()));
        assert_eq!(result.unwrap_err(), "boom");
        assert_eq!(cache.stats().misses, 0, "a failure must not count as a miss");
        assert!(!cache.contains(key));

        // The next call retries and succeeds.
        cache.get_or_insert_with(key, |_| Ok(7)).unwrap();
        assert_eq!(cache.stats().misses, 1);
        assert_eq!(*cache.get(key).unwrap(), 7);
    }

    #[test]
    fn cache_holds_one_program_per_distinct_variant() {
        let mut cache: ProgramCache<ProgramKey, &'static str> = ProgramCache::new();
        let materials = [
            MaterialParams::default(),
            MaterialParams {
                base_color: [1.0, 0.0, 0.0, 1.0],
                ..MaterialParams::default()
            },
            MaterialParams {
                shade: ShadeModel::Lambert,
                ..MaterialParams::default()
            },
            MaterialParams {
                shade: ShadeModel::Standard,
                roughness: 0.2,
                ..MaterialParams::default()
            },
            MaterialParams {
                shade: ShadeModel::Basic,
                ..MaterialParams::default()
            },
        ];

        for material in &materials {
            let key = material.program_key();
            cache.get_or_insert_with(key, |_| Ok("program")).unwrap();
        }

        assert_eq!(cache.len(), 4, "colours share a program; only shades differ");
        assert_eq!(cache.stats().misses, 4);
        assert_eq!(cache.stats().hits, 1, "the second white/red Phong hit");
    }

    #[test]
    fn soa_push_keeps_arrays_aligned() {
        let mut soa = MaterialSoA::with_capacity(4);
        assert!(soa.is_empty());
        assert!(soa.is_consistent());

        soa.push(&MaterialParams::default());
        soa.push(&MaterialParams {
            base_color: [0.5, 0.5, 0.5, 1.0],
            shade: ShadeModel::Lambert,
            ..MaterialParams::default()
        });
        soa.push(&MaterialParams {
            roughness: 0.0, // sanitised up to the floor
            metallic: 2.0,  // sanitised down to 1
            ..MaterialParams::default()
        });

        assert_eq!(soa.len(), 3);
        assert!(soa.is_consistent());
        assert_eq!(soa.scalar[2][1], 0.045, "roughness clamped on the way in");
        assert_eq!(soa.scalar[2][0], 1.0, "metallic clamped on the way in");
        assert_eq!(soa.keys[1], ShadeModel::Lambert.into_key());
    }

    #[test]
    fn soa_reports_the_variants_a_batch_needs() {
        let mut soa = MaterialSoA::default();
        for shade in [
            ShadeModel::Phong,
            ShadeModel::Phong,
            ShadeModel::Lambert,
            ShadeModel::Basic,
            ShadeModel::Phong,
        ] {
            soa.push(&MaterialParams {
                shade,
                ..MaterialParams::default()
            });
        }

        let distinct = soa.distinct_keys();
        assert_eq!(distinct.len(), 3, "Phong/Lambert/Basic");
        assert_eq!(soa.len(), 5);
        assert!(soa.is_consistent());

        soa.clear();
        assert!(soa.is_empty());
        assert!(soa.is_consistent());
    }
}

impl ShadeModel {
    /// Convenience for tests: the key this shade produces with defaults.
    #[cfg(test)]
    fn into_key(self) -> ProgramKey {
        ProgramKey::new(self)
    }
}
