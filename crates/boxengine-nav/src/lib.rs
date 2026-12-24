//! > **Ported from BoxUniverse** (`boxuniverse-nav`, Apache-2.0, same authors), 2026-12-13.
//! > Source logic is copied verbatim. Changes: crate paths rewritten (`boxuniverse_nav` → `boxengine_nav`), `boxuniverse_ecs::Entity` → `boxengine_ecs::Entity`, `boxuniverse_math::Vec3` → `glam::Vec3`, and `std::time::Instant` replaced by the telemetry shim in `telemetry.rs` (`elapsed_us == 0` on wasm32 means "not measured", because that target has no `Instant`). The comparison table below was reworded to name the upstream `boxuniverse-physics` as not ported (upstream `Cargo.toml` lists it as a dependency, but no source file uses it; it was not carried over).
//! > Porting rules: `docs/plan/2026-12-WEB-PORT-AND-MCP.md` §3.2.

//! # BoxUniverse Navigation System
//!
//! Polygon-based navigation and pathfinding: NavMesh generation, A* pathfinding,
//! and navigation agents (Unity-style NavMesh workflow).
//!
//! ## Two NavMesh systems in the workspace (do not merge)
//!
//! | Crate | Model | When to use |
//! |-------|--------|-------------|
//! | **BoxUniverse's `boxuniverse-physics`** (`navmesh` module; **not ported** — this repo's `boxengine-physics` is a different crate) | Grid / voxel cells (`NavCell`) | Character-adjacent grid navigation, dynamic obstacles, simple links |
//! | **This crate (`boxengine-nav`)** | Polygon NavMesh (`NavMeshPolygon`) | Higher-level pathfinding, area costs, agents & obstacles manager |
//!
//! Physics navmesh is grid/voxel based for character navigation; this crate is
//! polygon NavMesh for higher-level pathfinding. They share similar *names*
//! (`NavMesh`, agents, obstacles) but different types and APIs — pick one per
//! feature; do not treat them as interchangeable.

use boxengine_ecs::Entity;
use glam::Vec3;
use serde::{Deserialize, Serialize};

mod telemetry;
pub mod elevation;
pub mod navmesh;
pub mod pathfinding;
pub mod tiled;
pub use elevation::{CliffEdge, CliffSide, ElevationError, ElevationGrid};
use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum NavError {
    #[error("NavMesh not found")]
    NavMeshNotFound,
    #[error("No path found from {0:?} to {1:?}")]
    NoPathFound(Vec3, Vec3),
    #[error("Agent not found: {0:?}")]
    AgentNotFound(Entity),
    #[error("Invalid NavMesh: {0}")]
    InvalidNavMesh(String),
}

pub type NavResult<T> = Result<T, NavError>;

/// Navigation mesh polygon
#[derive(Debug, Clone)]
pub struct NavMeshPolygon {
    /// Polygon vertices (in world space)
    pub vertices: Vec<Vec3>,
    /// Polygon center
    pub center: Vec3,
    /// Polygon area
    pub area: f32,
    /// Area type (for cost calculation)
    pub area_type: NavMeshAreaType,
    /// Connected polygon indices
    pub connections: Vec<usize>,
}

impl NavMeshPolygon {
    /// Create a new polygon from vertices
    pub fn new(vertices: Vec<Vec3>, area_type: NavMeshAreaType) -> Self {
        let center = if vertices.is_empty() {
            Vec3::ZERO
        } else {
            let sum: Vec3 = vertices.iter().copied().fold(Vec3::ZERO, |a, b| a + b);
            sum / vertices.len() as f32
        };

        let area = Self::calculate_area(&vertices);

        Self {
            vertices,
            center,
            area,
            area_type,
            connections: Vec::new(),
        }
    }

    /// Calculate polygon area (2D projection on XZ plane)
    fn calculate_area(vertices: &[Vec3]) -> f32 {
        if vertices.len() < 3 {
            return 0.0;
        }

        let mut area = 0.0;
        let n = vertices.len();
        for i in 0..n {
            let j = (i + 1) % n;
            area += vertices[i].x * vertices[j].z;
            area -= vertices[j].x * vertices[i].z;
        }
        (area / 2.0).abs()
    }

    /// Check if a point is inside the polygon (2D projection on XZ plane)
    pub fn contains_point(&self, point: Vec3) -> bool {
        if self.vertices.len() < 3 {
            return false;
        }

        let mut inside = false;
        let n = self.vertices.len();
        let mut j = n - 1;

        for i in 0..n {
            let vi = self.vertices[i];
            let vj = self.vertices[j];

            if ((vi.z > point.z) != (vj.z > point.z))
                && (point.x < (vj.x - vi.x) * (point.z - vi.z) / (vj.z - vi.z) + vi.x)
            {
                inside = !inside;
            }
            j = i;
        }

        inside
    }

    /// Get the closest point on the polygon to a given point
    pub fn closest_point(&self, point: Vec3) -> Vec3 {
        if self.vertices.is_empty() {
            return point;
        }

        // Project point onto polygon plane (XZ)
        let mut closest = self.vertices[0];
        let mut min_dist_sq = (closest - point).length_squared();

        for &v in &self.vertices[1..] {
            let dist_sq = (v - point).length_squared();
            if dist_sq < min_dist_sq {
                min_dist_sq = dist_sq;
                closest = v;
            }
        }

        // Check edges for closer points
        let n = self.vertices.len();
        for i in 0..n {
            let j = (i + 1) % n;
            let edge_point = Self::closest_point_on_segment(point, self.vertices[i], self.vertices[j]);
            let dist_sq = (edge_point - point).length_squared();
            if dist_sq < min_dist_sq {
                min_dist_sq = dist_sq;
                closest = edge_point;
            }
        }

        closest
    }

    /// Get the closest point on a line segment to a given point
    fn closest_point_on_segment(point: Vec3, a: Vec3, b: Vec3) -> Vec3 {
        let ab = b - a;
        let ap = point - a;
        let t = (ap.dot(ab) / ab.length_squared()).clamp(0.0, 1.0);
        a + ab * t
    }
}

