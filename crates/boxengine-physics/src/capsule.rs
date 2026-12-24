//! 胶囊几何工具（Y 轴胶囊）。
//!
//! v1 的胶囊固定沿 Y 轴，与场景里 `capsule` 图元朝向一致。这里集中实现
//! 窄相和角色控制器共用的"胶囊 vs 形状"查询，避免两套数学各写一遍。
//!
//! 约定：
//! - `CapsuleShape::height` 是中间圆柱段长度，总高度为 `height + 2 * radius`；
//! - 接触函数返回的接触点都在两个形状的接触面上（单点）；
//! - 法线方向在函数名中显式标注。

use glam::Vec3;

/// Y 轴胶囊。
#[derive(Debug, Clone, Copy)]
pub struct CapsuleShape {
    pub center: Vec3,
    /// 中间圆柱段的一半长度。
    pub half_height: f32,
    pub radius: f32,
}

impl CapsuleShape {
    pub fn new(center: Vec3, height: f32, radius: f32) -> Self {
        Self {
            center,
            half_height: (height * 0.5).max(0.0),
            radius: radius.max(0.0),
        }
    }

    /// 轴线段（下端, 上端）。
    pub fn segment(&self) -> (Vec3, Vec3) {
        let offset = Vec3::Y * self.half_height;
        (self.center - offset, self.center + offset)
    }
}

/// 线段上离 `point` 最近的点。
pub fn closest_point_on_segment(point: Vec3, a: Vec3, b: Vec3) -> Vec3 {
    let ab = b - a;
    let length_sq = ab.length_squared();
    if length_sq < 1.0e-12 {
        return a;
    }
    let t = (point - a).dot(ab) / length_sq;
    a + ab * t.clamp(0.0, 1.0)
}

/// 两条线段之间的最近点对（Ericson, Real-Time Collision Detection）。
pub fn closest_points_between_segments(
    p0: Vec3,
    p1: Vec3,
    q0: Vec3,
    q1: Vec3,
) -> (Vec3, Vec3) {
    let d1 = p1 - p0;
    let d2 = q1 - q0;
    let r = p0 - q0;
    let a = d1.length_squared();
    let e = d2.length_squared();
    let f = d2.dot(r);
    const EPS: f32 = 1.0e-9;

    let (mut s, mut t);
    if a <= EPS && e <= EPS {
        s = 0.0;
        t = 0.0;
    } else if a <= EPS {
        s = 0.0;
        t = (f / e).clamp(0.0, 1.0);
    } else {
        let c = d1.dot(r);
        if e <= EPS {
            t = 0.0;
            s = (-c / a).clamp(0.0, 1.0);
        } else {
            let b = d1.dot(d2);
            let denominator = a * e - b * b;
            s = if denominator.abs() > EPS {
                ((b * f - c * e) / denominator).clamp(0.0, 1.0)
            } else {
                0.0
            };
            t = (b * s + f) / e;
            if t < 0.0 {
                t = 0.0;
                s = (-c / a).clamp(0.0, 1.0);
            } else if t > 1.0 {
                t = 1.0;
                s = ((b - c) / a).clamp(0.0, 1.0);
            }
        }
    }

    (p0 + d1 * s, q0 + d2 * t)
}

/// 胶囊 vs 球。法线：胶囊 → 球。
pub fn capsule_vs_sphere(
    capsule: CapsuleShape,
    sphere_center: Vec3,
    sphere_radius: f32,
) -> Option<(Vec3, Vec3, f32)> {
    let (a, b) = capsule.segment();
    let closest = closest_point_on_segment(sphere_center, a, b);
    let delta = sphere_center - closest;
    let distance = delta.length();
    let radius = capsule.radius + sphere_radius;
    if distance >= radius {
        return None;
    }
    let normal = if distance > 1.0e-6 {
        delta / distance
    } else {
        Vec3::Y
    };
    Some((normal, closest, radius - distance))
}

