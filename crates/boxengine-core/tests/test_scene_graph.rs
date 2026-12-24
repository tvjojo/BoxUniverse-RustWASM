//! Scene graph kernel tests (P1-B1/B2/B3/B4/B5).

use std::time::Instant;

use boxengine_core::{
    CameraComponent, EventMask, LightComponent, LightKind, MeshComponent, MeshType, NodeEvent,
    NodeMeta, SceneGraph, SceneGraphError,
};
use glam::{Quat, Vec3};

#[test]
fn nested_transforms_compose_parent_first() {
    let mut graph = SceneGraph::new();
    let root = graph.add_node(None, EventMask::NONE).unwrap();
    let child = graph.add_node(Some(root), EventMask::NONE).unwrap();
    let grandchild = graph.add_node(Some(child), EventMask::NONE).unwrap();

    graph.set_position(root, Vec3::new(10.0, 0.0, 0.0)).unwrap();
    graph.set_position(child, Vec3::new(0.0, 5.0, 0.0)).unwrap();
    graph
        .set_rotation(grandchild, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
        .unwrap();

    let updated = graph.update_world_transforms();
    assert_eq!(updated, 3, "all three nodes were dirty on the first pass");

    let world = graph.world_position(grandchild).unwrap();
    assert!((world - Vec3::new(10.0, 5.0, 0.0)).length() < 1e-5, "world {world:?}");

    // The grandchild's local +X points down world -Z after the parent chain.
    let rotated = graph.world_matrix(grandchild).unwrap().transform_vector3(Vec3::X);
    assert!((rotated - Vec3::new(0.0, 0.0, -1.0)).length() < 1e-5, "axis {rotated:?}");
}

#[test]
fn only_dirty_subtree_rebuilds() {
    let mut graph = SceneGraph::new();
    let root = graph.add_node(None, EventMask::NONE).unwrap();
    let a = graph.add_node(Some(root), EventMask::NONE).unwrap();
    let a_child = graph.add_node(Some(a), EventMask::NONE).unwrap();
    let b = graph.add_node(Some(root), EventMask::NONE).unwrap();

    graph.update_world_transforms();
    assert_eq!(graph.update_world_transforms(), 0, "second pass is a no-op");

    graph.set_position(a, Vec3::new(1.0, 0.0, 0.0)).unwrap();
    let updated = graph.update_world_transforms();
    assert_eq!(updated, 2, "only `a` and its child rebuild");

    let b_world = graph.world_matrix(b).unwrap();
    assert_eq!(b_world, glam::Mat4::IDENTITY, "sibling untouched");
    assert!((graph.world_position(a_child).unwrap().x - 1.0).abs() < 1e-6);
    let _ = b;
}

#[test]
fn stale_handles_are_rejected_after_removal() {
    let mut graph = SceneGraph::new();
    let node = graph.add_node(None, EventMask::NONE).unwrap();
    graph.remove_node(node).unwrap();

    assert_eq!(graph.set_position(node, Vec3::ONE), Err(SceneGraphError::InvalidNode));
    assert_eq!(graph.remove_node(node), Err(SceneGraphError::InvalidNode));
    assert!(graph.world_matrix(node).is_none());

    // The slot is reused by the next node, but the old id must stay dead.
    let fresh = graph.add_node(None, EventMask::NONE).unwrap();
    assert_eq!(fresh.index(), node.index());
    assert_ne!(fresh.generation(), node.generation());
    assert!(graph.world_matrix(node).is_none());
}

#[test]
fn reparenting_rejects_cycles() {
    let mut graph = SceneGraph::new();
    let root = graph.add_node(None, EventMask::NONE).unwrap();
    let a = graph.add_node(Some(root), EventMask::NONE).unwrap();
    let b = graph.add_node(Some(a), EventMask::NONE).unwrap();

    assert_eq!(graph.set_parent(a, Some(b)), Err(SceneGraphError::Cycle));
    assert_eq!(graph.set_parent(a, Some(a)), Err(SceneGraphError::Cycle));

    graph.set_parent(b, Some(root)).unwrap();
    graph.set_position(a, Vec3::X).unwrap();
    graph.set_position(b, Vec3::Y).unwrap();
    graph.update_world_transforms();
    // b moved under root, so it no longer inherits a's translation.
    assert!((graph.world_position(b).unwrap() - Vec3::Y).length() < 1e-5);
}

#[test]
fn removing_a_node_keeps_its_children_alive() {
    let mut graph = SceneGraph::new();
    let parent = graph.add_node(None, EventMask::NONE).unwrap();
    let child = graph.add_node(Some(parent), EventMask::NONE).unwrap();
    let grandchild = graph.add_node(Some(child), EventMask::NONE).unwrap();

    graph.set_position(parent, Vec3::new(3.0, 0.0, 0.0)).unwrap();
    graph.set_position(child, Vec3::new(0.0, 2.0, 0.0)).unwrap();
    graph.update_world_transforms();

    graph.remove_node(child).unwrap();

    // Grandchild is re-attached to the removed node's parent.
    assert_eq!(graph.node(grandchild).unwrap().parent(), Some(parent));
    assert_eq!(graph.reachable_count(), 2);
    graph.update_world_transforms();
    assert!(
        (graph.world_position(grandchild).unwrap() - Vec3::new(3.0, 0.0, 0.0)).length() < 1e-5,
        "grandchild inherits from its new parent"
    );
}

#[test]
fn meta_flags_round_trip() {
    let mut graph = SceneGraph::new();
    let node = graph.add_node(None, EventMask::NONE).unwrap();

    let defaults = *graph.node(node).unwrap().meta();
    assert!(defaults.visible);
    assert_eq!(defaults.layers, 1);
    assert_eq!(defaults.render_order, 0);
    assert!(defaults.frustum_culled);

    graph.set_visible(node, false).unwrap();
    graph.set_layers(node, 0b1010).unwrap();
    graph.set_render_order(node, -3).unwrap();
    graph.set_frustum_culled(node, false).unwrap();

    let meta = *graph.node(node).unwrap().meta();
    assert!(!meta.visible);
    assert_eq!(meta.layers, 0b1010);
    assert_eq!(meta.render_order, -3);
    assert!(!meta.frustum_culled);

    // Whole-struct overwrite works too.
    graph
        .set_meta(
            node,
            NodeMeta {
                visible: true,
                layers: 1,
                render_order: 7,
                frustum_culled: true,
            },
        )
        .unwrap();
    assert_eq!(graph.node(node).unwrap().meta().render_order, 7);
}

#[test]
fn components_attach_to_nodes() {
    let mut graph = SceneGraph::new();
    let mesh_node = graph.add_node(None, EventMask::NONE).unwrap();
    let light_node = graph.add_node(None, EventMask::NONE).unwrap();
    let camera_node = graph.add_node(None, EventMask::NONE).unwrap();

    graph
        .set_mesh(
            mesh_node,
            Some(MeshComponent {
                mesh_type: MeshType::Sphere,
                color: [0.2, 0.4, 0.6, 1.0],
            }),
        )
        .unwrap();
    graph
        .set_light(
            light_node,
            Some(LightComponent {
                kind: LightKind::Point,
                color: [1.0, 0.9, 0.8],
                intensity: 3.0,
            }),
        )
        .unwrap();
    graph
        .set_camera(
            camera_node,
            Some(CameraComponent {
                fov_degrees: 60.0,
                near: 0.5,
                far: 500.0,
            }),
        )
        .unwrap();

    assert_eq!(graph.node(mesh_node).unwrap().mesh().unwrap().mesh_type, MeshType::Sphere);
    assert_eq!(graph.node(light_node).unwrap().light().unwrap().kind, LightKind::Point);
    assert_eq!(graph.node(camera_node).unwrap().camera().unwrap().fov_degrees, 60.0);
    assert!(graph.node(mesh_node).unwrap().light().is_none());

    let meshes: Vec<_> = graph.mesh_nodes().map(|(_, mesh, _)| mesh.mesh_type).collect();
    assert_eq!(meshes, vec![MeshType::Sphere]);

    // Removing a component is explicit.
    graph.set_mesh(mesh_node, None).unwrap();
    assert!(graph.node(mesh_node).unwrap().mesh().is_none());
}

#[test]
fn camera_and_light_world_positions_follow_hierarchy() {
    let mut graph = SceneGraph::new();
    let rig = graph.add_node(None, EventMask::NONE).unwrap();
    let camera = graph.add_node(Some(rig), EventMask::NONE).unwrap();
    let light = graph.add_node(Some(rig), EventMask::NONE).unwrap();

    graph.set_position(rig, Vec3::new(0.0, 10.0, 0.0)).unwrap();
    graph
        .set_rotation(rig, Quat::from_rotation_y(std::f32::consts::FRAC_PI_2))
        .unwrap();
    graph.set_position(camera, Vec3::new(0.0, 0.0, 5.0)).unwrap();
    graph.set_position(light, Vec3::new(0.0, 3.0, 0.0)).unwrap();
    graph.update_world_transforms();

    let cam_world = graph.world_position(camera).unwrap();
    // rig yaw +90° maps local +Z to world +X.
    assert!((cam_world - Vec3::new(5.0, 10.0, 0.0)).length() < 1e-4, "{cam_world:?}");

    let light_world = graph.world_position(light).unwrap();
    assert!((light_world - Vec3::new(0.0, 13.0, 0.0)).length() < 1e-4, "{light_world:?}");

    // Moving the rig moves both without touching them.
    graph.set_position(rig, Vec3::new(1.0, 10.0, 0.0)).unwrap();
    graph.update_world_transforms();
    assert!((graph.world_position(camera).unwrap() - Vec3::new(6.0, 10.0, 0.0)).length() < 1e-4);
}

#[test]
fn events_dispatch_only_to_registered_nodes() {
    let mut graph = SceneGraph::new();

    // Unregistered parent: adding a child stays silent.
    let quiet = graph.add_node(None, EventMask::NONE).unwrap();
    let _ = graph.add_node(Some(quiet), EventMask::NONE).unwrap();
    assert!(graph.drain_events().is_empty());

    // Registered parent hears `Added`.
    let loud = graph.add_node(None, EventMask::ADDED).unwrap();
    let child = graph.add_node(Some(loud), EventMask::REMOVED).unwrap();
    let events = graph.drain_events();
    assert_eq!(events, vec![NodeEvent::Added { parent: loud, child }]);
    assert!(graph.drain_events().is_empty(), "queue drains");

    // Only the child registered for `Removed`.
    let other = graph.add_node(Some(loud), EventMask::NONE).unwrap();
    graph.drain_events();
    graph.remove_node(child).unwrap();
    assert_eq!(graph.drain_events(), vec![NodeEvent::Removed(child)]);

    graph.remove_node(other).unwrap();
    assert!(graph.drain_events().is_empty(), "unregistered removal is silent");
}

#[test]
fn before_render_dispatches_only_to_registered_nodes() {
    let mut graph = SceneGraph::new();
    let listening = graph.add_node(None, EventMask::BEFORE_RENDER).unwrap();
    let silent = graph.add_node(None, EventMask::NONE).unwrap();

    graph.dispatch_before_render();
    let events = graph.drain_events();
    assert_eq!(events, vec![NodeEvent::BeforeRender(listening)]);
    let _ = silent;

    graph.dispatch_before_render();
    assert_eq!(graph.drain_events().len(), 1, "fires every frame while registered");

    graph.set_listeners(listening, EventMask::NONE).unwrap();
    graph.dispatch_before_render();
    assert!(graph.drain_events().is_empty(), "deregistered node goes quiet");
}

#[test]
fn ten_thousand_nodes_update_within_budget() {
    let mut graph = SceneGraph::with_capacity(10_000);
    // Branching tree: 8-ary, depth-limited, ~10k nodes.
    let root = graph.add_node(None, EventMask::NONE).unwrap();
    let mut frontier = vec![root];
    let mut next = 1usize;
    while next < 10_000 {
        let mut new_frontier = Vec::new();
        for &parent in &frontier {
            for _ in 0..8 {
                if next >= 10_000 {
                    break;
                }
                let id = graph.add_node(Some(parent), EventMask::NONE).unwrap();
                new_frontier.push(id);
                next += 1;
            }
        }
        frontier = new_frontier;
        if frontier.is_empty() {
            break;
        }
    }
    assert_eq!(graph.len(), 10_000);

    let ids: Vec<_> = graph.iter().map(|(id, _)| id).collect();
    for (i, id) in ids.iter().enumerate() {
        graph
            .set_position(*id, Vec3::new((i % 100) as f32, (i % 37) as f32, 0.0))
            .unwrap();
    }
    graph.update_world_transforms();

    // Best-of-N: a single sample is at the mercy of whatever else the test
    // runner has in flight, and these bounds exist to catch order-of-
    // magnitude regressions, not to benchmark a loaded machine.
    const SAMPLES: usize = 10;
    let mut best_clean = f64::INFINITY;
    for _ in 0..SAMPLES {
        let started = Instant::now();
        let updated = graph.update_world_transforms();
        best_clean = best_clean.min(started.elapsed().as_secs_f64() * 1000.0);
        assert_eq!(updated, 0, "clean pass touches nothing");
    }
    println!("scene graph 10k clean pass: best={best_clean:.3}ms");
    assert!(
        best_clean < 1.5,
        "clean pass took {best_clean:.3}ms (gate: 1.5ms)"
    );

    // One root change must propagate through the whole tree.
    let any_root = graph.iter().next().unwrap().0;
    graph.set_position(any_root, Vec3::X).unwrap();
    graph.update_world_transforms(); // settle, so the sample below is one change

    let mut best_propagate = f64::INFINITY;
    let mut propagated = 0usize;
    for _ in 0..SAMPLES {
        // Re-mark the root so every sample does the same amount of work.
        graph.set_position(any_root, Vec3::X).unwrap();
        let started = Instant::now();
        propagated = graph.update_world_transforms();
        best_propagate = best_propagate.min(started.elapsed().as_secs_f64() * 1000.0);
    }
    println!("scene graph 10k propagate: best={best_propagate:.3}ms");
    assert_eq!(propagated, 10_000, "root change reaches every descendant");
    assert!(
        best_propagate < 10.0,
        "propagation took {best_propagate:.3}ms (loose CI ceiling; the 1.5ms \
         G1 gate is measured on a release build)"
    );
}

#[test]
fn revision_changes_only_on_mutations_not_on_transform_updates() {
    let mut graph = SceneGraph::new();
    let base = graph.revision();
    let node = graph.add_node(None, EventMask::NONE).unwrap();
    assert!(graph.revision() > base, "adding a node bumps the revision");

    graph.set_position(node, Vec3::X).unwrap();
    let after_position = graph.revision();
    assert!(after_position > base);

    // Rebuilding world matrices must not invalidate renderer caches.
    graph.update_world_transforms();
    graph.update_world_transforms();
    assert_eq!(graph.revision(), after_position);

    graph.set_visible(node, false).unwrap();
    assert!(graph.revision() > after_position, "meta changes bump it too");

    graph.remove_node(node).unwrap();
    assert!(graph.revision() > after_position);
}