/// Navigation mesh area types
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum NavMeshAreaType {
    /// Walkable area (default cost)
    #[default]
    Walkable,
    /// Non-walkable area (impassable)
    NotWalkable,
    /// Jump area (higher cost)
    Jump,
    /// Custom area with specified cost
    Custom(u32),
}

impl NavMeshAreaType {
    /// Get the cost multiplier for this area type
    pub fn cost(&self) -> f32 {
        match self {
            Self::Walkable => 1.0,
            Self::NotWalkable => f32::INFINITY,
            Self::Jump => 2.0,
            Self::Custom(cost) => *cost as f32,
        }
    }
}

/// Navigation mesh
#[derive(Debug, Clone)]
pub struct NavMesh {
    /// All polygons in the mesh
    pub polygons: Vec<NavMeshPolygon>,
    /// Area cost multipliers
    pub area_costs: HashMap<NavMeshAreaType, f32>,
    /// Agent radius used for generation
    pub agent_radius: f32,
    /// Agent height used for generation
    pub agent_height: f32,
    /// Maximum slope angle (degrees)
    pub max_slope: f32,
}

impl Default for NavMesh {
    fn default() -> Self {
        Self {
            polygons: Vec::new(),
            area_costs: HashMap::new(),
            agent_radius: 0.5,
            agent_height: 2.0,
            max_slope: 45.0,
        }
    }
}

impl NavMesh {
    /// Create a new empty NavMesh
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a polygon to the NavMesh
    pub fn add_polygon(&mut self, polygon: NavMeshPolygon) -> usize {
        let index = self.polygons.len();
        self.polygons.push(polygon);
        index
    }

    /// Connect two polygons
    pub fn connect_polygons(&mut self, a: usize, b: usize) {
        if a < self.polygons.len() && b < self.polygons.len() {
            if !self.polygons[a].connections.contains(&b) {
                self.polygons[a].connections.push(b);
            }
            if !self.polygons[b].connections.contains(&a) {
                self.polygons[b].connections.push(a);
            }
        }
    }

    /// Find the polygon containing a point
    pub fn find_polygon(&self, point: Vec3) -> Option<usize> {
        self.polygons.iter().position(|p| p.contains_point(point))
    }

    /// Get the closest point on the NavMesh to a given point
    pub fn closest_point(&self, point: Vec3) -> Option<Vec3> {
        self.polygons.iter().map(|p| p.closest_point(point)).min_by(|a, b| {
            let da = (*a - point).length_squared();
            let db = (*b - point).length_squared();
            da.partial_cmp(&db).unwrap_or(Ordering::Equal)
        })
    }

    /// Get the cost to traverse a polygon
    pub fn polygon_cost(&self, polygon_index: usize) -> f32 {
        if let Some(polygon) = self.polygons.get(polygon_index) {
            let base_cost = polygon.area_type.cost();
            let area_cost = self.area_costs.get(&polygon.area_type).copied().unwrap_or(1.0);
            base_cost * area_cost
        } else {
            f32::INFINITY
        }
    }
}

/// A* pathfinding node
#[derive(Debug, Clone)]
struct PathNode {
    polygon_index: usize,
    g_cost: f32,
    h_cost: f32,
    #[allow(dead_code)]
    parent: Option<usize>,
}

impl PathNode {
    fn f_cost(&self) -> f32 {
        self.g_cost + self.h_cost
    }
}

impl PartialEq for PathNode {
    fn eq(&self, other: &Self) -> bool {
        self.polygon_index == other.polygon_index
    }
}

impl Eq for PathNode {}

impl PartialOrd for PathNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for PathNode {
    fn cmp(&self, other: &Self) -> Ordering {
        // Reverse ordering for min-heap
        other.f_cost().partial_cmp(&self.f_cost()).unwrap_or(Ordering::Equal)
    }
}

/// Pathfinding result
#[derive(Debug, Clone)]
pub struct Path {
    /// Waypoints in the path
    pub waypoints: Vec<Vec3>,
    /// Total path length
    pub length: f32,
    /// Polygon indices in the path
    pub polygon_indices: Vec<usize>,
}

impl Path {
    /// Create an empty path
    pub fn empty() -> Self {
        Self {
            waypoints: Vec::new(),
            length: 0.0,
            polygon_indices: Vec::new(),
        }
    }

    /// Check if the path is valid
    pub fn is_valid(&self) -> bool {
        !self.waypoints.is_empty()
    }

    /// Get the next waypoint
    pub fn next_waypoint(&self) -> Option<Vec3> {
        self.waypoints.first().copied()
    }

    /// Consume the next waypoint
    pub fn consume_waypoint(&mut self) -> Option<Vec3> {
        if self.waypoints.is_empty() {
            None
        } else {
            Some(self.waypoints.remove(0))
        }
    }
}

/// Pathfinding system
#[derive(Debug)]
pub struct PathfindingSystem {
    /// Navigation mesh
    navmesh: Option<NavMesh>,
}

impl Default for PathfindingSystem {
    fn default() -> Self {
        Self::new()
    }
}

impl PathfindingSystem {
    /// Create a new pathfinding system
    pub fn new() -> Self {
        Self { navmesh: None }
    }

    /// Set the navigation mesh
    pub fn set_navmesh(&mut self, navmesh: NavMesh) {
        self.navmesh = Some(navmesh);
    }

    /// Get the navigation mesh
    pub fn navmesh(&self) -> Option<&NavMesh> {
        self.navmesh.as_ref()
    }

