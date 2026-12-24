//! 空间索引 → JS：SAH BVH 的 AABB 查询、最近射线与重叠对。
//!
//! 输入是扁平的盒集合：`ids[i]` 配 `mins[3i..3i+3]` / `maxs[3i..3i+3]`。
//! 构建后只读；动态增删请重建（上游设计如此：60 体重建是毫秒级）。
//!
//! 返回布局：
//! - `ray_cast` → `[id, t]`（最近命中，`t` 按 `dir` 长度计），未命中 `undefined`；
//! - `query_overlap_aabb` → `[id, …]`（无序）；
//! - `overlap_pairs` → `[a, b, …]`（调用方的 id，不是下标；每对按 id 升序，同一对只出现一次）；
//! - `bounds` → `[min_x, min_y, min_z, max_x, max_y, max_z]`，空树为 `undefined`。

use boxengine_bvh::{Aabb, Bvh as CoreBvh, BvhItem};
use glam::Vec3;
use wasm_bindgen::prelude::*;

/// 校验三个数组的长度关系；不合法时给出可操作的说明。
fn validate_boxes(ids: usize, mins: usize, maxs: usize) -> Result<(), String> {
    if mins % 3 != 0 || maxs % 3 != 0 {
        return Err(format!("mins / maxs 的长度必须是 3 的倍数（实际 {mins} / {maxs}）"));
    }
    if ids != mins / 3 || ids != maxs / 3 {
        return Err(format!("ids 长度 {ids} 与盒数 {} 不一致", mins / 3));
    }
    Ok(())
}

fn checked(
    ids: &[u32],
    mins: &[f32],
    maxs: &[f32],
) -> Result<Vec<BvhItem>, String> {
    validate_boxes(ids.len(), mins.len(), maxs.len())?;
    Ok(ids
        .iter()
        .enumerate()
        .map(|(i, id)| BvhItem {
            id: *id,
            aabb: Aabb::new(
                Vec3::new(mins[i * 3], mins[i * 3 + 1], mins[i * 3 + 2]),
                Vec3::new(maxs[i * 3], maxs[i * 3 + 1], maxs[i * 3 + 2]),
            ),
        })
        .collect())
}

/// SAH BVH。
#[wasm_bindgen]
pub struct Bvh {
    inner: CoreBvh,
}

#[wasm_bindgen]
impl Bvh {
    /// 用一组盒构建：`ids` 是调用方的 id，`mins` / `maxs` 是每个盒的最小 / 最大角点。
    #[wasm_bindgen(constructor)]
    pub fn new(ids: &[u32], mins: &[f32], maxs: &[f32]) -> Result<Bvh, JsValue> {
        let items = checked(ids, mins, maxs).map_err(|e| JsValue::from_str(&e))?;
        Ok(Bvh { inner: CoreBvh::build(items) })
    }

    pub fn item_count(&self) -> usize {
        self.inner.item_count()
    }

    pub fn node_count(&self) -> usize {
        self.inner.node_count()
    }

    /// 最近射线命中 `[id, t]`；`dir` 不必归一化；未命中返回 `undefined`。
    #[allow(clippy::too_many_arguments)]
    pub fn ray_cast(&self, ox: f32, oy: f32, oz: f32, dx: f32, dy: f32, dz: f32, max_t: f32) -> Option<Vec<f32>> {
        self.inner
            .ray_cast(Vec3::new(ox, oy, oz), Vec3::new(dx, dy, dz), max_t)
            .map(|hit| vec![hit.id as f32, hit.t])
    }

    /// 与给定盒重叠的 id 列表（无序）。
    #[allow(clippy::too_many_arguments)]
    pub fn query_overlap_aabb(&self, min_x: f32, min_y: f32, min_z: f32, max_x: f32, max_y: f32, max_z: f32) -> Vec<u32> {
        self.inner.query_overlap_aabb(Vec3::new(min_x, min_y, min_z), Vec3::new(max_x, max_y, max_z))
    }

