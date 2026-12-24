//! Object pool for efficient entity allocation and recycling.
//!
//! Provides a pool that recycles entity IDs to avoid allocation overhead.
//!
//! # Example
//! ```no_run
//! use boxengine_ecs::pool::{EntityPool, PooledEntity, TypedPool};
//!
//! let mut pool = EntityPool::new();
//! let entity = pool.spawn();
//! pool.despawn(entity);
//! let recycled = pool.spawn(); // Reuses the despawned ID
//!
//! // Typed pool for component allocation
//! let mut typed = TypedPool::<String>::with_capacity(100);
//! let item = typed.alloc("hello".to_string());
//! typed.free(item);
//! ```

use crate::Entity;
use std::collections::VecDeque;

/// Entity pool that recycles entity IDs for efficient allocation.
pub struct EntityPool {
    free_entities: VecDeque<u64>,
    next_entity: u64,
    active_count: u64,
    peak_count: u64,
}

impl EntityPool {
    /// Creates a new empty entity pool.
    pub fn new() -> Self {
        Self {
            free_entities: VecDeque::new(),
            next_entity: 0,
            active_count: 0,
            peak_count: 0,
        }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            free_entities: VecDeque::with_capacity(capacity),
            next_entity: 0,
            active_count: 0,
            peak_count: 0,
        }
    }

    /// Spawns a new entity, recycling a despawned ID if available.
    pub fn spawn(&mut self) -> Entity {
        let id = self.free_entities.pop_front().unwrap_or_else(|| {
            let id = self.next_entity;
            self.next_entity += 1;
            id
        });

        self.active_count += 1;
        if self.active_count > self.peak_count {
            self.peak_count = self.active_count;
        }

        Entity::new(id as u32, 0)
    }

    /// Spawns multiple entities at once.
    pub fn spawn_batch(&mut self, count: usize) -> Vec<Entity> {
        (0..count).map(|_| self.spawn()).collect()
    }

    /// Despawns an entity, returning its ID to the free list.
    pub fn despawn(&mut self, entity: Entity) -> bool {
        if (entity.id as u64) >= self.next_entity && !self.free_entities.contains(&(entity.id as u64)) {
            return false;
        }

        if self.free_entities.contains(&(entity.id as u64)) {
            return false;
        }

        self.free_entities.push_back(entity.id as u64);
        self.active_count -= 1;
        true
    }

    /// Despawns multiple entities and returns the count of successfully despawned.
    pub fn despawn_batch(&mut self, entities: &[Entity]) -> usize {
        entities.iter().filter(|&&e| self.despawn(e)).count()
    }

    /// Returns whether an entity is currently active.
    pub fn is_active(&self, entity: Entity) -> bool {
        if entity.id as u64 >= self.next_entity {
            return false;
        }
        !self.free_entities.contains(&(entity.id as u64))
    }

    /// Returns the number of active entities.
    pub fn active_count(&self) -> u64 {
        self.active_count
    }

    /// Returns the peak number of simultaneously active entities.
    pub fn peak_count(&self) -> u64 {
        self.peak_count
    }

    pub fn free_count(&self) -> usize {
        self.free_entities.len()
    }

    /// Returns the total number of entities ever allocated.
    pub fn total_allocated(&self) -> u64 {
        self.next_entity
    }

    /// Returns the utilization ratio (active / total allocated).
    pub fn utilization(&self) -> f64 {
        if self.next_entity == 0 {
            0.0
        } else {
            self.active_count as f64 / self.next_entity as f64
        }
    }

    /// Compacts the pool by clearing the free list and reassigning IDs.
    pub fn compact(&mut self) {
        self.free_entities.clear();
        self.next_entity = self.active_count;
        self.free_entities.shrink_to_fit();
    }

    pub fn clear(&mut self) {
        self.free_entities.clear();
        self.next_entity = 0;
        self.active_count = 0;
    }

    pub fn shrink_to_fit(&mut self) {
        self.free_entities.shrink_to_fit();
    }

    /// Reserves capacity for additional free slots.
    pub fn reserve(&mut self, additional: usize) {
        self.free_entities.reserve(additional);
    }

    /// Iterates over all active entities.
    pub fn iter_active(&self) -> impl Iterator<Item = Entity> + '_ {
        (0..self.next_entity)
            .map(|id| Entity::new(id as u32, 0))
            .filter(move |&e| self.is_active(e))
    }
}

impl Default for EntityPool {
    fn default() -> Self {
        Self::new()
    }
}

