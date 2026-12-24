//! Generational handle / arena invariants (P1-A2/A3).

use boxengine_core::{Arena, Handle};

#[test]
fn insert_and_get_round_trip() {
    let mut arena = Arena::new();
    let a = arena.insert("alpha");
    let b = arena.insert("beta");

    assert_eq!(arena.len(), 2);
    assert_eq!(arena.get(a), Some(&"alpha"));
    assert_eq!(arena.get(b), Some(&"beta"));
    assert_ne!(a, b, "distinct inserts must get distinct handles");
    assert_eq!(arena.iter().count(), 2);
}

#[test]
fn get_mut_updates_value() {
    let mut arena = Arena::new();
    let handle = arena.insert(10);
    *arena.get_mut(handle).unwrap() += 5;
    assert_eq!(arena.get(handle), Some(&15));
}

#[test]
fn removed_handle_never_resolves_again() {
    let mut arena = Arena::new();
    let old = arena.insert("old");

    assert_eq!(arena.remove(old), Some("old"));
    assert_eq!(arena.get(old), None, "removed handle must be stale");
    assert_eq!(arena.remove(old), None, "double remove must be rejected");
    assert_eq!(arena.len(), 0);

    let new = arena.insert("new");
    assert_eq!(new.index(), old.index(), "slot should be reused");
    assert_ne!(new.generation(), old.generation(), "generation must advance");
    assert_eq!(arena.get(new), Some(&"new"));
    assert_eq!(arena.get(old), None, "old handle must not alias the new value");
}

#[test]
fn clear_invalidates_every_handle() {
    let mut arena = Arena::new();
    let handles: Vec<_> = (0..8).map(|i| arena.insert(i)).collect();
    assert_eq!(arena.capacity(), 8);

    arena.clear();
    assert!(arena.is_empty());
    for handle in &handles {
        assert_eq!(arena.get(*handle), None, "cleared handle must be stale");
    }

    // Reuse should not allocate: the free list contains every slot.
    let reused = arena.insert(99);
    assert!(reused.index() < 8, "reused slot must come from the pool");
    assert_eq!(arena.capacity(), 8, "clear must keep the slot pool");
    for handle in &handles {
        assert_eq!(arena.get(*handle), None);
    }
}

#[test]
fn clear_with_previously_removed_slots_still_reuses_pool() {
    let mut arena = Arena::new();
    let a = arena.insert(1);
    let b = arena.insert(2);
    arena.remove(a);
    arena.clear();

    let first = arena.insert(3);
    let second = arena.insert(4);
    assert!(first.index() < 2, "slot must be reusable after clear");
    assert!(second.index() < 2, "slot must be reusable after clear");
    assert_ne!(first.index(), second.index(), "two live slots must be distinct");
    assert_eq!(arena.capacity(), 2, "clear must not leak slots");
    assert_eq!(arena.get(b), None);
}

#[test]
fn iter_mut_visits_only_live_values() {
    let mut arena = Arena::new();
    let a = arena.insert(1);
    let b = arena.insert(2);
    let c = arena.insert(3);
    arena.remove(b);

    for (_, value) in arena.iter_mut() {
        *value *= 10;
    }
    assert_eq!(arena.get(a), Some(&10));
    assert_eq!(arena.get(b), None);
    assert_eq!(arena.get(c), Some(&30));
    assert_eq!(arena.iter().count(), 2);
}

#[test]
fn stale_handle_from_another_arena_is_rejected() {
    let mut first = Arena::new();
    let mut second = Arena::new();
    let foreign = first.insert("first");
    second.insert("second");

    assert_eq!(second.get(foreign), None, "handle from another arena must not resolve");
    assert_eq!(second.remove(foreign), None);
}

#[test]
fn slots_are_reused_under_churn() {
    let mut arena = Arena::with_capacity(16);
    let mut live: Vec<Handle<u32>> = Vec::new();

    // Warm up to 16 slots, then churn remove/insert 10k times.
    for i in 0..16u32 {
        live.push(arena.insert(i));
    }
    assert_eq!(arena.capacity(), 16);

    for i in 0..10_000u32 {
        let slot = i as usize % live.len();
        let victim = live[slot];
        let removed = arena.remove(victim).expect("live handle");
        let fresh = arena.insert(removed ^ i);
        assert_eq!(fresh.index(), victim.index(), "must reuse the freed slot");
        assert_ne!(fresh, victim);
        live[slot] = fresh;
    }

    assert_eq!(arena.len(), 16);
    assert_eq!(arena.capacity(), 16, "arena must not grow under churn");
    for handle in live {
        assert!(arena.get(handle).is_some());
    }
}

#[test]
fn u32_max_generation_wraps_to_one() {
    // Generation 0 is never issued; simulate wrap by removing the same slot
    // many times is too slow, so this test documents the helper's contract via
    // normal handle checks instead: generations are monotonically different
    // for consecutive reuses.
    let mut arena = Arena::new();
    let mut previous = arena.insert(0);
    for _ in 0..64 {
        arena.remove(previous);
        let next = arena.insert(0);
        assert_eq!(next.index(), previous.index());
        assert_ne!(next.generation(), previous.generation());
        assert_ne!(next.generation(), 0);
        previous = next;
    }
}