    /// 互相重叠的项对 `[a, b, …]`（调用方的 id，每对按 id 升序）——宽相位候选对。
    /// 上游返回的是项下标；这里换算成 id，调用方不需要知道插入顺序。
    pub fn overlap_pairs(&self) -> Vec<u32> {
        let items = self.inner.items();
        let mut out = Vec::new();
        for (i, j) in self.inner.self_overlap_pairs() {
            let (a, b) = (items[i as usize].id, items[j as usize].id);
            out.push(a.min(b));
            out.push(a.max(b));
        }
        out
    }

    /// 整棵树的包围盒 `[min_x, min_y, min_z, max_x, max_y, max_z]`；空树返回 `undefined`。
    pub fn bounds(&self) -> Option<Vec<f32>> {
        let items = self.inner.items();
        if items.is_empty() {
            return None;
        }
        let mut union = items[0].aabb;
        for item in &items[1..] {
            union = union.union(&item.aabb);
        }
        Some(vec![union.min.x, union.min.y, union.min.z, union.max.x, union.max.y, union.max.z])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validation_reports_actionable_errors() {
        assert!(validate_boxes(2, 6, 6).is_ok());
        assert!(validate_boxes(0, 0, 0).is_ok());
        let error = validate_boxes(2, 5, 6).unwrap_err();
        assert!(error.contains("3 的倍数"), "{error}");
        let error = validate_boxes(2, 9, 9).unwrap_err();
        assert!(error.contains("不一致"), "{error}");
    }

    #[test]
    fn build_answers_queries_and_ray_casts() {
        // Three unit boxes along +x at x = 0, 2, 4 (ids 10, 11, 12).
        let ids = [10u32, 11, 12];
        let mins = [0.0, 0.0, 0.0, 2.0, 0.0, 0.0, 4.0, 0.0, 0.0];
        let maxs = [1.0, 1.0, 1.0, 3.0, 1.0, 1.0, 5.0, 1.0, 1.0];
        let bvh = Bvh::new(&ids, &mins, &maxs).unwrap();
        assert_eq!(bvh.item_count(), 3);
        assert!(bvh.node_count() > 0);
        assert_eq!(bvh.bounds().unwrap(), vec![0.0, 0.0, 0.0, 5.0, 1.0, 1.0]);

        // Ray from the left along +x: hits id 10 first, then 11, then 12.
        let hit = bvh.ray_cast(-2.0, 0.5, 0.5, 1.0, 0.0, 0.0, 100.0).unwrap();
        assert_eq!(hit[0], 10.0);
        assert!((hit[1] - 2.0).abs() < 1e-5, "{hit:?}");
        let beyond = bvh.ray_cast(-2.0, 0.5, 0.5, 1.0, 0.0, 0.0, 1.0);
        assert!(beyond.is_none(), "max_t 太短");
        let miss = bvh.ray_cast(-2.0, 5.0, 5.0, 1.0, 0.0, 0.0, 100.0);
        assert!(miss.is_none());

        let hits = bvh.query_overlap_aabb(2.5, -1.0, -1.0, 4.5, 2.0, 2.0);
        let mut sorted = hits.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, vec![11, 12], "{hits:?}");
        assert!(bvh.query_overlap_aabb(10.0, 10.0, 10.0, 11.0, 11.0, 11.0).is_empty());

        assert!(bvh.overlap_pairs().is_empty(), "三个盒子互不相交");

        // Overlapping boxes: the pair is reported with the caller's ids (not insertion indices).
        let overlapping = Bvh::new(&[5, 9], &[0.0, 0.0, 0.0, 0.5, 0.5, 0.0], &[1.0, 1.0, 1.0, 1.5, 1.5, 1.0]).unwrap();
        assert_eq!(overlapping.overlap_pairs(), vec![5, 9]);
    }

    #[test]
    fn empty_tree_is_usable() {
        let bvh = Bvh::new(&[], &[], &[]).unwrap();
        assert_eq!(bvh.item_count(), 0);
        assert!(bvh.ray_cast(0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 10.0).is_none());
        assert!(bvh.query_overlap_aabb(-1.0, -1.0, -1.0, 1.0, 1.0, 1.0).is_empty());
        assert!(bvh.bounds().is_none());
    }
}