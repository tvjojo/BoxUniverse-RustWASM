//! 窄相碰撞：把形状对转换成接触流形（manifold）。
//!
//! 受控子集（v1）：
//! - 球-球、盒-盒（**轴对齐 AABB**）、球-盒、平面-球、平面-盒；
//! - 胶囊-球/盒/平面/胶囊（胶囊固定沿 Y 轴）；
//! - 圆柱暂不支持（返回 `None`，由调用方记录缺口）；
//! - 盒体不旋转：v1 只求解位置/线速度，旋转留到后续 OBB 版本。
//!
//! 法线约定：`Manifold::normal` **从 A 指向 B**，穿透深度为正。

use crate::capsule::{self, CapsuleShape};
use crate::{BodyId, Collider, ColliderShape};

use glam::Vec3;

/// 每个流形最多保留的接触点数。
pub const MAX_CONTACT_POINTS: usize = 4;

/// 单个接触点。
#[derive(Debug, Clone, Copy, Default)]
pub struct ContactPoint {
    /// 世界空间接触点。
    pub position: Vec3,
    /// 穿透深度（米，正数）。
    pub penetration: f32,
    /// 累积法向冲量（用于热启动）。
    pub normal_impulse: f32,
    /// 累积切向冲量（两个切线方向）。
    pub tangent_impulse: [f32; 2],
    /// 恢复系数对应的目标分离速度。
    pub velocity_bias: f32,
    /// 累积位置冲量（split impulse，用于伪速度）。
    pub position_impulse: f32,
}

/// 两个刚体之间的一簇接触。
#[derive(Debug, Clone, Copy)]
pub struct Manifold {
    pub body_a: BodyId,
    pub body_b: BodyId,
    /// 从 A 指向 B 的单位法线。
    pub normal: Vec3,
    pub points: [ContactPoint; MAX_CONTACT_POINTS],
    pub count: usize,
    /// 组合摩擦系数。
    pub friction: f32,
    /// 组合恢复系数。
    pub restitution: f32,
    /// 任一碰撞体是触发器时，只发事件、不做碰撞响应。
    pub is_trigger: bool,
}

impl Manifold {
    pub fn points(&self) -> &[ContactPoint] {
        &self.points[..self.count]
    }

    pub fn points_mut(&mut self) -> &mut [ContactPoint] {
        &mut self.points[..self.count]
    }
}

/// 窄相所需的刚体视图（避免 `collide` 依赖整个 `RigidBody`）。
#[derive(Debug, Clone, Copy)]
pub struct BodyView<'a> {
    pub id: BodyId,
    /// 碰撞体中心的世界坐标（刚体位置 + collider 偏移）。
    pub center: Vec3,
    pub collider: &'a Collider,
    pub friction: f32,
    pub restitution: f32,
}

#[derive(Debug, Clone, Copy)]
struct RawContact {
    /// A -> B。
    normal: Vec3,
    points: [Vec3; MAX_CONTACT_POINTS],
    count: usize,
    depth: f32,
}

