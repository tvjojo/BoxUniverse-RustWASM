//! Spike 1 — JS↔Rust batched transform commit.
//!
//! Gate (plan §3.4 / G0): committing and updating 10k nodes must take
//! **≤ 1.5 ms**. The strict number is reported below; the assertion uses a
//! deliberately loose bound so CI does not flake on a loaded runner while still
//! catching an order-of-magnitude regression (the failure mode that would
//! invalidate the "full Rust kernel" architecture).

use boxengine_wasm::{build_chain, build_tree, SceneGraph, FLOATS_PER_NODE, ROOT};
use glam::{Quat, Vec3};
use std::time::Instant;

const NODE_COUNT: usize = 10_000;

/// Fill `buffer` with `count` records that translate each node by `(0, i, 0)`.
fn fill_records(buffer: &mut [f32], count: usize) {
    for i in 0..count {
        SceneGraph::write_record(
            buffer,
            i,
            i as u32,
            Vec3::new(0.0, i as f32, 0.0),
            Quat::IDENTITY,
            Vec3::ONE,
        );
    }
}

#[test]
fn batch_commit_marks_every_supplied_node_dirty() {
    let mut graph = build_chain(NODE_COUNT);
    assert_eq!(graph.len(), NODE_COUNT);

    let mut buffer = vec![0.0f32; NODE_COUNT * FLOATS_PER_NODE];
    fill_records(&mut buffer, NODE_COUNT);

    let committed = graph.apply_transform_batch(&buffer);
    assert_eq!(committed, NODE_COUNT, "every record must be applied");
    assert_eq!(graph.last_batch_nodes(), NODE_COUNT);

    graph.update_world_transforms();
    assert_eq!(
        graph.last_updated_nodes(),
        NODE_COUNT,
        "every node must rebuild its world matrix after a full commit"
    );
}

#[test]
fn batch_commit_computes_correct_world_matrices_for_a_chain() {
    // 4-deep chain, each node translated +1 on Y in local space.
    let mut graph = build_chain(4);
    let mut buffer = vec![0.0f32; 4 * FLOATS_PER_NODE];
    for i in 0..4 {
        SceneGraph::write_record(
            &mut buffer,
            i,
            i as u32,
            Vec3::new(0.0, 1.0, 0.0),
            Quat::IDENTITY,
            Vec3::ONE,
        );
    }

    graph.apply_transform_batch(&buffer);
    graph.update_world_transforms();

    for i in 0..4u32 {
        let world = graph.world_matrix(i);
        let y = world.w_axis.y;
        assert!(
            (y - (i + 1) as f32).abs() < 1e-4,
            "node {i} world y = {y}, expected {}",
            i + 1
        );
    }
}

#[test]
fn batch_commit_ignores_unknown_ids_and_partial_records() {
    let mut graph = build_chain(4);
    let mut buffer = vec![0.0f32; 4 * FLOATS_PER_NODE];
    fill_records(&mut buffer, 4);

    // Out-of-range id in the middle, plus a truncated trailing record.
    SceneGraph::write_record(
        &mut buffer,
        1,
        9_999_999,
        Vec3::ZERO,
        Quat::IDENTITY,
        Vec3::ONE,
    );
    let truncated = &buffer[..buffer.len() - 3];

    let committed = graph.apply_transform_batch(truncated);
    assert_eq!(
        committed, 2,
        "record 0 and record 2 are valid; record 1 has an unknown id and \
         record 3 is truncated"
    );
    graph.update_world_transforms();
}

#[test]
fn partial_update_only_touches_dirty_subtree() {
    // root -> a -> b, plus an unrelated root.
    let mut graph = SceneGraph::with_capacity(4);
    let root = graph.add_node(ROOT).unwrap();
    let a = graph.add_node(root).unwrap();
    let b = graph.add_node(a).unwrap();
    let other = graph.add_node(ROOT).unwrap();

    // Clear the initial dirty flags so only the batch below is counted.
    graph.update_world_transforms();
    assert_eq!(graph.last_updated_nodes(), 4, "first pass settles everything");

    let mut buffer = vec![0.0f32; FLOATS_PER_NODE];
    SceneGraph::write_record(
        &mut buffer,
        0,
        a,
        Vec3::new(5.0, 0.0, 0.0),
        Quat::IDENTITY,
        Vec3::ONE,
    );

    graph.apply_transform_batch(&buffer);
    graph.update_world_transforms();

    // `a` and its child `b` changed; `root` and `other` did not.
    assert_eq!(graph.last_updated_nodes(), 2);
    assert_ne!(graph.world_matrix(a), glam::Mat4::IDENTITY);
    assert_ne!(graph.world_matrix(b), glam::Mat4::IDENTITY);
    assert_eq!(graph.world_matrix(other), glam::Mat4::IDENTITY);

    // And the child's world matrix carries the parent's translation.
    assert!((graph.world_matrix(b).w_axis.x - 5.0).abs() < 1e-5);
}

