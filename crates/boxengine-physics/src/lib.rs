//! # BoxEngine Physics
//!
//! 物理引擎模块：提供物理模拟和碰撞检测功能。
//!
//! ## 概述
//!
//! `boxengine-physics` 提供了 BoxEngine 的物理引擎功能，包括：
//! - 刚体模拟
//! - 碰撞检测
//! - 物理材质
//! - 关节约束
//!
//! ## 示例
//!
//! ```rust
//! use boxengine_physics::{PhysicsWorld, RigidBody, Collider};
//!
//! let mut world = PhysicsWorld::new();
//! world.set_gravity(0.0, -9.81, 0.0);
//!
//! let body = RigidBody::dynamic();
//! let collider = Collider::sphere(1.0);
//! world.add_body(body, collider);
//! world.step(1.0 / 60.0);
//! ```

mod broadphase;
mod capsule;
mod collider;
mod character;
mod contact;
mod joint;
mod physics_material;
mod physics_world;
mod rigid_body;

pub use capsule::CapsuleShape;
pub use character::{CharacterController, CharacterMoveResult};
pub use collider::{Collider, ColliderShape};
pub use contact::{ContactPoint, Manifold, MAX_CONTACT_POINTS};
pub use joint::{Joint, JointId, JointType};
pub use physics_material::PhysicsMaterial;
pub use physics_world::{
    BodyId, CollisionEvent, JointBreakEvent, PhysicsWorld, RaycastHit, StepStats, TriggerEvent,
    TriggerEventKind,
};
pub use rigid_body::{BodyType, RigidBody};

use glam::Vec3;

/// 物理错误类型
#[derive(Debug, thiserror::Error)]
pub enum PhysicsError {
    #[error("Invalid body: {0}")]
    InvalidBody(String),
    
    #[error("Invalid collider: {0}")]
    InvalidCollider(String),
    
    #[error("Simulation error: {0}")]
    SimulationError(String),
}

/// 物理配置
#[derive(Debug, Clone)]
pub struct PhysicsConfig {
    /// 重力加速度
    pub gravity: Vec3,
    /// 时间步长
    pub time_step: f32,
    /// 最大子步数
    pub max_sub_steps: u32,
    /// 碰撞检测迭代次数
    pub solver_iterations: u32,
}

impl Default for PhysicsConfig {
    fn default() -> Self {
        Self {
            gravity: Vec3::new(0.0, -9.81, 0.0),
            time_step: 1.0 / 60.0,
            max_sub_steps: 4,
            solver_iterations: 10,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_physics_world() {
        let mut world = PhysicsWorld::new();
        world.set_gravity(0.0, -9.81, 0.0);
        
        let body = RigidBody::dynamic();
        let collider = Collider::sphere(1.0);
        let _id = world.add_body(body, collider);
        
        world.step(1.0 / 60.0);
    }
    
    #[test]
    fn test_rigid_body_types() {
        let dynamic = RigidBody::dynamic();
        assert!(dynamic.is_dynamic());
        assert!(!dynamic.is_static());
        
        let static_body = RigidBody::static_body();
        assert!(static_body.is_static());
        assert!(!static_body.is_dynamic());
        
        let kinematic = RigidBody::kinematic();
        assert!(kinematic.is_kinematic());
    }
    
    #[test]
    fn test_rigid_body_mass() {
        let mut body = RigidBody::dynamic();
        assert_eq!(body.mass(), 1.0);
        
        body.set_mass(5.0);
        assert_eq!(body.mass(), 5.0);
        assert!((body.inv_mass() - 0.2).abs() < 0.001);
    }
    
    #[test]
    fn test_collider_shapes() {
        let sphere = Collider::sphere(1.0);
        match sphere.shape() {
            ColliderShape::Sphere(r) => assert_eq!(*r, 1.0),
            _ => panic!("Expected sphere"),
        }
        
        let cuboid = Collider::cuboid(1.0, 2.0, 3.0);
        match cuboid.shape() {
            ColliderShape::Box(half) => {
                assert_eq!(half.x, 1.0);
                assert_eq!(half.y, 2.0);
                assert_eq!(half.z, 3.0);
            }
            _ => panic!("Expected box"),
        }
    }
    
    #[test]
    fn test_physics_material() {
        let default_mat = PhysicsMaterial::default_material();
        assert_eq!(default_mat.friction, 0.5);
        assert_eq!(default_mat.restitution, 0.5);
        
        let ice = PhysicsMaterial::ice();
        assert_eq!(ice.friction, 0.1);
        
        let rubber = PhysicsMaterial::rubber();
        assert_eq!(rubber.restitution, 0.8);
    }
}
