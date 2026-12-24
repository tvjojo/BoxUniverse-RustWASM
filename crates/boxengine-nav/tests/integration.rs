// Ported from BoxUniverse (Apache-2.0, same authors), 2026-12-13; copied verbatim, crate paths rewritten.
use glam::Vec3;
use boxengine_nav::pathfinding::PathGrid;
use boxengine_nav::{
    NavManager, NavMeshAgent, NavMeshAreaType, NavMeshBuilder, NavMeshObstacle, ObstacleShape, PathfindingSystem,
};

#[test]
fn test_navmesh_generation_single_polygon() {
    let navmesh = NavMeshBuilder::new()
        .add_polygon(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(0.0, 0.0, 2.0),
            ],
            NavMeshAreaType::Walkable,
        )
        .build();
    assert_eq!(navmesh.polygons.len(), 1);
    assert!((navmesh.polygons[0].area - 4.0).abs() < 0.01);
}

#[test]
fn test_navmesh_generation_connected() {
    let navmesh = NavMeshBuilder::new()
        .add_polygon(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(0.0, 0.0, 2.0),
            ],
            NavMeshAreaType::Walkable,
        )
        .add_polygon(
            vec![
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(4.0, 0.0, 0.0),
                Vec3::new(4.0, 0.0, 2.0),
                Vec3::new(2.0, 0.0, 2.0),
            ],
            NavMeshAreaType::Walkable,
        )
        .connect(0, 1)
        .build();
    assert!(navmesh.polygons[0].connections.contains(&1));
    assert!(navmesh.polygons[1].connections.contains(&0));
}

#[test]
fn test_pathfinding_simple() {
    let navmesh = NavMeshBuilder::new()
        .add_polygon(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(0.0, 0.0, 2.0),
            ],
            NavMeshAreaType::Walkable,
        )
        .add_polygon(
            vec![
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(4.0, 0.0, 0.0),
                Vec3::new(4.0, 0.0, 2.0),
                Vec3::new(2.0, 0.0, 2.0),
            ],
            NavMeshAreaType::Walkable,
        )
        .connect(0, 1)
        .build();
    let mut system = PathfindingSystem::new();
    system.set_navmesh(navmesh);
    let path = system
        .find_path(Vec3::new(1.0, 0.0, 1.0), Vec3::new(3.0, 0.0, 1.0))
        .unwrap();
    assert!(path.is_valid());
    assert!(path.waypoints.len() >= 2);
}

#[test]
fn test_pathfinding_same_polygon() {
    let navmesh = NavMeshBuilder::new()
        .add_polygon(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(10.0, 0.0, 0.0),
                Vec3::new(10.0, 0.0, 10.0),
                Vec3::new(0.0, 0.0, 10.0),
            ],
            NavMeshAreaType::Walkable,
        )
        .build();
    let mut system = PathfindingSystem::new();
    system.set_navmesh(navmesh);
    let path = system
        .find_path(Vec3::new(2.0, 0.0, 2.0), Vec3::new(8.0, 0.0, 8.0))
        .unwrap();
    assert!(path.is_valid());
    assert_eq!(path.waypoints.len(), 2);
}

#[test]
fn test_pathfinding_not_walkable() {
    let navmesh = NavMeshBuilder::new()
        .add_polygon(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(0.0, 0.0, 2.0),
            ],
            NavMeshAreaType::Walkable,
        )
        .add_polygon(
            vec![
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(4.0, 0.0, 0.0),
                Vec3::new(4.0, 0.0, 2.0),
                Vec3::new(2.0, 0.0, 2.0),
            ],
            NavMeshAreaType::NotWalkable,
        )
        .connect(0, 1)
        .build();
    let mut system = PathfindingSystem::new();
    system.set_navmesh(navmesh);
    let result = system.find_path(Vec3::new(1.0, 0.0, 1.0), Vec3::new(3.0, 0.0, 1.0));
    assert!(result.is_err());
}

#[test]
fn test_agent_management_add_remove() {
    let mut manager = NavManager::new();
    let e = boxengine_ecs::Entity::new(1, 0);
    manager.add_agent(e, NavMeshAgent::new());
    assert_eq!(manager.agent_count(), 1);
    manager.remove_agent(e);
    assert_eq!(manager.agent_count(), 0);
}

#[test]
fn test_agent_management_set_destination() {
    let mut manager = NavManager::new();
    let navmesh = NavMeshBuilder::new()
        .add_polygon(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(10.0, 0.0, 0.0),
                Vec3::new(10.0, 0.0, 10.0),
                Vec3::new(0.0, 0.0, 10.0),
            ],
            NavMeshAreaType::Walkable,
        )
        .build();
    manager.set_navmesh(navmesh);
    let e = boxengine_ecs::Entity::new(1, 0);
    manager.add_agent(e, NavMeshAgent::new());
    manager
        .set_agent_destination(e, Vec3::new(8.0, 0.0, 8.0), Vec3::new(1.0, 0.0, 1.0))
        .unwrap();
    assert!(manager.get_agent(e).unwrap().has_path());
}

#[test]
fn test_obstacle_management() {
    let mut manager = NavManager::new();
    let e = boxengine_ecs::Entity::new(1, 0);
    let obstacle = NavMeshObstacle {
        shape: ObstacleShape::Box {
            size: Vec3::new(2.0, 1.0, 2.0),
        },
        carving: true,
        ..Default::default()
    };
    manager.add_obstacle(e, obstacle);
    assert_eq!(manager.obstacle_count(), 1);
    let removed = manager.remove_obstacle(e);
    assert!(removed.is_some());
    assert_eq!(manager.obstacle_count(), 0);
}

#[test]
fn test_area_type_costs() {
    assert_eq!(NavMeshAreaType::Walkable.cost(), 1.0);
    assert_eq!(NavMeshAreaType::Jump.cost(), 2.0);
    assert!(NavMeshAreaType::NotWalkable.cost().is_infinite());
    assert_eq!(NavMeshAreaType::Custom(5).cost(), 5.0);
}

#[test]
fn test_grid_pathfinding() {
    let grid = PathGrid::new(10, 10);
    let path = grid.find_path(0, 0, 9, 0);
    assert!(path.is_some());
    let path = path.unwrap();
    assert_eq!(path.len(), 10);
}

#[test]
fn test_grid_pathfinding_around_wall() {
    let mut grid = PathGrid::new(10, 10);
    for y in 0..10 {
        if y != 5 {
            grid.set_walkable(5, y, false);
        }
    }
    let path = grid.find_path(0, 0, 9, 0);
    assert!(path.is_some());
}

#[test]
fn test_grid_no_path() {
    let mut grid = PathGrid::new(10, 10);
    for y in 0..10 {
        grid.set_walkable(5, y, false);
    }
    let path = grid.find_path(0, 0, 6, 0);
    assert!(path.is_none());
}