#[test]
fn second_commit_of_same_data_is_cheap_but_still_correct() {
    let mut graph = build_chain(NODE_COUNT);
    let mut buffer = vec![0.0f32; NODE_COUNT * FLOATS_PER_NODE];
    fill_records(&mut buffer, NODE_COUNT);

    graph.apply_transform_batch(&buffer);
    graph.update_world_transforms();

    let before = graph.world_matrix((NODE_COUNT - 1) as u32);

    // Re-commit identical data: the dirty flags must be set again and the
    // world matrices recomputed (idempotent).
    graph.apply_transform_batch(&buffer);
    graph.update_world_transforms();
    let after = graph.world_matrix((NODE_COUNT - 1) as u32);

    assert_eq!(before, after, "re-committing identical data must be idempotent");
}

/// The G0 gate measurement: 10k-node commit + world-matrix update.
///
/// Prints the measured time so the number lands in the spike report, and
/// asserts a loose ceiling (10 ms) to catch catastrophic regressions without
/// making CI flaky. The reported value is what goes into docs/spikes/001.
#[test]
fn gate_10k_commit_and_update_stays_within_budget() {
    let mut graph = build_tree(NODE_COUNT, 8);
    assert_eq!(graph.len(), NODE_COUNT);

    let mut buffer = vec![0.0f32; NODE_COUNT * FLOATS_PER_NODE];
    for i in 0..NODE_COUNT {
        SceneGraph::write_record(
            &mut buffer,
            i,
            i as u32,
            Vec3::new((i % 100) as f32 * 0.1, (i % 37) as f32 * 0.2, 0.0),
            Quat::from_rotation_y((i % 64) as f32 * 0.1),
            Vec3::ONE,
        );
    }

    // Warm up so the first-touch page faults do not land in the sample.
    graph.apply_transform_batch(&buffer);
    graph.update_world_transforms();

    const SAMPLES: usize = 20;
    let mut best = f64::INFINITY;
    let mut total = 0.0f64;

    for sample in 0..SAMPLES {
        let started = Instant::now();
        let committed = graph.apply_transform_batch(&buffer);
        graph.update_world_transforms();
        let elapsed = started.elapsed().as_secs_f64() * 1000.0;

        assert_eq!(committed, NODE_COUNT, "sample {sample} lost records");
        total += elapsed;
        best = best.min(elapsed);
    }

    let mean = total / SAMPLES as f64;
    let updated = graph.last_updated_nodes();

    println!(
        "boundary 10k: best={best:.3}ms mean={mean:.3}ms updated={updated} \
         (gate: ≤1.5ms, loose CI ceiling: 10ms)"
    );

    assert!(
        best < 10.0,
        "10k commit+update took {best:.3}ms; the batched-boundary design has \
         regressed by an order of magnitude"
    );
}

/// Same measurement for a deep chain, where parent propagation dominates.
#[test]
fn deep_chain_commit_and_update_stays_within_budget() {
    let mut graph = build_chain(NODE_COUNT);
    let mut buffer = vec![0.0f32; NODE_COUNT * FLOATS_PER_NODE];
    fill_records(&mut buffer, NODE_COUNT);

    graph.apply_transform_batch(&buffer);
    graph.update_world_transforms();

    // Best-of-N so a concurrent test cannot make this flake (the bound is an
    // order-of-magnitude guard, not a benchmark).
    const SAMPLES: usize = 10;
    let mut best = f64::INFINITY;
    for _ in 0..SAMPLES {
        let started = Instant::now();
        graph.apply_transform_batch(&buffer);
        graph.update_world_transforms();
        best = best.min(started.elapsed().as_secs_f64() * 1000.0);
    }

    println!("boundary chain 10k: best={best:.3}ms");
    assert!(best < 10.0, "chain 10k took {best:.3}ms");
    assert_eq!(graph.last_updated_nodes(), NODE_COUNT);
}
