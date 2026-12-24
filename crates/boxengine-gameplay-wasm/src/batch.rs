//! 瓦片合批 → JS：脏矩形跟踪 + 视口合批项（`[x, y, tile_id, …]`）。
//!
//! 这是"把瓦片数据变成渲染输入"的那一步：每帧只重推脏矩形，或按视口裁剪。
//! 本类不绘制任何东西 —— 输出直接喂给调用方的渲染器。
//!
//! 返回布局：
//! - `take_dirty()` → `[min_x, min_y, w, h]`（格坐标，宽高 ≥ 1），没有脏区为 `undefined`；
//! - `batch_all` / `batch_in_rect` / `batch_chunked_visible` → `[x, y, tile_id, …]`。

use crate::tilemap::{ChunkedTilemap, Tilemap};
use boxengine_tilemap::batching::TilemapBatcher;
use wasm_bindgen::prelude::*;

fn flatten(items: Vec<(i32, i32, u32)>) -> Vec<i32> {
    let mut out = Vec::with_capacity(items.len() * 3);
    for (x, y, id) in items {
        out.push(x);
        out.push(y);
        out.push(id as i32);
    }
    out
}

/// 瓦片合批器（脏矩形 + 视口裁剪）。
#[wasm_bindgen]
pub struct TileBatch {
    batcher: TilemapBatcher,
}

#[wasm_bindgen]
impl TileBatch {
    #[wasm_bindgen(constructor)]
    pub fn new() -> TileBatch {
        TileBatch { batcher: TilemapBatcher::new() }
    }

    /// 标记单格为脏。
    pub fn mark(&mut self, x: i32, y: i32) {
        self.batcher.mark(x, y);
    }

    /// 标记一块矩形为脏（闭区间）。
    pub fn mark_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.batcher.mark_rect(x0, y0, x1, y1);
    }

    /// 取出并清空脏矩形 `[min_x, min_y, w, h]`；没有脏区返回 `undefined`（这本身就是"是否干净"）。
    pub fn take_dirty(&mut self) -> Option<Vec<i32>> {
        self.batcher.take_dirty().map(|(x0, y0, x1, y1)| vec![x0, y0, x1, y1])
    }

    /// 全量合批 `[x, y, tile_id, …]`（行主序）。
    pub fn batch_all(&self, map: &Tilemap) -> Vec<i32> {
        flatten(self.batcher.batch_all(map.map()))
    }

    /// 视口内合批（闭区间）；只遍历矩形内的瓦片。
    pub fn batch_in_rect(&self, map: &Tilemap, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<i32> {
        flatten(self.batcher.batch_in_rect(map.map(), x0, y0, x1, y1))
    }

    /// 分块世界：只取已加载块在视口内的瓦片。
    pub fn batch_chunked_visible(&self, world: &ChunkedTilemap, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<i32> {
        flatten(self.batcher.batch_chunked_visible(world.map(), x0, y0, x1, y1))
    }
}

impl Default for TileBatch {
    fn default() -> Self {
        TileBatch::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dirty_rect_unions_and_takes_once() {
        let mut batch = TileBatch::new();
        assert_eq!(batch.take_dirty(), None, "还没有脏区");
        batch.mark(3, 4);
        assert_eq!(batch.take_dirty(), Some(vec![3, 4, 1, 1]), "min_x, min_y, w, h");
        assert_eq!(batch.take_dirty(), None, "take 之后清空");

        batch.mark_rect(1, 2, 5, 6);
        batch.mark(0, 0);
        assert_eq!(batch.take_dirty(), Some(vec![0, 0, 6, 7]), "脏矩形合并：min (0,0)，max (5,6)");
        assert_eq!(batch.take_dirty(), None);
    }

    #[test]
    fn batches_match_the_map_contents() {
        let mut map = Tilemap::new(16.0, 16.0);
        map.fill_rect(0, 0, 3, 3, 1);
        map.set_tile(5, 5, 7);
        let batch = TileBatch::new();
        let all = batch.batch_all(&map);
        assert_eq!(all.len(), map.tile_count() * 3);
        assert!(all.chunks_exact(3).any(|c| c == [5, 5, 7]));
        let window = batch.batch_in_rect(&map, 2, 2, 5, 5);
        assert_eq!(window, vec![2, 2, 1, 3, 2, 1, 2, 3, 1, 3, 3, 1, 5, 5, 7], "行主序、闭区间");
    }

    #[test]
    fn chunked_batches_only_cover_loaded_chunks() {
        let mut world = ChunkedTilemap::new(16.0, 16.0, 8);
        world.set_tile(1, 1, 1);
        world.set_tile(20, 20, 2);
        let batch = TileBatch::new();
        let first = batch.batch_chunked_visible(&world, 0, 0, 7, 7);
        assert_eq!(first, vec![1, 1, 1], "第二个瓦片在未加载的块里");
        let far = batch.batch_chunked_visible(&world, 0, 0, 31, 31);
        assert_eq!(far, vec![1, 1, 1, 20, 20, 2]);
    }
}