/// RAII guard that despawns an entity when dropped.
pub struct PooledEntity<'a> {
    pool: &'a mut EntityPool,
    entity: Entity,
    active: bool,
}

impl<'a> PooledEntity<'a> {
    /// Spawns an entity and creates a guard that will despawn it on drop.
    pub fn new(pool: &'a mut EntityPool) -> Self {
        let entity = pool.spawn();
        Self {
            pool,
            entity,
            active: true,
        }
    }

    /// Returns the guarded entity.
    pub fn entity(&self) -> Entity {
        self.entity
    }

    /// Returns whether this guard is still active.
    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Manually despawns the entity before drop.
    pub fn release(mut self) {
        if self.active {
            self.pool.despawn(self.entity);
            self.active = false;
        }
    }
}

impl<'a> Drop for PooledEntity<'a> {
    fn drop(&mut self) {
        if self.active {
            self.pool.despawn(self.entity);
        }
    }
}

/// Typed object pool for allocating and recycling values of type T.
pub struct TypedPool<T> {
    items: Vec<Option<T>>,
    free_indices: VecDeque<usize>,
    next_index: usize,
}

impl<T> TypedPool<T> {
    /// Creates a new empty typed pool.
    pub fn new() -> Self {
        Self {
            items: Vec::new(),
            free_indices: VecDeque::new(),
            next_index: 0,
        }
    }

    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            items: Vec::with_capacity(capacity),
            free_indices: VecDeque::with_capacity(capacity),
            next_index: 0,
        }
    }

    /// Allocates a value and returns its index.
    pub fn alloc(&mut self, value: T) -> usize {
        let index = self.free_indices.pop_front().unwrap_or_else(|| {
            let idx = self.next_index;
            self.next_index += 1;
            idx
        });

        if index >= self.items.len() {
            self.items.resize_with(index + 1, || None);
        }

        self.items[index] = Some(value);
        index
    }

    /// Frees a slot and returns the value.
    pub fn free(&mut self, index: usize) -> Option<T> {
        if index < self.items.len() {
            let val = self.items[index].take();
            if val.is_some() {
                self.free_indices.push_back(index);
            }
            val
        } else {
            None
        }
    }

    /// Gets a reference to a value at the given index.
    pub fn get(&self, index: usize) -> Option<&T> {
        self.items.get(index).and_then(|v| v.as_ref())
    }

    /// Gets a mutable reference to a value at the given index.
    pub fn get_mut(&mut self, index: usize) -> Option<&mut T> {
        self.items.get_mut(index).and_then(|v| v.as_mut())
    }

    /// Returns the number of allocated values.
    pub fn active_count(&self) -> usize {
        self.items.iter().filter(|v| v.is_some()).count()
    }

    pub fn free_count(&self) -> usize {
        self.free_indices.len()
    }

    /// Returns the total capacity of the pool.
    pub fn total_capacity(&self) -> usize {
        self.items.len()
    }

    /// Iterates over all active values with their indices.
    pub fn iter_active(&self) -> impl Iterator<Item = (usize, &T)> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, v)| v.as_ref().map(|v| (i, v)))
    }

    /// Iterates over all active values mutably with their indices.
    pub fn iter_active_mut(&mut self) -> impl Iterator<Item = (usize, &mut T)> {
        self.items
            .iter_mut()
            .enumerate()
            .filter_map(|(i, v)| v.as_mut().map(|v| (i, v)))
    }

    pub fn clear(&mut self) {
        self.items.clear();
        self.free_indices.clear();
        self.next_index = 0;
    }

    pub fn shrink_to_fit(&mut self) {
        self.items.shrink_to_fit();
        self.free_indices.shrink_to_fit();
    }
}

