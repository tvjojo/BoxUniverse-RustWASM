//! > **Ported from BoxUniverse** (`boxuniverse-ecs`, Apache-2.0, same authors), 2026-12-13.
//! >
//! > This is the wasm-friendly subset: the generational [`Entity`] handle and the
//! > pools in [`pool`]. The full archetype storage, systems and rayon scheduler of
//! > the upstream crate are native-only and are **not** ported. `pool.rs` is
//! > copied verbatim; only crate paths were rewritten.
//! >
//! > Porting rules: `docs/plan/2026-12-WEB-PORT-AND-MCP.md` §3.2.

/// Object pool for efficient entity allocation and recycling.
pub mod pool;

pub use pool::{EntityPool, PooledEntity, TypedPool};

/// Entity handle with generation counter to prevent ABA problems.
///
/// An entity is a lightweight identifier composed of an `id` (index) and a
/// `generation` counter. When an entity is destroyed, its `generation` is
/// incremented, invalidating old handles.
///
/// # Examples
///
/// ```
/// use boxengine_ecs::Entity;
///
/// let e1 = Entity::new(0, 0);
/// let e2 = Entity::new(0, 1);
/// assert_ne!(e1, e2); // same id, different generation
/// assert_eq!(e1.raw_id(), 0);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Entity {
    pub id: u32,
    pub generation: u32,
}

impl Entity {
    /// 用原始 id + 世代号构造（常用快捷方式）。
    pub fn new(id: u32, generation: u32) -> Self {
        Self { id, generation }
    }

    /// 从旧 u64 创建（generation = 0），仅供向后兼容。
    pub fn from_raw(raw: u64) -> Self {
        Self {
            id: raw as u32,
            generation: 0,
        }
    }

    /// 原始 id（低 32 位）。
    #[inline]
    pub fn raw_id(&self) -> u64 {
        self.id as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_id_different_generation_is_a_different_entity() {
        let e1 = Entity::new(0, 0);
        let e2 = Entity::new(0, 1);
        assert_ne!(e1, e2);
        assert_eq!(e1.raw_id(), 0);
    }

    #[test]
    fn from_raw_keeps_low_32_bits_and_zero_generation() {
        let e = Entity::from_raw(0x1_0000_0005);
        assert_eq!(e.id, 5);
        assert_eq!(e.generation, 0);
        assert_eq!(e.raw_id(), 5);
    }
}
