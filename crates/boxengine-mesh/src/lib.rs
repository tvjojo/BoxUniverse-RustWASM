//! # BoxEngine Mesh
//!
//! 几何体生成模块：提供基础几何体的创建功能。
//!
//! ## 概述
//!
//! `boxengine-mesh` 提供了 BoxEngine 的几何体生成功能，包括：
//! - 基础几何体（立方体、球体、平面等）
//! - 顶点数据生成
//! - 法线和 UV 计算
//!
//! ## 示例
//!
//! ```rust
//! use boxengine_mesh::Geometry;
//!
//! let cube = Geometry::cube(1.0, 1.0, 1.0);
//! let sphere = Geometry::sphere(1.0, 32, 16);
//! let plane = Geometry::plane(10.0, 10.0);
//! ```

mod geometry;
mod vertex;

pub use geometry::Geometry;
pub use vertex::Vertex;

/// 网格错误类型
#[derive(Debug, thiserror::Error)]
pub enum MeshError {
    #[error("Invalid geometry: {0}")]
    InvalidGeometry(String),
    
    #[error("Index out of bounds: {0}")]
    IndexOutOfBounds(usize),
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_cube_geometry() {
        let cube = Geometry::cube(1.0, 1.0, 1.0);
        assert_eq!(cube.vertex_count(), 24);
        assert_eq!(cube.triangle_count(), 12);
    }
    
    #[test]
    fn test_sphere_geometry() {
        let sphere = Geometry::sphere(1.0, 16, 8);
        assert!(sphere.vertex_count() > 0);
        assert!(sphere.triangle_count() > 0);
    }
    
    #[test]
    fn test_plane_geometry() {
        let plane = Geometry::plane(10.0, 10.0);
        assert_eq!(plane.vertex_count(), 4);
        assert_eq!(plane.triangle_count(), 2);
    }
    
    #[test]
    fn test_cylinder_geometry() {
        let cylinder = Geometry::cylinder(1.0, 1.0, 2.0, 16);
        assert!(cylinder.vertex_count() > 0);
        assert!(cylinder.triangle_count() > 0);
    }
    
    #[test]
    fn test_cone_geometry() {
        let cone = Geometry::cone(1.0, 2.0, 16);
        assert!(cone.vertex_count() > 0);
        assert!(cone.triangle_count() > 0);
    }
    
    #[test]
    fn test_torus_geometry() {
        let torus = Geometry::torus(1.0, 0.3, 16, 8);
        assert!(torus.vertex_count() > 0);
        assert!(torus.triangle_count() > 0);
    }
    
    #[test]
    fn test_vertex_creation() {
        let vertex = Vertex::new([1.0, 2.0, 3.0], [0.0, 1.0, 0.0], [0.5, 0.5]);
        assert_eq!(vertex.position(), [1.0, 2.0, 3.0]);
        assert_eq!(vertex.normal(), [0.0, 1.0, 0.0]);
        assert_eq!(vertex.uv(), [0.5, 0.5]);
    }
}