/// 计算两个碰撞体之间的接触流形。不相交返回 `None`。
pub fn collide(a: BodyView<'_>, b: BodyView<'_>) -> Option<Manifold> {
    let raw = match (a.collider.shape(), b.collider.shape()) {
        (ColliderShape::Sphere(ra), ColliderShape::Sphere(rb)) => {
            sphere_sphere(a.center, *ra, b.center, *rb)
        }
        (ColliderShape::Box(ha), ColliderShape::Box(hb)) => {
            box_box(a.center, *ha, b.center, *hb)
        }
        (ColliderShape::Sphere(radius), ColliderShape::Box(half)) => {
            let (normal, point, depth) = sphere_box(a.center, *radius, b.center, *half)?;
            // A 是球，B 是盒：球->盒 = -(盒->球)。
            Some(single_contact(-normal, point, depth))
        }
        (ColliderShape::Box(half), ColliderShape::Sphere(radius)) => {
            let (normal, point, depth) = sphere_box(b.center, *radius, a.center, *half)?;
            Some(single_contact(normal, point, depth))
        }
        (ColliderShape::Plane { normal, distance }, ColliderShape::Sphere(radius)) => {
            let (n, d) = normalized_plane(*normal, *distance)?;
            let (normal, point, depth) = plane_sphere(n, d, b.center, *radius)?;
            Some(single_contact(normal, point, depth))
        }
        (ColliderShape::Sphere(radius), ColliderShape::Plane { normal, distance }) => {
            let (n, d) = normalized_plane(*normal, *distance)?;
            let (normal, point, depth) = plane_sphere(n, d, a.center, *radius)?;
            Some(single_contact(-normal, point, depth))
        }
        (ColliderShape::Plane { normal, distance }, ColliderShape::Box(half)) => {
            let (n, d) = normalized_plane(*normal, *distance)?;
            let (normal, point, depth) = plane_box(n, d, b.center, *half)?;
            Some(single_contact(normal, point, depth))
        }
        (ColliderShape::Box(half), ColliderShape::Plane { normal, distance }) => {
            let (n, d) = normalized_plane(*normal, *distance)?;
            let (normal, point, depth) = plane_box(n, d, a.center, *half)?;
            Some(single_contact(-normal, point, depth))
        }
        (ColliderShape::Capsule { radius, height }, ColliderShape::Sphere(sphere_radius)) => {
            let (normal, point, depth) = capsule::capsule_vs_sphere(
                capsule_shape(a.center, *height, *radius),
                b.center,
                *sphere_radius,
            )?;
            Some(single_contact(normal, point, depth))
        }
        (ColliderShape::Sphere(sphere_radius), ColliderShape::Capsule { radius, height }) => {
            let (normal, point, depth) = capsule::capsule_vs_sphere(
                capsule_shape(b.center, *height, *radius),
                a.center,
                *sphere_radius,
            )?;
            // 胶囊 -> 球，反过来就是 球 -> 胶囊。
            Some(single_contact(-normal, point, depth))
        }
        (ColliderShape::Capsule { radius, height }, ColliderShape::Box(half)) => {
            let (normal, point, depth) = capsule::capsule_vs_box(
                capsule_shape(a.center, *height, *radius),
                b.center,
                *half,
            )?;
            // 盒 -> 胶囊，反过来就是 胶囊 -> 盒。
            Some(single_contact(-normal, point, depth))
        }
        (ColliderShape::Box(half), ColliderShape::Capsule { radius, height }) => {
            let (normal, point, depth) = capsule::capsule_vs_box(
                capsule_shape(b.center, *height, *radius),
                a.center,
                *half,
            )?;
            Some(single_contact(normal, point, depth))
        }
        (
            ColliderShape::Capsule { radius, height },
            ColliderShape::Plane { normal, distance },
        ) => {
            let (n, d) = normalized_plane(*normal, *distance)?;
            let (normal, point, depth) = capsule::capsule_vs_plane(
                capsule_shape(a.center, *height, *radius),
                n,
                d,
            )?;
            // 平面 -> 胶囊，反过来就是 胶囊 -> 平面。
            Some(single_contact(-normal, point, depth))
        }
        (
            ColliderShape::Plane { normal, distance },
            ColliderShape::Capsule { radius, height },
        ) => {
            let (n, d) = normalized_plane(*normal, *distance)?;
            let (normal, point, depth) = capsule::capsule_vs_plane(
                capsule_shape(b.center, *height, *radius),
                n,
                d,
            )?;
            Some(single_contact(normal, point, depth))
        }
        (ColliderShape::Capsule { radius: ra, height: ha }, ColliderShape::Capsule { radius: rb, height: hb }) => {
            let (normal, point, depth) = capsule::capsule_vs_capsule(
                capsule_shape(a.center, *ha, *ra),
                capsule_shape(b.center, *hb, *rb),
            )?;
            Some(single_contact(normal, point, depth))
        }
        // 受控子集之外：圆柱/平面-平面。
        _ => None,
    }?;

    let mut points = [ContactPoint::default(); MAX_CONTACT_POINTS];
    for (slot, position) in points.iter_mut().zip(raw.points.iter()).take(raw.count) {
        slot.position = *position;
        slot.penetration = raw.depth;
    }

    Some(Manifold {
        body_a: a.id,
        body_b: b.id,
        normal: raw.normal,
        points,
        count: raw.count,
        friction: (a.friction * b.friction).sqrt(),
        restitution: a.restitution.max(b.restitution),
        is_trigger: a.collider.is_trigger() || b.collider.is_trigger(),
    })
}

fn single_contact(normal: Vec3, point: Vec3, depth: f32) -> RawContact {
    RawContact {
        normal,
        points: [point; MAX_CONTACT_POINTS],
        count: 1,
        depth,
    }
}

fn capsule_shape(center: Vec3, height: f32, radius: f32) -> CapsuleShape {
    CapsuleShape::new(center, height, radius)
}

fn normalized_plane(normal: Vec3, distance: f32) -> Option<(Vec3, f32)> {
    let length = normal.length();
    if length < 1.0e-6 {
        return None;
    }
    Some((normal / length, distance / length))
}

