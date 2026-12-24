//! EQS（环境查询）——候选点位评分（V535）。
//!
//! UE Environment Query System 的最小语义子集：给一批候选点+查询上下文
//! （目标/障碍/模式），输出评分排序的点位。**纯函数、确定性、零 World 依赖**
//! ——行为树黑板、寻路前置、MCP 工具（`npc.eqs_query`）均可直接消费。
//!
//! v1 几何语义（诚实边界）：
//! - 障碍 = 全高圆柱（2.5D）：LOS 遮挡按 XY 横截面圆与线段求交判定，
//!   不做高度/屋顶（roof_ctx 同级语义归布局驱动消隐批）；
//! - 评分 ∈ [0, 100]，三项加权（LOS/贴近度/距离带），全部线性可解释。

use glam::Vec3;
use serde::{Deserialize, Serialize};

/// 全高圆柱障碍（2.5D 语义：XY 圆 + 视线全高遮挡）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CircleObstacle {
    /// 圆心 XY。
    pub center: [f32; 2],
    /// 半径（米）。
    pub radius: f32,
}

impl CircleObstacle {
    /// 圆柱面到点的水平距离（负值 = 点在圆柱内）。
    fn surface_distance_xz(&self, p: [f32; 3]) -> f32 {
        let dx = p[0] - self.center[0];
        let dz = p[2] - self.center[1];
        (dx * dx + dz * dz).sqrt() - self.radius
    }

    /// 2D 线段-圆相交（本圆柱是否遮挡 from→to 视线）。
    fn segment_blocks(&self, from: [f32; 3], to: [f32; 3]) -> bool {
        let ax = from[0];
        let az = from[2];
        let bx = to[0];
        let bz = to[2];
        let dx = bx - ax;
        let dz = bz - az;
        let len2 = dx * dx + dz * dz;
        if len2 < 1e-9 {
            return false;
        }
        let dxc = self.center[0] - ax;
        let dzc = self.center[1] - az;
        // 线段参数 t ∈ [0,1] 上最近点的平方距离 ≤ r² ⇒ 相交。
        let t = ((dxc * dx + dzc * dz) / len2).clamp(0.0, 1.0);
        let cx = ax + dx * t - self.center[0];
        let cz = az + dz * t - self.center[1];
        cx * cx + cz * cz <= self.radius * self.radius
    }
}

/// 查询模式（V535 双模式）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EqMode {
    /// 找掩护：偏好目标视线被遮挡 + 贴近障碍物。
    Cover,
    /// 交战位：偏好视线通畅 + 距目标处于理想带。
    Engage,
}

/// EQS 查询上下文。
#[derive(Debug, Clone)]
pub struct EqQuery {
    /// 目标点（世界坐标）。
    pub target: [f32; 3],
    pub mode: EqMode,
    /// 全高圆柱障碍表（空 = 无遮挡信息，Cover 退化为距离惩罚、Engage 全通视）。
    pub obstacles: Vec<CircleObstacle>,
    /// Engage 理想距离带下限（米；缺省 8）。
    pub engage_min_range: f32,
    /// Engage 理想距离带上限（米；缺省 20）。
    pub engage_max_range: f32,
    /// Cover 贴近半径（障碍面此距离内加分；缺省 1.5）。
    pub cover_hug_radius: f32,
}

impl Default for EqQuery {
    fn default() -> Self {
        Self {
            target: [0.0; 3],
            mode: EqMode::Cover,
            obstacles: Vec::new(),
            engage_min_range: 8.0,
            engage_max_range: 20.0,
            cover_hug_radius: 1.5,
        }
    }
}

/// 单点评分结果。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct ScoredPoint {
    pub point: [f32; 3],
    /// 综合评分 [0, 100]，越大越好。
    pub score: f32,
    /// 目标视线是否被遮挡（2.5D 横截面判定）。
    pub los_blocked: bool,
    /// 到目标的直线距离（米）。
    pub distance_to_target: f32,
}

impl EqQuery {
    /// 点→目标视线是否被障碍遮挡（2D 横截面：任一圆与线段相交即遮挡）。
    pub fn los_blocked(&self, p: [f32; 3]) -> bool {
        self.obstacles.iter().any(|o| o.segment_blocks(p, self.target))
    }

