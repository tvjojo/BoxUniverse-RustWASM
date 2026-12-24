//! 宽相碰撞筛选：sweep-and-prune（沿 X 轴扫描）。
//!
//! 只负责把"可能相交"的 AABB 对交给窄相，不做精确判定。
//! 输出按 `(BodyId, BodyId)` 排序并去重，保证求解顺序与哈希顺序无关。

use crate::BodyId;
use glam::Vec3;

/// 宽相输入：一个刚体的世界空间 AABB。
#[derive(Debug, Clone, Copy)]
pub struct AabbEntry {
    pub id: BodyId,
    pub min: Vec3,
    pub max: Vec3,
}

impl AabbEntry {
    pub fn new(id: BodyId, min: Vec3, max: Vec3) -> Self {
        Self { id, min, max }
    }

    #[inline]
    fn overlaps(&self, other: &Self) -> bool {
        self.min.x <= other.max.x
            && self.max.x >= other.min.x
            && self.min.y <= other.max.y
            && self.max.y >= other.min.y
            && self.min.z <= other.max.z
            && self.max.z >= other.min.z
    }
}

/// 返回候选碰撞对，`a < b`，升序、无重复。
pub fn sweep_and_prune(entries: &[AabbEntry]) -> Vec<(BodyId, BodyId)> {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_unstable_by(|&i, &j| {
        entries[i]
            .min
            .x
            .total_cmp(&entries[j].min.x)
            .then_with(|| entries[i].id.cmp(&entries[j].id))
    });

    let mut pairs = Vec::new();
    for (position, &i) in order.iter().enumerate() {
        let a = &entries[i];
        for &j in &order[position + 1..] {
            let b = &entries[j];
            // 已按 min.x 排序：一旦 b 的起点越过 a 的终点，后续都不可能相交。
            if b.min.x > a.max.x {
                break;
            }
            if !a.overlaps(b) {
                continue;
            }
            let pair = if a.id < b.id {
                (a.id, b.id)
            } else {
                (b.id, a.id)
            };
            pairs.push(pair);
        }
    }

    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: BodyId, x: f32, half: f32) -> AabbEntry {
        AabbEntry::new(id, Vec3::new(x - half, -half, -half), Vec3::new(x + half, half, half))
    }

    #[test]
    fn emits_touching_and_overlapping_pairs_only() {
        let entries = [entry(3, 0.0, 0.5), entry(1, 0.9, 0.5), entry(2, 5.0, 0.5)];
        let pairs = sweep_and_prune(&entries);
        assert_eq!(pairs, vec![(1, 3)]);
    }

    #[test]
    fn pairs_are_sorted_and_deduplicated() {
        let entries = [entry(10, 0.0, 1.0), entry(4, 0.5, 1.0), entry(7, 1.0, 1.0)];
        let pairs = sweep_and_prune(&entries);
        assert_eq!(pairs, vec![(4, 7), (4, 10), (7, 10)]);
    }

    #[test]
    fn empty_input_is_empty() {
        assert!(sweep_and_prune(&[]).is_empty());
    }
}