    /// Find a path from start to end using A*
    pub fn find_path(&self, start: Vec3, end: Vec3) -> NavResult<Path> {
        let navmesh = self.navmesh.as_ref().ok_or(NavError::NavMeshNotFound)?;

        // Find start and end polygons
        let start_poly = navmesh.find_polygon(start).ok_or(NavError::NoPathFound(start, end))?;
        let end_poly = navmesh.find_polygon(end).ok_or(NavError::NoPathFound(start, end))?;

        // Same polygon - direct path
        if start_poly == end_poly {
            return Ok(Path {
                waypoints: vec![start, end],
                length: (end - start).length(),
                polygon_indices: vec![start_poly],
            });
        }

        // A* search
        let mut open_set = BinaryHeap::new();
        let mut closed_set = HashSet::new();
        let mut came_from: HashMap<usize, usize> = HashMap::new();
        let mut g_scores: HashMap<usize, f32> = HashMap::new();

        let start_node = PathNode {
            polygon_index: start_poly,
            g_cost: 0.0,
            h_cost: (navmesh.polygons[start_poly].center - navmesh.polygons[end_poly].center).length(),
            parent: None,
        };

        open_set.push(start_node);
        g_scores.insert(start_poly, 0.0);

        while let Some(current) = open_set.pop() {
            if current.polygon_index == end_poly {
                // Reconstruct path
                let mut path_indices = vec![end_poly];
                let mut current_idx = end_poly;
                while let Some(&parent) = came_from.get(&current_idx) {
                    path_indices.push(parent);
                    current_idx = parent;
                }
                path_indices.reverse();

                // Generate waypoints using funnel algorithm (simplified)
                let mut waypoints = vec![start];
                for &idx in &path_indices[1..] {
                    waypoints.push(navmesh.polygons[idx].center);
                }
                waypoints.push(end);

                // Calculate path length
                let mut length = 0.0;
                for i in 1..waypoints.len() {
                    length += (waypoints[i] - waypoints[i - 1]).length();
                }

                return Ok(Path {
                    waypoints,
                    length,
                    polygon_indices: path_indices,
                });
            }

            if closed_set.contains(&current.polygon_index) {
                continue;
            }
            closed_set.insert(current.polygon_index);

            let current_poly = &navmesh.polygons[current.polygon_index];
            for &neighbor_idx in &current_poly.connections {
                if closed_set.contains(&neighbor_idx) {
                    continue;
                }

                let neighbor_poly = &navmesh.polygons[neighbor_idx];
                let edge_cost =
                    (current_poly.center - neighbor_poly.center).length() * navmesh.polygon_cost(neighbor_idx);
                let tentative_g = current.g_cost + edge_cost;

                let current_g = g_scores.get(&neighbor_idx).copied().unwrap_or(f32::INFINITY);
                if tentative_g < current_g {
                    came_from.insert(neighbor_idx, current.polygon_index);
                    g_scores.insert(neighbor_idx, tentative_g);

                    let h_cost = (neighbor_poly.center - navmesh.polygons[end_poly].center).length();
                    open_set.push(PathNode {
                        polygon_index: neighbor_idx,
                        g_cost: tentative_g,
                        h_cost,
                        parent: Some(current.polygon_index),
                    });
                }
            }
        }

        Err(NavError::NoPathFound(start, end))
    }
}

/// Navigation agent component
#[derive(Debug, Clone)]
pub struct NavMeshAgent {
    /// Destination position
    pub destination: Vec3,
    /// Current speed
    pub speed: f32,
    /// Maximum speed
    pub max_speed: f32,
    /// Acceleration
    pub acceleration: f32,
    /// Angular speed (degrees per second)
    pub angular_speed: f32,
    /// Stopping distance
    pub stopping_distance: f32,
    /// Auto-braking
    pub auto_braking: bool,
    /// Current path
    pub path: Option<Path>,
    /// Current waypoint index
    pub current_waypoint: usize,
    /// Whether the agent is active
    pub is_active: bool,
    /// Agent radius
    pub radius: f32,
    /// Agent height
    pub height: f32,
    /// Avoidance priority (lower = higher priority)
    pub avoidance_priority: i32,
}

impl Default for NavMeshAgent {
    fn default() -> Self {
        Self {
            destination: Vec3::ZERO,
            speed: 3.5,
            max_speed: 3.5,
            acceleration: 8.0,
            angular_speed: 120.0,
            stopping_distance: 0.1,
            auto_braking: true,
            path: None,
            current_waypoint: 0,
            is_active: true,
            radius: 0.5,
            height: 2.0,
            avoidance_priority: 50,
        }
    }
}

impl NavMeshAgent {
    /// Create a new navigation agent
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the destination
    pub fn set_destination(&mut self, destination: Vec3) {
        self.destination = destination;
        self.path = None;
        self.current_waypoint = 0;
    }

    /// Check if the agent has reached its destination
    pub fn has_reached_destination(&self, position: Vec3) -> bool {
        (position - self.destination).length() <= self.stopping_distance
    }

    /// Check if the agent has a valid path
    pub fn has_path(&self) -> bool {
        self.path.as_ref().is_some_and(|p| p.is_valid())
    }

    /// Get the remaining distance to the destination
    pub fn remaining_distance(&self, position: Vec3) -> f32 {
        if let Some(ref path) = self.path {
            let mut distance = 0.0;
            let mut prev = position;
            for &waypoint in &path.waypoints[self.current_waypoint..] {
                distance += (waypoint - prev).length();
                prev = waypoint;
            }
            distance
        } else {
            (self.destination - position).length()
        }
    }

    /// Smooth a path using Catmull-Rom interpolation.
    pub fn smooth_path(path: &mut Path, iterations: usize) {
        for _ in 0..iterations {
            if path.waypoints.len() < 3 {
                break;
            }
            let mut smoothed = Vec::with_capacity(path.waypoints.len());
            smoothed.push(path.waypoints[0]);

            for i in 1..path.waypoints.len() - 1 {
                let p0 = path.waypoints[i - 1];
                let p1 = path.waypoints[i];
                let p2 = path.waypoints[i + 1];

                let mid = p1 + (p0 + p2 - p1 * 2.0) * 0.25;
                smoothed.push(mid);
            }

            smoothed.push(*path.waypoints.last().unwrap());
            path.waypoints = smoothed;
        }
    }