/// 胶囊 vs Y 轴对齐盒。法线：盒 → 胶囊。
pub fn capsule_vs_box(capsule: CapsuleShape, box_center: Vec3, box_half: Vec3) -> Option<(Vec3, Vec3, f32)> {
    let min = box_center - box_half;
    let max = box_center + box_half;

    // 胶囊轴线竖直，x/z 固定；最近点需把 y 夹到盒子的 y 区间，
    // 再夹回胶囊自身的线段区间（盒在胶囊上方/下方时取端点）。
    let segment_min = capsule.center.y - capsule.half_height;
    let segment_max = capsule.center.y + capsule.half_height;
    let axis_y = capsule
        .center
        .y
        .clamp(min.y, max.y)
        .clamp(segment_min, segment_max);
    let axis_point = Vec3::new(capsule.center.x, axis_y, capsule.center.z);
    let closest_box = axis_point.clamp(min, max);
    let offset = axis_point - closest_box;
    let distance_sq = offset.length_squared();

    if distance_sq > capsule.radius * capsule.radius {
        return None;
    }

    if distance_sq > 1.0e-12 {
        let distance = distance_sq.sqrt();
        return Some((offset / distance, closest_box, capsule.radius - distance));
    }

    // 轴线点落在盒内：沿最近的面推出（深度包含胶囊半径）。
    let face_distance = (box_half - (axis_point - box_center).abs()).max(Vec3::ZERO);
    let axis = if face_distance.x <= face_distance.y && face_distance.x <= face_distance.z {
        0
    } else if face_distance.y <= face_distance.z {
        1
    } else {
        2
    };
    let mut normal = Vec3::ZERO;
    normal[axis] = if axis_point[axis] < box_center[axis] { -1.0 } else { 1.0 };
    Some((normal, axis_point, capsule.radius + face_distance[axis]))
}

/// 胶囊 vs 平面。`normal` 需已归一化。法线：平面 → 胶囊。
pub fn capsule_vs_plane(
    capsule: CapsuleShape,
    normal: Vec3,
    distance: f32,
) -> Option<(Vec3, Vec3, f32)> {
    let (a, b) = capsule.segment();
    let dist_a = normal.dot(a) - distance;
    let dist_b = normal.dot(b) - distance;
    let (lowest, signed) = if dist_a <= dist_b { (a, dist_a) } else { (b, dist_b) };
    if signed >= capsule.radius {
        return None;
    }
    Some((normal, lowest - normal * capsule.radius, capsule.radius - signed))
}

/// 胶囊 vs 胶囊。法线：A → B。
pub fn capsule_vs_capsule(
    a: CapsuleShape,
    b: CapsuleShape,
) -> Option<(Vec3, Vec3, f32)> {
    let (a0, a1) = a.segment();
    let (b0, b1) = b.segment();
    let (pa, pb) = closest_points_between_segments(a0, a1, b0, b1);
    let delta = pb - pa;
    let distance = delta.length();
    let radius = a.radius + b.radius;
    if distance >= radius {
        return None;
    }
    let normal = if distance > 1.0e-6 {
        delta / distance
    } else {
        Vec3::Y
    };
    let point = pa + normal * a.radius;
    Some((normal, point, radius - distance))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_closest_point_handles_endpoints() {
        let a = Vec3::new(0.0, -1.0, 0.0);
        let b = Vec3::new(0.0, 1.0, 0.0);
        assert!((closest_point_on_segment(Vec3::new(0.0, 2.0, 0.0), a, b) - b).length() < 1.0e-6);
        assert!((closest_point_on_segment(Vec3::new(0.0, 0.5, 0.0), a, b) - Vec3::new(0.0, 0.5, 0.0)).length() < 1.0e-6);
    }

    #[test]
    fn capsule_box_normal_points_out_of_box() {
        let capsule = CapsuleShape::new(Vec3::new(0.0, 1.15, 0.0), 1.0, 0.3);
        let (normal, _, depth) = capsule_vs_box(capsule, Vec3::ZERO, Vec3::splat(0.5))
            .expect("capsule bottom overlaps box top");
        assert!((normal - Vec3::Y).length() < 1.0e-5);
        assert!((depth - 0.15).abs() < 1.0e-4, "depth {depth}");
    }

    #[test]
    fn capsule_plane_reports_penetration() {
        let capsule = CapsuleShape::new(Vec3::new(0.0, 0.5, 0.0), 0.6, 0.3);
        let (normal, point, depth) =
            capsule_vs_plane(capsule, Vec3::Y, 0.0).expect("capsule overlaps plane");
        assert!((normal - Vec3::Y).length() < 1.0e-6);
        assert!((depth - 0.1).abs() < 1.0e-5, "depth {depth}");
        assert!((point.y + 0.1).abs() < 1.0e-5);
    }

    #[test]
    fn capsule_sphere_uses_closest_segment_point() {
        let capsule = CapsuleShape::new(Vec3::ZERO, 2.0, 0.25);
        let (normal, _, depth) = capsule_vs_sphere(capsule, Vec3::new(0.5, 0.0, 0.0), 0.5)
            .expect("sphere overlaps capsule side");
        assert!((normal - Vec3::X).length() < 1.0e-6);
        assert!((depth - 0.25).abs() < 1.0e-5, "depth {depth}");
    }
}