fn sphere_sphere(ca: Vec3, ra: f32, cb: Vec3, rb: f32) -> Option<RawContact> {
    let delta = cb - ca;
    let distance = delta.length();
    let radius = ra + rb;
    if distance >= radius {
        return None;
    }
    let normal = if distance > 1.0e-6 {
        delta / distance
    } else {
        Vec3::Y
    };
    let depth = radius - distance;
    let point = ca + normal * (ra - depth * 0.5);
    Some(single_contact(normal, point, depth))
}

fn box_box(ca: Vec3, ha: Vec3, cb: Vec3, hb: Vec3) -> Option<RawContact> {
    let delta = cb - ca;
    let overlap = ha + hb - delta.abs();
    if overlap.x <= 0.0 || overlap.y <= 0.0 || overlap.z <= 0.0 {
        return None;
    }

    // 最小穿透轴即为分离轴。
    let axis = if overlap.x <= overlap.y && overlap.x <= overlap.z {
        0
    } else if overlap.y <= overlap.z {
        1
    } else {
        2
    };
    let depth = overlap[axis];
    let sign = if delta[axis] < 0.0 { -1.0 } else { 1.0 };
    let mut normal = Vec3::ZERO;
    normal[axis] = sign;

    // 两盒在三个轴上的重叠区间。
    let min_a = ca - ha;
    let max_a = ca + ha;
    let min_b = cb - hb;
    let max_b = cb + hb;
    let lo = min_a.max(min_b);
    let hi = max_a.min(max_b);

    // v1 盒体不旋转：4 个角点对应完全相同的约束（无法产生力矩），
    // 因此只保留重叠中心 1 个点，既等价又把求解量降到 1/4。
    // 引入 OBB/旋转后需要恢复多点流形。
    let point = (lo + hi) * 0.5;

    Some(single_contact(normal, point, depth))
}

/// 球与轴对齐盒。返回（盒 -> 球 的法线，接触点，深度）。
fn sphere_box(cs: Vec3, radius: f32, cb: Vec3, half: Vec3) -> Option<(Vec3, Vec3, f32)> {
    let local = cs - cb;
    let closest = local.clamp(-half, half);
    let offset = local - closest;
    let distance_sq = offset.length_squared();

    if distance_sq > radius * radius {
        return None;
    }

    if distance_sq > 1.0e-12 {
        let distance = distance_sq.sqrt();
        let normal = offset / distance;
        return Some((normal, cb + closest, radius - distance));
    }

    // 球心在盒内：沿最近的面推出。
    let face_distance = half - local.abs();
    let axis = if face_distance.x <= face_distance.y && face_distance.x <= face_distance.z {
        0
    } else if face_distance.y <= face_distance.z {
        1
    } else {
        2
    };
    let mut normal = Vec3::ZERO;
    normal[axis] = if local[axis] < 0.0 { -1.0 } else { 1.0 };
    Some((normal, cs, radius + face_distance[axis]))
}

/// 平面与球。返回（平面 -> 球 的法线，接触点，深度）。
fn plane_sphere(normal: Vec3, distance: f32, center: Vec3, radius: f32) -> Option<(Vec3, Vec3, f32)> {
    let signed = normal.dot(center) - distance;
    if signed >= radius {
        return None;
    }
    let point = center - normal * radius;
    Some((normal, point, radius - signed))
}