impl<T> Default for TypedPool<T> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_entity_pool_new() {
        let pool = EntityPool::new();
        assert_eq!(pool.active_count(), 0);
        assert_eq!(pool.total_allocated(), 0);
    }

    #[test]
    fn test_entity_pool_spawn() {
        let mut pool = EntityPool::new();
        let e1 = pool.spawn();
        let e2 = pool.spawn();
        assert!(e1 != e2);
        assert_eq!(pool.active_count(), 2);
    }

    #[test]
    fn test_entity_pool_despawn() {
        let mut pool = EntityPool::new();
        let e = pool.spawn();
        assert!(pool.despawn(e));
        assert!(!pool.is_active(e));
        assert_eq!(pool.active_count(), 0);
    }

    #[test]
    fn test_entity_pool_recycle() {
        let mut pool = EntityPool::new();
        let e1 = pool.spawn();
        pool.despawn(e1);
        let e2 = pool.spawn();
        assert_eq!(e1, e2);
    }

    #[test]
    fn test_entity_pool_peak() {
        let mut pool = EntityPool::new();
        pool.spawn();
        let e2 = pool.spawn();
        assert_eq!(pool.peak_count(), 2);
        pool.despawn(e2);
        assert_eq!(pool.peak_count(), 2);
    }

    #[test]
    fn test_pooled_entity() {
        let mut pool = EntityPool::new();
        {
            let _guard = PooledEntity::new(&mut pool);
        }
        assert_eq!(pool.active_count(), 0);
    }

    #[test]
    fn test_entity_pool_double_despawn() {
        let mut pool = EntityPool::new();
        let e = pool.spawn();
        assert!(pool.despawn(e));
        assert!(!pool.despawn(e));
    }

    #[test]
    fn test_entity_pool_clear() {
        let mut pool = EntityPool::new();
        pool.spawn();
        pool.spawn();
        pool.clear();
        assert_eq!(pool.active_count(), 0);
        assert_eq!(pool.total_allocated(), 0);
    }

    #[test]
    fn test_entity_pool_with_capacity() {
        let pool = EntityPool::with_capacity(100);
        assert_eq!(pool.free_count(), 0);
    }

    #[test]
    fn test_spawn_batch() {
        let mut pool = EntityPool::new();
        let entities = pool.spawn_batch(10);
        assert_eq!(entities.len(), 10);
        assert_eq!(pool.active_count(), 10);
    }

    #[test]
    fn test_despawn_batch() {
        let mut pool = EntityPool::new();
        let entities = pool.spawn_batch(5);
        let despawned = pool.despawn_batch(&entities[0..3]);
        assert_eq!(despawned, 3);
        assert_eq!(pool.active_count(), 2);
    }

    #[test]
    fn test_utilization() {
        let mut pool = EntityPool::new();
        pool.spawn();
        pool.spawn();
        assert!((pool.utilization() - 1.0).abs() < 1e-6);
        let e = pool.spawn();
        pool.despawn(e);
        // 2 active out of 3 allocated = 2/3 utilization
        assert!((pool.utilization() - 2.0 / 3.0).abs() < 1e-6);
    }

    #[test]
    fn test_compact() {
        let mut pool = EntityPool::new();
        for _ in 0..100 {
            pool.spawn();
        }
        for i in 0..50 {
            pool.despawn(Entity::new(i, 0));
        }
        assert_eq!(pool.free_count(), 50);
        pool.compact();
        assert_eq!(pool.free_count(), 0);
        assert_eq!(pool.total_allocated(), 50);
    }

    #[test]
    fn test_iter_active() {
        let mut pool = EntityPool::new();
        let e1 = pool.spawn();
        let _e2 = pool.spawn();
        let _e3 = pool.spawn();
        pool.despawn(e1);
        let active: Vec<Entity> = pool.iter_active().collect();
        assert_eq!(active.len(), 2);
        assert!(!active.contains(&e1));
    }

    #[test]
    fn test_typed_pool_alloc_free() {
        let mut pool = TypedPool::new();
        let idx = pool.alloc(42);
        assert_eq!(pool.get(idx), Some(&42));
        assert_eq!(pool.active_count(), 1);
        assert_eq!(pool.free(idx), Some(42));
        assert_eq!(pool.active_count(), 0);
        assert_eq!(pool.free_count(), 1);
    }

    #[test]
    fn test_typed_pool_recycle() {
        let mut pool = TypedPool::new();
        let idx1 = pool.alloc("first".to_string());
        pool.free(idx1);
        let idx2 = pool.alloc("second".to_string());
        assert_eq!(idx1, idx2);
        assert_eq!(pool.get(idx2), Some(&"second".to_string()));
    }

    #[test]
    fn test_typed_pool_iter() {
        let mut pool = TypedPool::new();
        pool.alloc(10);
        pool.alloc(20);
        pool.alloc(30);
        let items: Vec<(usize, &i32)> = pool.iter_active().collect();
        assert_eq!(items.len(), 3);
    }

    #[test]
    fn test_typed_pool_clear() {
        let mut pool = TypedPool::new();
        pool.alloc(1);
        pool.alloc(2);
        pool.clear();
        assert_eq!(pool.active_count(), 0);
        assert_eq!(pool.total_capacity(), 0);
    }
}