    /// Calculate obstacle avoidance steering force.
    pub fn avoid_obstacles(
        &self,
        position: Vec3,
        velocity: Vec3,
        obstacles: &[(Vec3, f32)], // (position, radius)
    ) -> Vec3 {
        let mut avoidance = Vec3::ZERO;
        let look_ahead = velocity.normalize_or_zero() * self.radius * 3.0;
        let ahead = position + look_ahead;

        for &(obs_pos, obs_radius) in obstacles {
            let to_obs = obs_pos - ahead;
            let dist = to_obs.length();
            let combined_radius = obs_radius + self.radius;

            if dist < combined_radius {
                let push_away = if dist > 0.001 {
                    -to_obs / dist
                } else {
                    Vec3::new(0.0, 0.0, 1.0)
                };
                let strength = (combined_radius - dist) / combined_radius;
                avoidance += push_away * strength * self.max_speed;
            }
        }

        avoidance
    }

    /// Check if agent can see a point (line-of-sight).
    pub fn has_line_of_sight(&self, position: Vec3, target: Vec3, obstacles: &[(Vec3, f32)]) -> bool {
        let dir = target - position;
        let dist = dir.length();
        if dist < 0.001 {
            return true;
        }

        let dir_norm = dir / dist;

        for &(obs_pos, obs_radius) in obstacles {
            let to_obs = obs_pos - position;
            let proj = to_obs.dot(dir_norm);

            if proj < 0.0 || proj > dist {
                continue;
            }

            let closest = position + dir_norm * proj;
            let perp_dist = (obs_pos - closest).length();

            if perp_dist < obs_radius + self.radius {
                return false;
            }
        }

        true
    }

    /// Update the agent position
    pub fn update(&mut self, position: Vec3, dt: f32) -> Option<Vec3> {
        if !self.is_active {
            return None;
        }

        let path = self.path.as_ref()?;
        if self.current_waypoint >= path.waypoints.len() {
            return None;
        }

        let target = path.waypoints[self.current_waypoint];
        let direction = (target - position).normalize_or_zero();
        let distance = (target - position).length();

        // Check if we reached the current waypoint
        if distance < self.stopping_distance {
            self.current_waypoint += 1;
            if self.current_waypoint >= path.waypoints.len() {
                return None;
            }
        }

        // Calculate new speed
        let target_speed = if self.auto_braking && self.current_waypoint == path.waypoints.len() - 1 {
            let remaining = self.remaining_distance(position);
            (remaining * 2.0).min(self.max_speed)
        } else {
            self.max_speed
        };

        self.speed = (self.speed + self.acceleration * dt).min(target_speed);

        // Move towards target
        let movement = direction * self.speed * dt;
        Some(position + movement)
    }
}

/// Navigation obstacle component
#[derive(Debug, Clone)]
pub struct NavMeshObstacle {
    /// Obstacle shape
    pub shape: ObstacleShape,
    /// Whether the obstacle carves the NavMesh
    pub carving: bool,
    /// Only carve when stationary
    pub carve_only_stationary: bool,
    /// Carving move threshold
    pub carving_move_threshold: f32,
    /// Carving time to stationary
    pub carving_time_to_stationary: f32,
}

#[derive(Debug, Clone, Copy)]
pub enum ObstacleShape {
    Box { size: Vec3 },
    Capsule { radius: f32, height: f32 },
}

impl Default for NavMeshObstacle {
    fn default() -> Self {
        Self {
            shape: ObstacleShape::Box { size: Vec3::ONE },
            carving: true,
            carve_only_stationary: true,
            carving_move_threshold: 0.1,
            carving_time_to_stationary: 0.5,
        }
    }
}

/// Navigation manager
#[derive(Debug, Default)]
pub struct NavManager {
    /// Pathfinding system
    pathfinding: PathfindingSystem,
    /// Active agents
    agents: HashMap<Entity, NavMeshAgent>,
    /// Active obstacles
    obstacles: HashMap<Entity, NavMeshObstacle>,
}

impl NavManager {
    /// Create a new navigation manager
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the navigation mesh
    pub fn set_navmesh(&mut self, navmesh: NavMesh) {
        self.pathfinding.set_navmesh(navmesh);
    }

    /// Get the navigation mesh
    pub fn navmesh(&self) -> Option<&NavMesh> {
        self.pathfinding.navmesh()
    }

    /// Add an agent
    pub fn add_agent(&mut self, entity: Entity, agent: NavMeshAgent) {
        self.agents.insert(entity, agent);
    }

    /// Get an agent
    pub fn get_agent(&self, entity: Entity) -> Option<&NavMeshAgent> {
        self.agents.get(&entity)
    }

    /// Get a mutable agent
    pub fn get_agent_mut(&mut self, entity: Entity) -> Option<&mut NavMeshAgent> {
        self.agents.get_mut(&entity)
    }

    /// Remove an agent
    pub fn remove_agent(&mut self, entity: Entity) -> Option<NavMeshAgent> {
        self.agents.remove(&entity)
    }

    /// Add an obstacle
    pub fn add_obstacle(&mut self, entity: Entity, obstacle: NavMeshObstacle) {
        self.obstacles.insert(entity, obstacle);
    }

    /// Get an obstacle
    pub fn get_obstacle(&self, entity: Entity) -> Option<&NavMeshObstacle> {
        self.obstacles.get(&entity)
    }

    /// Remove an obstacle
    pub fn remove_obstacle(&mut self, entity: Entity) -> Option<NavMeshObstacle> {
        self.obstacles.remove(&entity)
    }

    /// Find a path
    pub fn find_path(&self, start: Vec3, end: Vec3) -> NavResult<Path> {
        self.pathfinding.find_path(start, end)
    }

    /// Set destination for an agent and calculate path
    pub fn set_agent_destination(
        &mut self,
        entity: Entity,
        destination: Vec3,
        current_position: Vec3,
    ) -> NavResult<()> {
        let agent = self.agents.get_mut(&entity).ok_or(NavError::AgentNotFound(entity))?;

        agent.set_destination(destination);

        // Calculate path
        let path = self.pathfinding.find_path(current_position, destination)?;
        agent.path = Some(path);
        agent.current_waypoint = 0;

        Ok(())
    }