/// 平面与轴对齐盒。返回（平面 -> 盒 的法线，接触点，深度）。
fn plane_box(normal: Vec3, distance: f32, center: Vec3, half: Vec3) -> Option<(Vec3, Vec3, f32)> {
    let extent = half.x * normal.x.abs() + half.y * normal.y.abs() + half.z * normal.z.abs();
    let signed = normal.dot(center) - distance;
    let depth = extent - signed;
    if depth <= 0.0 {
        return None;
    }
    let point = center - normal * extent;
    Some((normal, point, depth))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view<'a>(id: BodyId, center: Vec3, collider: &'a Collider) -> BodyView<'a> {
        BodyView {
            id,
            center,
            collider,
            friction: 0.5,
            restitution: 0.0,
        }
    }

    #[test]
    fn overlapping_boxes_produce_upward_normal() {
        let a = Collider::cuboid(0.5, 0.5, 0.5);
        let b = Collider::cuboid(0.5, 0.5, 0.5);
        let manifold = collide(
            view(1, Vec3::new(0.0, 0.5, 0.0), &a),
            view(2, Vec3::new(0.0, 1.45, 0.0), &b),
        )
        .expect("boxes overlap by 0.05");
        assert!((manifold.normal - Vec3::Y).length() < 1.0e-6);
        assert!((manifold.points()[0].penetration - 0.05).abs() < 1.0e-5);
        assert!(manifold.count >= 1);
    }

    #[test]
    fn separated_boxes_have_no_contact() {
        let a = Collider::cuboid(0.5, 0.5, 0.5);
        let b = Collider::cuboid(0.5, 0.5, 0.5);
        assert!(collide(
            view(1, Vec3::ZERO, &a),
            view(2, Vec3::new(0.0, 1.01, 0.0), &b)
        )
        .is_none());
    }

    #[test]
    fn sphere_box_contact_normal_points_out_of_box() {
        let sphere = Collider::sphere(0.5);
        let cube = Collider::cuboid(0.5, 0.5, 0.5);
        // A = box, B = sphere, sphere above box => A->B = +Y.
        let manifold = collide(
            view(1, Vec3::ZERO, &cube),
            view(2, Vec3::new(0.0, 0.9, 0.0), &sphere),
        )
        .expect("sphere overlaps box top");
        assert!((manifold.normal - Vec3::Y).length() < 1.0e-6);
        assert!((manifold.points()[0].penetration - 0.1).abs() < 1.0e-5);
    }

    #[test]
    fn plane_stops_sphere_and_box() {
        let plane = Collider::plane(Vec3::Y, 0.0);
        let sphere = Collider::sphere(0.5);
        let cube = Collider::cuboid(0.5, 0.5, 0.5);

        let s = collide(
            view(1, Vec3::ZERO, &plane),
            view(2, Vec3::new(0.0, 0.4, 0.0), &sphere),
        )
        .expect("sphere intersects plane");
        assert!((s.points()[0].penetration - 0.1).abs() < 1.0e-5);

        let b = collide(
            view(1, Vec3::ZERO, &plane),
            view(2, Vec3::new(0.0, 0.25, 0.0), &cube),
        )
        .expect("box intersects plane");
        assert!((b.points()[0].penetration - 0.25).abs() < 1.0e-5);
    }

    #[test]
    fn capsule_collides_with_sphere_box_plane_and_capsule() {
        let capsule = Collider::capsule(0.5, 1.0);
        let sphere = Collider::sphere(0.5);
        let cube = Collider::cuboid(0.5, 0.5, 0.5);
        let plane = Collider::plane(Vec3::Y, 0.0);

        // 胶囊中心在 y=1.0，底部球心 y=0.5；球心 y=0.6 处重叠。
        let vs_sphere = collide(
            view(1, Vec3::new(0.0, 1.0, 0.0), &capsule),
            view(2, Vec3::new(0.0, 0.6, 0.0), &sphere),
        )
        .expect("capsule overlaps sphere");
        assert!((vs_sphere.normal - Vec3::Y).length() < 1.0e-5);

        // 胶囊竖直穿过盒子上方：底部球心 y=0.6，盒顶 0.5，重叠 0.4。
        let vs_box = collide(
            view(1, Vec3::new(0.0, 1.0, 0.0), &capsule),
            view(2, Vec3::ZERO, &cube),
        )
        .expect("capsule overlaps box");
        assert!((vs_box.normal - Vec3::NEG_Y).length() < 1.0e-5);

        let vs_plane = collide(
            view(1, Vec3::new(0.0, 0.8, 0.0), &capsule),
            view(2, Vec3::ZERO, &plane),
        )
        .expect("capsule overlaps plane");
        assert!((vs_plane.normal - Vec3::NEG_Y).length() < 1.0e-5);

        let vs_capsule = collide(
            view(1, Vec3::new(0.0, 1.0, 0.0), &capsule),
            view(2, Vec3::new(0.8, 1.0, 0.0), &capsule),
        )
        .expect("capsules overlap side by side");
        assert!((vs_capsule.normal - Vec3::X).length() < 1.0e-5);
    }

    #[test]
    fn capsule_resting_on_plane_has_upward_contact() {
        let capsule = Collider::capsule(0.25, 0.8);
        let plane = Collider::plane(Vec3::Y, 0.0);
        // 胶囊最低点 = 0.6 - 0.4 - 0.25 = -0.05 -> 穿透 0.05。
        let manifold = collide(
            view(1, Vec3::new(0.0, 0.6, 0.0), &capsule),
            view(2, Vec3::ZERO, &plane),
        )
        .expect("capsule touches plane");
        assert!((manifold.normal - Vec3::NEG_Y).length() < 1.0e-5);
        assert!((manifold.points()[0].penetration - 0.05).abs() < 1.0e-4);
    }
}
