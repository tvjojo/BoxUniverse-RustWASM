//! 几何体生成

use crate::Vertex;
use glam::Vec3;

/// 几何体
pub struct Geometry {
    vertices: Vec<Vertex>,
    indices: Vec<u32>,
}

impl Geometry {
    /// 创建新几何体
    pub fn new(vertices: Vec<Vertex>, indices: Vec<u32>) -> Self {
        Self { vertices, indices }
    }
    
    /// 获取顶点数据
    pub fn vertices(&self) -> &[Vertex] {
        &self.vertices
    }
    
    /// 获取索引数据
    pub fn indices(&self) -> &[u32] {
        &self.indices
    }
    
    /// 获取顶点数量
    pub fn vertex_count(&self) -> usize {
        self.vertices.len()
    }
    
    /// 获取三角形数量
    pub fn triangle_count(&self) -> usize {
        self.indices.len() / 3
    }
    
    /// 创建立方体
    pub fn cube(width: f32, height: f32, depth: f32) -> Self {
        let w = width / 2.0;
        let h = height / 2.0;
        let d = depth / 2.0;
        
        let vertices = vec![
            // 前面
            Vertex::new([-w, -h, d], [0.0, 0.0, 1.0], [0.0, 0.0]),
            Vertex::new([w, -h, d], [0.0, 0.0, 1.0], [1.0, 0.0]),
            Vertex::new([w, h, d], [0.0, 0.0, 1.0], [1.0, 1.0]),
            Vertex::new([-w, h, d], [0.0, 0.0, 1.0], [0.0, 1.0]),
            // 后面
            Vertex::new([-w, -h, -d], [0.0, 0.0, -1.0], [1.0, 0.0]),
            Vertex::new([-w, h, -d], [0.0, 0.0, -1.0], [1.0, 1.0]),
            Vertex::new([w, h, -d], [0.0, 0.0, -1.0], [0.0, 1.0]),
            Vertex::new([w, -h, -d], [0.0, 0.0, -1.0], [0.0, 0.0]),
            // 上面
            Vertex::new([-w, h, -d], [0.0, 1.0, 0.0], [0.0, 0.0]),
            Vertex::new([-w, h, d], [0.0, 1.0, 0.0], [0.0, 1.0]),
            Vertex::new([w, h, d], [0.0, 1.0, 0.0], [1.0, 1.0]),
            Vertex::new([w, h, -d], [0.0, 1.0, 0.0], [1.0, 0.0]),
            // 下面
            Vertex::new([-w, -h, -d], [0.0, -1.0, 0.0], [0.0, 0.0]),
            Vertex::new([w, -h, -d], [0.0, -1.0, 0.0], [1.0, 0.0]),
            Vertex::new([w, -h, d], [0.0, -1.0, 0.0], [1.0, 1.0]),
            Vertex::new([-w, -h, d], [0.0, -1.0, 0.0], [0.0, 1.0]),
            // 右面
            Vertex::new([w, -h, -d], [1.0, 0.0, 0.0], [0.0, 0.0]),
            Vertex::new([w, h, -d], [1.0, 0.0, 0.0], [0.0, 1.0]),
            Vertex::new([w, h, d], [1.0, 0.0, 0.0], [1.0, 1.0]),
            Vertex::new([w, -h, d], [1.0, 0.0, 0.0], [1.0, 0.0]),
            // 左面
            Vertex::new([-w, -h, -d], [-1.0, 0.0, 0.0], [1.0, 0.0]),
            Vertex::new([-w, -h, d], [-1.0, 0.0, 0.0], [0.0, 0.0]),
            Vertex::new([-w, h, d], [-1.0, 0.0, 0.0], [0.0, 1.0]),
            Vertex::new([-w, h, -d], [-1.0, 0.0, 0.0], [1.0, 1.0]),
        ];
        
        let indices = vec![
            0, 1, 2, 0, 2, 3,       // 前面
            4, 5, 6, 4, 6, 7,       // 后面
            8, 9, 10, 8, 10, 11,    // 上面
            12, 13, 14, 12, 14, 15, // 下面
            16, 17, 18, 16, 18, 19, // 右面
            20, 21, 22, 20, 22, 23, // 左面
        ];
        
        Self { vertices, indices }
    }
    
    /// 创建球体
    pub fn sphere(radius: f32, width_segments: u32, height_segments: u32) -> Self {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        
        for y in 0..=height_segments {
            let v = y as f32 / height_segments as f32;
            let phi = v * std::f32::consts::PI;
            
            for x in 0..=width_segments {
                let u = x as f32 / width_segments as f32;
                let theta = u * std::f32::consts::PI * 2.0;
                
                let px = -radius * theta.cos() * phi.sin();
                let py = radius * phi.cos();
                let pz = radius * theta.sin() * phi.sin();
                
                let normal = Vec3::new(px, py, pz).normalize();
                
                vertices.push(Vertex::new(
                    [px, py, pz],
                    [normal.x, normal.y, normal.z],
                    [u, v],
                ));
            }
        }
        
        for y in 0..height_segments {
            for x in 0..width_segments {
                let a = y * (width_segments + 1) + x;
                let b = a + width_segments + 1;
                
                indices.push(a);
                indices.push(b);
                indices.push(a + 1);
                
                indices.push(b);
                indices.push(b + 1);
                indices.push(a + 1);
            }
        }
        
        Self { vertices, indices }
    }
    
