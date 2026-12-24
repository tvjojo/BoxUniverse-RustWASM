//! Generational handles + slot arena (P1-A2/A3).
//!
//! A raw `usize` index is not a safe reference: after `remove(i)` a later
//! `insert` can reuse slot `i`, so a stale index silently aliases a different
//! object. A [`Handle`] pairs the slot index with a generation counter that is
//! bumped on every removal; [`Arena::get`] rejects mismatched generations.
//!
//! `Arena` is deliberately small and allocation-stable: removed values leave
//! their slot in place (so `Vec` capacity is reused), and the free list is a
//! `Vec<u32>` rather than linked pointers.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU32, Ordering};

/// Arena ids start at 1 and are never 0; 0 is reserved for "no arena".
static NEXT_ARENA_ID: AtomicU32 = AtomicU32::new(1);

/// Stable reference to a value inside an [`Arena`].
///
/// `T` only appears in `PhantomData`, so copying/hashing/comparing a handle
/// never requires `T: Clone/Hash/Eq`.
pub struct Handle<T> {
    index: u32,
    generation: u32,
    arena: u32,
    _marker: PhantomData<fn() -> T>,
}

impl<T> Handle<T> {
    /// Slot index (stable until the arena grows past `u32::MAX` slots).
    pub fn index(self) -> u32 {
        self.index
    }

    /// Generation that was current when the handle was issued.
    pub fn generation(self) -> u32 {
        self.generation
    }

    /// Arena that issued the handle (guards against cross-arena aliasing).
    pub fn arena(self) -> u32 {
        self.arena
    }
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Handle<T> {}

impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
            && self.generation == other.generation
            && self.arena == other.arena
    }
}

impl<T> Eq for Handle<T> {}

impl<T> Hash for Handle<T> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.arena.hash(state);
        self.index.hash(state);
        self.generation.hash(state);
    }
}

impl<T> fmt::Debug for Handle<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handle")
            .field("arena", &self.arena)
            .field("index", &self.index)
            .field("generation", &self.generation)
            .finish()
    }
}

struct Slot<T> {
    generation: u32,
    value: Option<T>,
}

/// Slot arena with generation-checked handles.
pub struct Arena<T> {
    arena: u32,
    slots: Vec<Slot<T>>,
    free: Vec<u32>,
    len: usize,
}

impl<T> Arena<T> {
    pub fn new() -> Self {
        Self::with_capacity(0)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        let mut arena = NEXT_ARENA_ID.fetch_add(1, Ordering::Relaxed);
        if arena == 0 {
            // Only reachable after 2^32 arenas; skip 0 so a zeroed handle can
            // never look valid.
            arena = NEXT_ARENA_ID.fetch_add(1, Ordering::Relaxed);
        }
        Self {
            arena,
            slots: Vec::with_capacity(capacity),
            free: Vec::with_capacity(capacity),
            len: 0,
        }
    }

    /// Insert a value, reusing a free slot when possible.
    pub fn insert(&mut self, value: T) -> Handle<T> {
        if let Some(index) = self.free.pop() {
            let slot = &mut self.slots[index as usize];
            debug_assert!(slot.value.is_none(), "free slot must be empty");
            slot.value = Some(value);
            self.len += 1;
            return Handle {
                index,
                generation: slot.generation,
                arena: self.arena,
                _marker: PhantomData,
            };
        }

        let index = self.slots.len() as u32;
        assert!(index != u32::MAX, "arena exhausted");
        self.slots.push(Slot {
            generation: 1,
            value: Some(value),
        });
        self.len += 1;
        Handle {
            index,
            generation: 1,
            arena: self.arena,
            _marker: PhantomData,
        }
    }

    /// Remove a live value. Returns `None` for stale or foreign handles.
    pub fn remove(&mut self, handle: Handle<T>) -> Option<T> {
        if handle.arena != self.arena {
            return None;
        }
        let slot = self.slots.get_mut(handle.index as usize)?;
        if slot.generation != handle.generation {
            return None;
        }
        let value = slot.value.take()?;
        slot.generation = next_generation(slot.generation);
        self.free.push(handle.index);
        self.len -= 1;
        Some(value)
    }

    pub fn get(&self, handle: Handle<T>) -> Option<&T> {
        if handle.arena != self.arena {
            return None;
        }
        let slot = self.slots.get(handle.index as usize)?;
        if slot.generation != handle.generation {
            return None;
        }
        slot.value.as_ref()
    }

    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T> {
        if handle.arena != self.arena {
            return None;
        }
        let slot = self.slots.get_mut(handle.index as usize)?;
        if slot.generation != handle.generation {
            return None;
        }
        slot.value.as_mut()
    }

    pub fn contains(&self, handle: Handle<T>) -> bool {
        self.get(handle).is_some()
    }

    /// Number of live values.
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Number of allocated slots (live + free), i.e. the reuse pool size.
    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    /// Iterate live values together with their handles.
    pub fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T)> {
        self.slots.iter().enumerate().filter_map(|(index, slot)| {
            slot.value.as_ref().map(|value| {
                (
                    Handle {
                        index: index as u32,
                        generation: slot.generation,
                        arena: self.arena,
                        _marker: PhantomData,
                    },
                    value,
                )
            })
        })
    }

    /// Mutable variant of [`Arena::iter`].
    pub fn iter_mut(&mut self) -> impl Iterator<Item = (Handle<T>, &mut T)> {
        self.slots.iter_mut().enumerate().filter_map(|(index, slot)| {
            let generation = slot.generation;
            slot.value.as_mut().map(|value| {
                (
                    Handle {
                        index: index as u32,
                        generation,
                        arena: self.arena,
                        _marker: PhantomData,
                    },
                    value,
                )
            })
        })
    }

    /// Remove every value. All previously issued handles become stale,
    /// including handles to slots that are reused later.
    pub fn clear(&mut self) {
        self.free.clear();
        for (index, slot) in self.slots.iter_mut().enumerate() {
            if slot.value.take().is_some() {
                // A live slot did not bump its generation on removal, so do it
                // here. Already-free slots were bumped when they were removed.
                slot.generation = next_generation(slot.generation);
            }
            self.free.push(index as u32);
        }
        self.len = 0;
    }
}

impl<T> Default for Arena<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> fmt::Debug for Arena<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Arena")
            .field("len", &self.len)
            .field("slots", &self.capacity())
            .finish()
    }
}

/// Wrap to 1 instead of 0; generation 0 is never issued.
fn next_generation(generation: u32) -> u32 {
    let next = generation.wrapping_add(1);
    if next == 0 {
        1
    } else {
        next
    }
}
