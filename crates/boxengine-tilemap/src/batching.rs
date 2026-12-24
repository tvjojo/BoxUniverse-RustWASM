//! 脏矩形跟踪与渲染合批辅助（批AWK #U-14 R1，2026-10-24）。
//!
//! 游戏侧现状是"瓦片每帧全量重推、无脏矩形"（批26 §3 实证）；本模块给出
//! 增量面的最小引擎承载：
//! - [`TilemapDirtyRect`]：编辑期 `mark`，消费端 `take` 得合并脏区（格坐标），
//!   供 GPU 增量上传/实例重建只做有变化的部分；
//! - 配合 `Tilemap::tiles_in_rect`（视口剔除查询）构成 R1 的"只重建视口内
//!   且有变化的瓦片"闭环。

/// 格坐标脏矩形（并集累积，`take` 一次性取走）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TilemapDirtyRect {
    min: Option<(i32, i32)>,
    max: Option<(i32, i32)>,
}

impl TilemapDirtyRect {
    pub fn new() -> Self {
        Self::default()
    }

    /// 标记单格脏。
    pub fn mark(&mut self, x: i32, y: i32) {
        self.mark_rect(x, y, x, y);
    }

    /// 标记闭区间格矩形脏（参数序自动归一）。
    pub fn mark_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let (x0, x1) = (x0.min(x1), x0.max(x1));
        let (y0, y1) = (y0.min(y1), y0.max(y1));
        self.min = Some(match self.min {
            Some((mx, my)) => (mx.min(x0), my.min(y0)),
            None => (x0, y0),
        });
        self.max = Some(match self.max {
            Some((mx, my)) => (mx.max(x1), my.max(y1)),
            None => (x1, y1),
        });
    }

    /// 是否有未取走的脏区。
    pub fn is_dirty(&self) -> bool {
        self.min.is_some()
    }

    /// 取走并清零：返回 `(min_x, min_y, w, h)`（格坐标）；无脏区返回 None。
    pub fn take(&mut self) -> Option<(i32, i32, i32, i32)> {
        let min = self.min.take()?;
        let max = self.max.take()?;
        Some((min.0, min.1, max.0 - min.0 + 1, max.1 - min.1 + 1))
    }

    /// 清空（不取）。
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// 合批辅助：脏矩形 + 视口剔除的编辑-渲染闭环载体。
///
/// 典型帧循环：编辑事件 `batcher.mark(x, y)` → 渲染帧 `take_dirty()` 得脏区
/// → `Tilemap::tiles_in_rect` 只对脏区（∩ 视口）重建实例。
#[derive(Debug, Clone, Default)]
pub struct TilemapBatcher {
    dirty: TilemapDirtyRect,
}

impl TilemapBatcher {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mark(&mut self, x: i32, y: i32) {
        self.dirty.mark(x, y);
    }

    pub fn mark_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.dirty.mark_rect(x0, y0, x1, y1);
    }

    /// 取走脏区（透传 [`TilemapDirtyRect::take`]）。
    pub fn take_dirty(&mut self) -> Option<(i32, i32, i32, i32)> {
        self.dirty.take()
    }

    /// 视口剔除的合批项：`(col, row, tile_id)` 列表（`render_2d::
    /// tilemap_to_instances` 的直接输入形态），只含闭区间视口内的瓦片。
    pub fn batch_in_rect(
        &self,
        map: &crate::Tilemap,
        min_x: i32,
        min_y: i32,
        max_x: i32,
        max_y: i32,
    ) -> Vec<(i32, i32, u32)> {
        map.tiles_in_rect(min_x, min_y, max_x, max_y)
            .into_iter()
            .map(|(pos, tile)| (pos.x, pos.y, tile.tile_id))
            .collect()
    }

    /// 批AWK #U-14 R1 基准口径（awk14_r1_cull_bench）：与视口剔除**同产物**
    /// 的旧形态对照——全量瓦片 → (x, y, tile_id)（"每帧全量重推"的帧产物）。
    pub fn batch_all(&self, map: &crate::Tilemap) -> Vec<(i32, i32, u32)> {
        map.tiles()
            .iter()
            .map(|(pos, tile)| (pos.x, pos.y, tile.tile_id))
            .collect()
    }

    /// V673（#U-42 R3）：分块世界的视口合批项——[`crate::ChunkedTilemap::
    /// visible_tiles`] → `(col, row, tile_id)`（[`crate::render_2d` 桥同款
    /// `tilemap_to_instances` 输入形态]）。只含已加载块视口内瓦片；与单图
    /// [`Self::batch_in_rect`] 全图产物逐格相等（awk42 钉）。
    pub fn batch_chunked_visible(
        &self,
        world: &crate::chunked::ChunkedTilemap,
        min_x: i32,
        min_y: i32,
        max_x: i32,
        max_y: i32,
    ) -> Vec<(i32, i32, u32)> {
        world
            .visible_tiles(min_x, min_y, max_x, max_y)
            .into_iter()
            .map(|(pos, tile)| (pos.x, pos.y, tile.tile_id))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CellPos, Tile, Tilemap};
    use glam::Vec2;

    #[test]
    fn awk14_dirty_rect_union_and_take() {
        let mut d = TilemapDirtyRect::new();
        assert!(!d.is_dirty());
        assert!(d.take().is_none());

        d.mark(3, 5);
        assert_eq!(d.take(), Some((3, 5, 1, 1)));
        assert!(!d.is_dirty(), "take 后清零");

        d.mark_rect(2, 2, 4, 4);
        d.mark(9, 1); // 参数序归一 + 并集外扩
        assert_eq!(d.take(), Some((2, 1, 8, 4)));
    }

    #[test]
    fn awk14_batch_in_rect_culls_viewport() {
        let mut map = Tilemap::new(Vec2::new(16.0, 16.0));
        for x in 0..10 {
            map.set_tile(CellPos::new(x, 0), Tile::new(1));
        }
        map.set_tile(CellPos::new(50, 50), Tile::new(2)); // 视口外

        let b = TilemapBatcher::new();
        let items = b.batch_in_rect(&map, 0, 0, 5, 1);
        assert_eq!(items.len(), 6, "只含视口内 6 格");
        assert!(items.iter().all(|&(_, _, id)| id == 1), "视口外的 id=2 不得出现");

        // 全量对照：覆盖全部瓦片格的矩形（**必须用地图真实边界**——
        // tiles_in_rect 是 O(矩形) 直查语义，i32 半界"全量"矩形 = 十亿格
        // 遍历（awk14_r1_cull_bench 立项时的 rect-lookup 重写在此实测死锁）。
        assert_eq!(b.batch_in_rect(&map, 0, 0, 59, 59).len(), 11);
    }

    #[test]
    fn awk14_edit_render_loop() {
        let mut map = Tilemap::new(Vec2::new(8.0, 8.0));
        let mut batcher = TilemapBatcher::new();

        // 编辑两处 → 取脏区 → 只重建脏区瓦片。
        map.set_tile(CellPos::new(1, 1), Tile::new(7));
        batcher.mark(1, 1);
        map.set_tile(CellPos::new(3, 2), Tile::new(8));
        batcher.mark(3, 2);

        let dirty = batcher.take_dirty().unwrap();
        assert_eq!(dirty, (1, 1, 3, 2));
        let rebuilt = batcher.batch_in_rect(&map, dirty.0, dirty.1, dirty.0 + dirty.2 as i32 - 1, dirty.1 + dirty.3 as i32 - 1);
        assert_eq!(rebuilt.len(), 2, "脏区内恰两块瓦片");
    }
}