    /// 单点评分（纯函数）。
    pub fn score_point(&self, point: [f32; 3]) -> ScoredPoint {
        let d = distance_xz_y(point, self.target);
        let los_blocked = self.los_blocked(point);
        let mut score = 0.0f32;
        match self.mode {
            EqMode::Cover => {
                // 掩护主项：视线被遮挡 +40。
                if los_blocked {
                    score += 40.0;
                }
                // 贴近障碍：最近障碍面距离 ≤ hug_radius 内线性 0..30。
                if let Some(nearest) = self
                    .obstacles
                    .iter()
                    .map(|o| o.surface_distance_xz(point).abs())
                    .min_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal))
                {
                    if nearest <= self.cover_hug_radius {
                        score += 30.0 * (1.0 - nearest / self.cover_hug_radius.max(1e-6));
                    }
                }
                // 离目标太近危险（<4m 线性扣到 -20）。
                if d < 4.0 {
                    score -= (4.0 - d) * 5.0;
                }
            }
            EqMode::Engage => {
                // 交战主项：视线通畅 +40。
                if !los_blocked {
                    score += 40.0;
                }
                // 理想距离带 30 分：带内满分；带外每米线性衰减 3 分。
                let (lo, hi) = (self.engage_min_range, self.engage_max_range);
                let band = if d >= lo && d <= hi {
                    30.0
                } else if d < lo {
                    (30.0 - (lo - d) * 3.0).max(0.0)
                } else {
                    (30.0 - (d - hi) * 3.0).max(0.0)
                };
                score += band;
                // 交战位仍偏好某种贴障（利用侧向掩护轴）≥0：无额外项。
            }
        }
        ScoredPoint {
            point,
            score: score.clamp(0.0, 100.0),
            los_blocked,
            distance_to_target: d,
        }
    }

    /// 多点评分并按分数降序排序（稳定：同分保输入序）。
    pub fn score_points(&self, points: &[[f32; 3]]) -> Vec<ScoredPoint> {
        let mut out: Vec<ScoredPoint> = points.iter().map(|&p| self.score_point(p)).collect();
        out.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        out
    }
}

/// 3D 距离（含高度差——水面/高台语义保留）。
fn distance_xz_y(a: [f32; 3], b: [f32; 3]) -> f32 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    Vec3::new(dx, dy, dz).length()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pillar(x: f32, z: f32, r: f32) -> CircleObstacle {
        CircleObstacle { center: [x, z], radius: r }
    }

    #[test]
    fn v535_los_blocked_geometry() {
        let q = EqQuery {
            target: [20.0, 0.0, 0.0],
            obstacles: vec![pillar(10.0, 0.0, 2.0)],
            ..Default::default()
        };
        // 直线穿过圆柱 ⇒ 遮挡。
        assert!(q.los_blocked([0.0, 0.0, 0.0]));
        // 平行偏移 5m（> r=2）⇒ 通畅。
        assert!(!q.los_blocked([0.0, 0.0, 5.0]));
        // 空障碍表 ⇒ 全通畅。
        let q2 = EqQuery { obstacles: vec![], ..Default::default() };
        assert!(!q2.los_blocked([0.0, 0.0, 0.0]));
    }

    #[test]
    fn v535_cover_prefers_blocked_and_adjacent() {
        let q = EqQuery {
            target: [30.0, 0.0, 0.0],
            mode: EqMode::Cover,
            // 墙柱在 (10,3) r=2：p_a 在柱-目标连线的柱后阴影线上（LOS 穿心）；
            // p_b 远离无遮挡。
            obstacles: vec![pillar(10.0, 3.0, 2.0)],
            ..Default::default()
        };
        let p_a = [6.0, 0.0, 3.6]; // 柱后 4m（阴影线），LOS 过柱心
        let p_b = [22.0, 0.0, 18.0]; // 开阔地
        let a = q.score_point(p_a);
        let b = q.score_point(p_b);
        assert!(a.los_blocked, "p_a 应被判遮挡");
        assert!(!b.los_blocked);
        assert!(
            a.score > b.score + 10.0,
            "掩护点应显著优于开阔点（{} vs {}）",
            a.score,
            b.score
        );
    }

    #[test]
    fn v535_engage_prefers_clear_in_band() {
        let q = EqQuery {
            target: [30.0, 0.0, 0.0],
            mode: EqMode::Engage,
            obstacles: vec![pillar(15.0, 2.0, 2.0)],
            engage_min_range: 8.0,
            engage_max_range: 20.0,
            ..Default::default()
        };
        // 带内通畅（距目标 12m，视线偏移 2m>r 恰好擦边——用 4m 偏移保险）。
        let good = q.score_point([18.0, 0.0, 4.0]);
        // 柱后（遮挡）且距离带内。
        let blocked = q.score_point([12.0, 0.0, 1.0]);
        assert!(!good.los_blocked);
        assert!(blocked.los_blocked);
        assert!(good.score > blocked.score + 10.0);
    }

    #[test]
    fn v535_score_points_sorted_desc_and_finite() {
        let q = EqQuery {
            target: [10.0, 0.0, 0.0],
            mode: EqMode::Cover,
            obstacles: vec![pillar(5.0, 0.0, 1.5)],
            ..Default::default()
        };
        let pts = [
            [0.0, 0.0, 0.0],
            [6.5, 0.0, 1.0],
            [30.0, 0.0, 30.0],
            [4.0, 2.0, 0.0],
        ];
        let out = q.score_points(&pts);
        assert_eq!(out.len(), 4);
        for w in out.windows(2) {
            assert!(w[0].score >= w[1].score, "应降序");
        }
        for s in &out {
            assert!(s.score.is_finite() && (0.0..=100.0).contains(&s.score));
            assert!(s.distance_to_target.is_finite());
        }
    }

    #[test]
    fn v535_scores_clamped_zero_to_hundred() {
        // 极端不利点（Cover：开阔+离目标 0 距离 ⇒ 大幅负分 → 夹到 0）。
        let q = EqQuery {
            target: [1.0, 0.0, 0.0],
            mode: EqMode::Cover,
            obstacles: vec![],
            ..Default::default()
        };
        let s = q.score_point([1.0, 0.0, 0.0]);
        assert_eq!(s.score, 0.0);
    }
}