    /// Update all agents
    pub fn update_agents(&mut self, positions: &HashMap<Entity, Vec3>, dt: f32) -> HashMap<Entity, Vec3> {
        let mut new_positions = HashMap::new();

        for (&entity, agent) in &mut self.agents {
            if let Some(&position) = positions.get(&entity) {
                if let Some(new_pos) = agent.update(position, dt) {
                    new_positions.insert(entity, new_pos);
                }
            }
        }

        new_positions
    }

    /// Get agent count
    pub fn agent_count(&self) -> usize {
        self.agents.len()
    }

    /// Get obstacle count
    pub fn obstacle_count(&self) -> usize {
        self.obstacles.len()
    }
}

/// NavMesh builder for creating navigation meshes programmatically
#[derive(Debug, Default)]
pub struct NavMeshBuilder {
    polygons: Vec<NavMeshPolygon>,
    connections: Vec<(usize, usize)>,
    agent_radius: f32,
    agent_height: f32,
    max_slope: f32,
}

impl NavMeshBuilder {
    /// Create a new NavMesh builder
    pub fn new() -> Self {
        Self {
            agent_radius: 0.5,
            agent_height: 2.0,
            max_slope: 45.0,
            ..Default::default()
        }
    }

    /// Set agent radius
    pub fn agent_radius(mut self, radius: f32) -> Self {
        self.agent_radius = radius;
        self
    }

    /// Set agent height
    pub fn agent_height(mut self, height: f32) -> Self {
        self.agent_height = height;
        self
    }

    /// Set maximum slope
    pub fn max_slope(mut self, slope: f32) -> Self {
        self.max_slope = slope;
        self
    }

    /// Add a polygon
    pub fn add_polygon(mut self, vertices: Vec<Vec3>, area_type: NavMeshAreaType) -> Self {
        self.polygons.push(NavMeshPolygon::new(vertices, area_type));
        self
    }

    /// Connect two polygons by index
    pub fn connect(mut self, a: usize, b: usize) -> Self {
        self.connections.push((a, b));
        self
    }

    /// Build the NavMesh
    pub fn build(self) -> NavMesh {
        let mut navmesh = NavMesh {
            polygons: self.polygons,
            agent_radius: self.agent_radius,
            agent_height: self.agent_height,
            max_slope: self.max_slope,
            ..Default::default()
        };

        for (a, b) in self.connections {
            navmesh.connect_polygons(a, b);
        }

        navmesh
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_navmesh_polygon() {
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 0.0),
            Vec3::new(1.0, 0.0, 1.0),
            Vec3::new(0.0, 0.0, 1.0),
        ];

        let polygon = NavMeshPolygon::new(vertices, NavMeshAreaType::Walkable);