    /// 创建平面
    pub fn plane(width: f32, height: f32) -> Self {
        let w = width / 2.0;
        let h = height / 2.0;
        
        let vertices = vec![
            Vertex::new([-w, 0.0, -h], [0.0, 1.0, 0.0], [0.0, 0.0]),
            Vertex::new([w, 0.0, -h], [0.0, 1.0, 0.0], [1.0, 0.0]),
            Vertex::new([w, 0.0, h], [0.0, 1.0, 0.0], [1.0, 1.0]),
            Vertex::new([-w, 0.0, h], [0.0, 1.0, 0.0], [0.0, 1.0]),
        ];
        
        let indices = vec![0, 1, 2, 0, 2, 3];
        
        Self { vertices, indices }
    }
    
    /// 创建圆柱体
    pub fn cylinder(radius_top: f32, radius_bottom: f32, height: f32, segments: u32) -> Self {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        let half_height = height / 2.0;
        
        // 侧面
        for i in 0..=segments {
            let theta = i as f32 / segments as f32 * std::f32::consts::PI * 2.0;
            let cos_theta = theta.cos();
            let sin_theta = theta.sin();
            
            let top_x = radius_top * cos_theta;
            let top_z = radius_top * sin_theta;
            let bottom_x = radius_bottom * cos_theta;
            let bottom_z = radius_bottom * sin_theta;
            
            let normal = Vec3::new(cos_theta, 0.0, sin_theta).normalize();
            
            vertices.push(Vertex::new(
                [top_x, half_height, top_z],
                [normal.x, normal.y, normal.z],
                [i as f32 / segments as f32, 1.0],
            ));
            
            vertices.push(Vertex::new(
                [bottom_x, -half_height, bottom_z],
                [normal.x, normal.y, normal.z],
                [i as f32 / segments as f32, 0.0],
            ));
        }
        
        for i in 0..segments {
            let a = i * 2;
            let b = a + 1;
            let c = a + 2;
            let d = a + 3;
            
            indices.push(a);
            indices.push(b);
            indices.push(c);
            
            indices.push(b);
            indices.push(d);
            indices.push(c);
        }
        
        Self { vertices, indices }
    }
    
    /// 创建圆锥体
    pub fn cone(radius: f32, height: f32, segments: u32) -> Self {
        Self::cylinder(0.0, radius, height, segments)
    }
    
    /// 创建甜甜圈
    pub fn torus(radius: f32, tube: f32, radial_segments: u32, tubular_segments: u32) -> Self {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        
        for j in 0..=tubular_segments {
            let v = j as f32 / tubular_segments as f32;
            let theta = v * std::f32::consts::PI * 2.0;
            let cos_theta = theta.cos();
            let sin_theta = theta.sin();
            
            for i in 0..=radial_segments {
                let u = i as f32 / radial_segments as f32;
                let phi = u * std::f32::consts::PI * 2.0;
                let cos_phi = phi.cos();
                let sin_phi = phi.sin();
                
                let x = (radius + tube * cos_phi) * cos_theta;
                let y = tube * sin_phi;
                let z = (radius + tube * cos_phi) * sin_theta;
                
                let nx = cos_phi * cos_theta;
                let ny = sin_phi;
                let nz = cos_phi * sin_theta;
                
                vertices.push(Vertex::new(
                    [x, y, z],
                    [nx, ny, nz],
                    [u, v],
                ));
            }
        }
        
        for j in 0..tubular_segments {
            for i in 0..radial_segments {
                let a = j * (radial_segments + 1) + i;
                let b = a + radial_segments + 1;
                
                indices.push(a);
                indices.push(b);
                indices.push(a + 1);
                
                indices.push(b);
                indices.push(b + 1);
                indices.push(a + 1);
            }
        }
        
        Self { vertices, indices }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_cube() {
        let cube = Geometry::cube(1.0, 1.0, 1.0);
        assert_eq!(cube.vertex_count(), 24);
        assert_eq!(cube.triangle_count(), 12);
    }
    
    #[test]
    fn test_sphere() {
        let sphere = Geometry::sphere(1.0, 16, 8);
        assert!(sphere.vertex_count() > 0);
        assert!(sphere.triangle_count() > 0);
    }
    
    #[test]
    fn test_plane() {
        let plane = Geometry::plane(10.0, 10.0);
        assert_eq!(plane.vertex_count(), 4);
        assert_eq!(plane.triangle_count(), 2);
    }
}