        assert_eq!(polygon.center, Vec3::new(0.5, 0.0, 0.5));
        assert!((polygon.area - 1.0).abs() < 0.01);
        assert!(polygon.contains_point(Vec3::new(0.5, 0.0, 0.5)));
        assert!(!polygon.contains_point(Vec3::new(2.0, 0.0, 2.0)));
    }

    #[test]
    fn test_navmesh_closest_point() {
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 2.0),
            Vec3::new(0.0, 0.0, 2.0),
        ];

        let polygon = NavMeshPolygon::new(vertices, NavMeshAreaType::Walkable);

        let point = Vec3::new(3.0, 0.0, 1.0);
        let closest = polygon.closest_point(point);

        assert!((closest.x - 2.0).abs() < 0.01);
        assert!((closest.z - 1.0).abs() < 0.01);
    }

    #[test]
    fn test_navmesh_builder() {
        let navmesh = NavMeshBuilder::new()
            .agent_radius(0.5)
            .agent_height(2.0)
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

        assert_eq!(navmesh.polygons.len(), 2);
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

        let start = Vec3::new(1.0, 0.0, 1.0);
        let end = Vec3::new(3.0, 0.0, 1.0);

        let path = system.find_path(start, end).unwrap();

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

        let start = Vec3::new(2.0, 0.0, 2.0);
        let end = Vec3::new(8.0, 0.0, 8.0);

        let path = system.find_path(start, end).unwrap();

        assert!(path.is_valid());
        assert_eq!(path.waypoints.len(), 2);
        assert_eq!(path.waypoints[0], start);
        assert_eq!(path.waypoints[1], end);
    }

    #[test]
    fn test_navmesh_agent() {
        let mut agent = NavMeshAgent::new();
        agent.set_destination(Vec3::new(10.0, 0.0, 0.0));

        assert_eq!(agent.destination, Vec3::new(10.0, 0.0, 0.0));
        assert!(!agent.has_path());

        agent.path = Some(Path {
            waypoints: vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(5.0, 0.0, 0.0),
                Vec3::new(10.0, 0.0, 0.0),
            ],
            length: 10.0,
            polygon_indices: vec![0, 1, 2],
        });

        assert!(agent.has_path());

        let position = Vec3::new(0.0, 0.0, 0.0);
        let new_pos = agent.update(position, 0.1);

        assert!(new_pos.is_some());
        let new_pos = new_pos.unwrap();
        // Agent should move towards the next waypoint (5.0, 0.0, 0.0)
        assert!(new_pos.x >= 0.0);
    }

    #[test]
    fn test_navmesh_agent_reached_destination() {
        let agent = NavMeshAgent {
            destination: Vec3::new(10.0, 0.0, 0.0),
            stopping_distance: 0.5,
            ..Default::default()
        };

        assert!(!agent.has_reached_destination(Vec3::new(0.0, 0.0, 0.0)));
        assert!(agent.has_reached_destination(Vec3::new(9.8, 0.0, 0.0)));
    }

    #[test]
    fn test_nav_manager() {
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

        let entity = Entity::new(1, 0);
        manager.add_agent(entity, NavMeshAgent::new());

        assert_eq!(manager.agent_count(), 1);
        assert!(manager.get_agent(entity).is_some());

        manager.remove_agent(entity);
        assert_eq!(manager.agent_count(), 0);
    }

    #[test]
    fn test_area_type_cost() {
        assert_eq!(NavMeshAreaType::Walkable.cost(), 1.0);
        assert_eq!(NavMeshAreaType::Jump.cost(), 2.0);
        assert!(NavMeshAreaType::NotWalkable.cost().is_infinite());
        assert_eq!(NavMeshAreaType::Custom(5).cost(), 5.0);
    }

    #[test]
    fn test_path_operations() {
        let mut path = Path {
            waypoints: vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(5.0, 0.0, 0.0),
                Vec3::new(10.0, 0.0, 0.0),
            ],
            length: 10.0,
            polygon_indices: vec![0, 1, 2],
        };

        assert!(path.is_valid());
        assert_eq!(path.next_waypoint(), Some(Vec3::new(0.0, 0.0, 0.0)));

        let consumed = path.consume_waypoint();
        assert_eq!(consumed, Some(Vec3::new(0.0, 0.0, 0.0)));
        assert_eq!(path.waypoints.len(), 2);
    }

    #[test]
    fn test_polygon_closest_point_inside() {
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 0.0),
            Vec3::new(4.0, 0.0, 4.0),
            Vec3::new(0.0, 0.0, 4.0),
        ];
        let polygon = NavMeshPolygon::new(vertices, NavMeshAreaType::Walkable);

        let point = Vec3::new(1.0, 0.0, 1.0);
        let closest = polygon.closest_point(point);

        assert!(
            (closest.x - 0.0).abs() < 0.01
                || (closest.x - 4.0).abs() < 0.01
                || (closest.z - 0.0).abs() < 0.01
                || (closest.z - 4.0).abs() < 0.01,
            "closest point for interior point should be on polygon boundary"
        );
    }

    #[test]
    fn test_polygon_closest_point_outside() {
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 2.0),
            Vec3::new(0.0, 0.0, 2.0),
        ];
        let polygon = NavMeshPolygon::new(vertices, NavMeshAreaType::Walkable);

        let point = Vec3::new(5.0, 0.0, 5.0);
        let closest = polygon.closest_point(point);

        assert!((closest.x - 2.0).abs() < 0.01);
        assert!((closest.z - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_polygon_contains_point_edge_cases() {
        let vertices = vec![
            Vec3::new(0.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 0.0),
            Vec3::new(2.0, 0.0, 2.0),
            Vec3::new(0.0, 0.0, 2.0),
        ];
        let polygon = NavMeshPolygon::new(vertices, NavMeshAreaType::Walkable);

        assert!(polygon.contains_point(Vec3::new(1.0, 5.0, 1.0)));
        assert!(!polygon.contains_point(Vec3::new(2.5, 0.0, 1.0)));
        assert!(!polygon.contains_point(Vec3::new(-0.5, 0.0, 1.0)));

        let degenerate = NavMeshPolygon::new(vec![], NavMeshAreaType::Walkable);
        assert!(!degenerate.contains_point(Vec3::ZERO));

        let two_verts = NavMeshPolygon::new(
            vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 1.0)],
            NavMeshAreaType::Walkable,
        );
        assert!(!two_verts.contains_point(Vec3::new(0.5, 0.0, 0.5)));
    }

    #[test]
    fn test_navmesh_add_polygon() {
        let mut navmesh = NavMesh::new();
        let poly = NavMeshPolygon::new(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
            NavMeshAreaType::Walkable,
        );

        let idx = navmesh.add_polygon(poly);
        assert_eq!(idx, 0);
        assert_eq!(navmesh.polygons.len(), 1);
    }

    #[test]
    fn test_navmesh_connect_polygons() {
        let mut navmesh = NavMesh::new();
        let poly_a = NavMeshPolygon::new(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
            NavMeshAreaType::Walkable,
        );
        let poly_b = NavMeshPolygon::new(
            vec![
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 1.0),
                Vec3::new(1.0, 0.0, 1.0),
            ],
            NavMeshAreaType::Walkable,
        );

        let a = navmesh.add_polygon(poly_a);
        let b = navmesh.add_polygon(poly_b);
        navmesh.connect_polygons(a, b);

        assert!(navmesh.polygons[a].connections.contains(&b));
        assert!(navmesh.polygons[b].connections.contains(&a));

        navmesh.connect_polygons(a, b);
        assert_eq!(navmesh.polygons[a].connections.iter().filter(|&&x| x == b).count(), 1);
    }

    #[test]
    fn test_navmesh_find_polygon() {
        let mut navmesh = NavMesh::new();
        navmesh.add_polygon(NavMeshPolygon::new(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 2.0),
                Vec3::new(0.0, 0.0, 2.0),
            ],
            NavMeshAreaType::Walkable,
        ));

        assert_eq!(navmesh.find_polygon(Vec3::new(1.0, 0.0, 1.0)), Some(0));
        assert_eq!(navmesh.find_polygon(Vec3::new(5.0, 0.0, 5.0)), None);
    }

    #[test]
    fn test_navmesh_closest_point_multi_polygon() {
        let mut navmesh = NavMesh::new();
        navmesh.add_polygon(NavMeshPolygon::new(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
            NavMeshAreaType::Walkable,
        ));
        navmesh.add_polygon(NavMeshPolygon::new(
            vec![
                Vec3::new(5.0, 0.0, 5.0),
                Vec3::new(6.0, 0.0, 5.0),
                Vec3::new(6.0, 0.0, 6.0),
                Vec3::new(5.0, 0.0, 6.0),
            ],
            NavMeshAreaType::Walkable,
        ));

        let closest = navmesh.closest_point(Vec3::new(3.0, 0.0, 3.0)).unwrap();
        let d1 = (closest - Vec3::new(0.0, 0.0, 0.0)).length();
        let d2 = (closest - Vec3::new(5.0, 0.0, 5.0)).length();
        assert!(d1 <= d2 || (d1 - d2).abs() < 0.01);
    }

    #[test]
    fn test_navmesh_closest_point_empty() {
        let navmesh = NavMesh::new();
        assert!(navmesh.closest_point(Vec3::ZERO).is_none());
    }

    #[test]
    fn test_navmesh_polygon_cost() {
        let mut navmesh = NavMesh::new();
        navmesh.add_polygon(NavMeshPolygon::new(
            vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(1.0, 0.0, 1.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
            NavMeshAreaType::Walkable,
        ));
        navmesh.add_polygon(NavMeshPolygon::new(
            vec![
                Vec3::new(1.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 0.0),
                Vec3::new(2.0, 0.0, 1.0),
                Vec3::new(1.0, 0.0, 1.0),
            ],
            NavMeshAreaType::Jump,
        ));

        assert_eq!(navmesh.polygon_cost(0), 1.0);
        assert_eq!(navmesh.polygon_cost(1), 2.0);
        assert!(navmesh.polygon_cost(99).is_infinite());
    }

    #[test]
    fn test_pathfinding_navmesh_accessor() {
        let mut system = PathfindingSystem::new();
        assert!(system.navmesh().is_none());

        let navmesh = NavMesh::new();
        system.set_navmesh(navmesh);
        assert!(system.navmesh().is_some());
    }

    #[test]
    fn test_pathfinding_multihop() {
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
            .add_polygon(
                vec![
                    Vec3::new(4.0, 0.0, 0.0),
                    Vec3::new(6.0, 0.0, 0.0),
                    Vec3::new(6.0, 0.0, 2.0),
                    Vec3::new(4.0, 0.0, 2.0),
                ],
                NavMeshAreaType::Walkable,
            )
            .connect(0, 1)
            .connect(1, 2)
            .build();

        let mut system = PathfindingSystem::new();
        system.set_navmesh(navmesh);

        let path = system
            .find_path(Vec3::new(1.0, 0.0, 1.0), Vec3::new(5.0, 0.0, 1.0))
            .unwrap();

        assert!(path.is_valid());
        assert!(path.polygon_indices.len() >= 3);
        assert!(path.waypoints.len() >= 4);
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
            .add_polygon(
                vec![
                    Vec3::new(4.0, 0.0, 0.0),
                    Vec3::new(6.0, 0.0, 0.0),
                    Vec3::new(6.0, 0.0, 2.0),
                    Vec3::new(4.0, 0.0, 2.0),
                ],
                NavMeshAreaType::Walkable,
            )
            .connect(0, 1)
            .connect(1, 2)
            .build();

        let mut system = PathfindingSystem::new();
        system.set_navmesh(navmesh);

        let result = system.find_path(Vec3::new(1.0, 0.0, 1.0), Vec3::new(5.0, 0.0, 1.0));
        assert!(result.is_err());
    }

    #[test]
    fn test_agent_remaining_distance() {
        let agent = NavMeshAgent {
            path: Some(Path {
                waypoints: vec![
                    Vec3::new(0.0, 0.0, 0.0),
                    Vec3::new(5.0, 0.0, 0.0),
                    Vec3::new(10.0, 0.0, 0.0),
                ],
                length: 10.0,
                polygon_indices: vec![0, 1, 2],
            }),
            current_waypoint: 1,
            ..Default::default()
        };

        let dist = agent.remaining_distance(Vec3::new(3.0, 0.0, 0.0));
        assert!((dist - 7.0).abs() < 0.01);

        let agent_no_path = NavMeshAgent {
            destination: Vec3::new(10.0, 0.0, 0.0),
            ..Default::default()
        };
        let dist = agent_no_path.remaining_distance(Vec3::new(0.0, 0.0, 0.0));
        assert!((dist - 10.0).abs() < 0.01);
    }

    #[test]
    fn test_agent_speed_behavior() {
        let mut agent = NavMeshAgent {
            speed: 1.0,
            max_speed: 5.0,
            acceleration: 10.0,
            ..Default::default()
        };

        agent.path = Some(Path {
            waypoints: vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(10.0, 0.0, 0.0)],
            length: 10.0,
            polygon_indices: vec![0, 1],
        });

        let pos = agent.update(Vec3::new(0.0, 0.0, 0.0), 0.1);
        assert!(pos.is_some());
        assert!(agent.speed > 1.0);
        assert!(agent.speed <= agent.max_speed);
    }

    #[test]
    fn test_agent_acceleration() {
        let mut agent = NavMeshAgent {
            speed: 0.0,
            max_speed: 10.0,
            acceleration: 5.0,
            ..Default::default()
        };

        agent.path = Some(Path {
            waypoints: vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(20.0, 0.0, 0.0)],
            length: 20.0,
            polygon_indices: vec![0, 1],
        });

        let _ = agent.update(Vec3::new(0.0, 0.0, 0.0), 0.5);
        assert!((agent.speed - 2.5).abs() < 0.01);

        let _ = agent.update(Vec3::new(0.0, 0.0, 0.0), 0.5);
        assert!((agent.speed - 5.0).abs() < 0.01);
    }

    #[test]
    fn test_agent_angular_speed() {
        let agent = NavMeshAgent {
            angular_speed: 180.0,
            ..Default::default()
        };
        assert_eq!(agent.angular_speed, 180.0);

        let mut agent2 = NavMeshAgent::new();
        agent2.angular_speed = 90.0;
        assert_eq!(agent2.angular_speed, 90.0);
    }

    #[test]
    fn test_agent_stopping_distance() {
        let agent = NavMeshAgent {
            destination: Vec3::new(10.0, 0.0, 0.0),
            stopping_distance: 2.0,
            ..Default::default()
        };

        assert!(!agent.has_reached_destination(Vec3::new(7.0, 0.0, 0.0)));
        assert!(agent.has_reached_destination(Vec3::new(8.5, 0.0, 0.0)));
        assert!(agent.has_reached_destination(Vec3::new(11.0, 0.0, 0.0)));
    }

    #[test]
    fn test_agent_inactive() {
        let mut agent = NavMeshAgent {
            is_active: false,
            ..Default::default()
        };

        agent.path = Some(Path {
            waypoints: vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0)],
            length: 5.0,
            polygon_indices: vec![0, 1],
        });

        let result = agent.update(Vec3::new(0.0, 0.0, 0.0), 0.1);
        assert!(result.is_none());
    }

    #[test]
    fn test_agent_waypoint_advancement() {
        let mut agent = NavMeshAgent {
            speed: 100.0,
            max_speed: 100.0,
            stopping_distance: 0.01,
            ..Default::default()
        };

        agent.path = Some(Path {
            waypoints: vec![
                Vec3::new(0.0, 0.0, 0.0),
                Vec3::new(0.005, 0.0, 0.0),
                Vec3::new(5.0, 0.0, 0.0),
            ],
            length: 5.005,
            polygon_indices: vec![0, 1, 2],
        });

        let _ = agent.update(Vec3::new(0.0, 0.0, 0.0), 0.1);
        assert!(agent.current_waypoint >= 1);
    }

    #[test]
    fn test_obstacle_creation() {
        let obstacle = NavMeshObstacle {
            shape: ObstacleShape::Box {
                size: Vec3::new(2.0, 1.0, 3.0),
            },
            ..Default::default()
        };

        match obstacle.shape {
            ObstacleShape::Box { size } => {
                assert_eq!(size.x, 2.0);
                assert_eq!(size.y, 1.0);
                assert_eq!(size.z, 3.0);
            }
            _ => panic!("Expected Box shape"),
        }
    }

    #[test]
    fn test_obstacle_carving() {
        let obstacle = NavMeshObstacle {
            carving: true,
            ..Default::default()
        };
        assert!(obstacle.carving);

        let obstacle2 = NavMeshObstacle {
            carving: false,
            ..Default::default()
        };
        assert!(!obstacle2.carving);
    }

    #[test]
    fn test_obstacle_stationary_only() {
        let obstacle = NavMeshObstacle {
            carve_only_stationary: true,
            carving_move_threshold: 0.5,
            carving_time_to_stationary: 1.0,
            ..Default::default()
        };

        assert!(obstacle.carve_only_stationary);
        assert_eq!(obstacle.carving_move_threshold, 0.5);
        assert_eq!(obstacle.carving_time_to_stationary, 1.0);
    }

    #[test]
    fn test_manager_navmesh_accessor() {
        let mut manager = NavManager::new();
        assert!(manager.navmesh().is_none());

        let navmesh = NavMesh::new();
        manager.set_navmesh(navmesh);
        assert!(manager.navmesh().is_some());
    }

    #[test]
    fn test_manager_get_agent_mut() {
        let mut manager = NavManager::new();
        let entity = Entity::new(1, 0);
        manager.add_agent(entity, NavMeshAgent::new());

        {
            let agent = manager.get_agent_mut(entity).unwrap();
            agent.speed = 99.0;
        }

        assert_eq!(manager.get_agent(entity).unwrap().speed, 99.0);
    }

    #[test]
    fn test_manager_add_obstacle() {
        let mut manager = NavManager::new();
        let entity = Entity::new(1, 0);
        let obstacle = NavMeshObstacle::default();
        manager.add_obstacle(entity, obstacle);

        assert!(manager.get_obstacle(entity).is_some());
        assert_eq!(manager.obstacle_count(), 1);
    }

    #[test]
    fn test_manager_get_obstacle() {
        let mut manager = NavManager::new();
        let entity = Entity::new(1, 0);
        let obstacle = NavMeshObstacle {
            carving: false,
            ..Default::default()
        };
        manager.add_obstacle(entity, obstacle);

        let retrieved = manager.get_obstacle(entity).unwrap();
        assert!(!retrieved.carving);
    }

    #[test]
    fn test_manager_remove_obstacle() {
        let mut manager = NavManager::new();
        let entity = Entity::new(1, 0);
        manager.add_obstacle(entity, NavMeshObstacle::default());
        assert_eq!(manager.obstacle_count(), 1);

        let removed = manager.remove_obstacle(entity);
        assert!(removed.is_some());
        assert_eq!(manager.obstacle_count(), 0);
        assert!(manager.get_obstacle(entity).is_none());
    }

    #[test]
    fn test_manager_find_path() {
        let mut manager = NavManager::new();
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

        manager.set_navmesh(navmesh);

        let path = manager
            .find_path(Vec3::new(1.0, 0.0, 1.0), Vec3::new(3.0, 0.0, 1.0))
            .unwrap();
        assert!(path.is_valid());
        assert!(path.waypoints.len() >= 2);
    }

    #[test]
    fn test_manager_set_agent_destination() {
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

        let entity = Entity::new(1, 0);
        manager.add_agent(entity, NavMeshAgent::new());

        let result = manager.set_agent_destination(entity, Vec3::new(8.0, 0.0, 8.0), Vec3::new(2.0, 0.0, 2.0));
        assert!(result.is_ok());

        let agent = manager.get_agent(entity).unwrap();
        assert_eq!(agent.destination, Vec3::new(8.0, 0.0, 8.0));
        assert!(agent.has_path());
    }

    #[test]
    fn test_manager_update_agents() {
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

        let entity = Entity::new(1, 0);
        let mut agent = NavMeshAgent::new();
        agent.path = Some(Path {
            waypoints: vec![Vec3::new(0.0, 0.0, 0.0), Vec3::new(5.0, 0.0, 0.0)],
            length: 5.0,
            polygon_indices: vec![0],
        });
        manager.add_agent(entity, agent);

        let mut positions = HashMap::new();
        positions.insert(entity, Vec3::new(0.0, 0.0, 0.0));

        let new_positions = manager.update_agents(&positions, 0.1);
        assert!(new_positions.contains_key(&entity));
    }

    #[test]
    fn test_manager_obstacle_count() {
        let mut manager = NavManager::new();
        assert_eq!(manager.obstacle_count(), 0);

        let e1 = Entity::new(1, 0);
        let e2 = Entity::new(2, 0);
        manager.add_obstacle(e1, NavMeshObstacle::default());
        manager.add_obstacle(e2, NavMeshObstacle::default());
        assert_eq!(manager.obstacle_count(), 2);

        manager.remove_obstacle(e1);
        assert_eq!(manager.obstacle_count(), 1);
    }
}
