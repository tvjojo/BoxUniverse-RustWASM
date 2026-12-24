//! 分块流式瓦片容器（批AWK #U-14 R3，2026-10-24）。
//!
//! 传奇3 式大陆级 / 魔域·JX2 式连续大世界的地基：把世界按 `chunk_size`（格）
//! 切块存储，视口查询只触达相交 chunk，远离视口的 chunk 可卸载（内存上限
//! 与"进图整建"的替代）。chunk 内复用 [`crate::Tilemap`]（serde/调色板/
//! 规则瓦片原样可用）。

use crate::{CellPos, Tile, Tilemap};
use glam::Vec2;
use std::collections::HashMap;

/// 分块瓦片世界。`set_tile` 自动落块（并计该块为已加载）；`get_tile` 只见
/// 已加载块（未加载块视为空——流式语义：看不见的不在内存）。
#[derive(Debug, Clone, Default)]
pub struct ChunkedTilemap {
    cell_size: Vec2,
    chunk_size: i32,
    chunks: HashMap<(i32, i32), Tilemap>,
}

impl ChunkedTilemap {
    /// 创建（`chunk_size` 默认 32 格；合法域 1..=1024）。
    pub fn new(cell_size: Vec2) -> Self {
        Self::with_chunk_size(cell_size, 32)
    }

    pub fn with_chunk_size(cell_size: Vec2, chunk_size: u32) -> Self {
        Self {
            cell_size,
            chunk_size: chunk_size.clamp(1, 1024) as i32,
            chunks: HashMap::new(),
        }
    }

    pub fn cell_size(&self) -> Vec2 {
        self.cell_size
    }

    pub fn chunk_size(&self) -> i32 {
        self.chunk_size
    }

    /// 格坐标 → chunk 坐标（floor 除法，负坐标正确）。
    pub fn chunk_coords(&self, pos: CellPos) -> (i32, i32) {
        let s = self.chunk_size;
        (
            pos.x.div_euclid(s),
            pos.y.div_euclid(s),
        )
    }

    /// 写瓦片（chunk 不存在则创建并计为已加载——编辑路径）。
    pub fn set_tile(&mut self, pos: CellPos, tile: Tile) {
        let key = self.chunk_coords(pos);
        let local = self.to_local(pos, key);
        let cell = self.cell_size;
        let chunk = self.chunks.entry(key).or_insert_with(|| Tilemap::new(cell));
        chunk.set_tile(local, tile);
    }

    /// 读瓦片（chunk 未加载 ⇒ None）。
    pub fn get_tile(&self, pos: CellPos) -> Option<&Tile> {
        let key = self.chunk_coords(pos);
        let chunk = self.chunks.get(&key)?;
        let local = self.to_local(pos, key);
        chunk.get_tile(local)
    }

    pub fn remove_tile(&mut self, pos: CellPos) -> Option<Tile> {
        let key = self.chunk_coords(pos);
        let local = self.to_local(pos, key);
        let chunk = self.chunks.get_mut(&key)?;
        chunk.remove_tile(local)
    }

    /// 已加载 chunk 数。
    pub fn loaded_count(&self) -> usize {
        self.chunks.len()
    }

    /// 已加载块内的总瓦片数。
    pub fn tile_count(&self) -> usize {
        self.chunks.values().map(|c| c.tile_count()).sum()
    }

    /// 视口（闭区间格矩形）相交的全部 chunk 坐标（升序）。
    pub fn active_chunks(&self, min_x: i32, min_y: i32, max_x: i32, max_y: i32) -> Vec<(i32, i32)> {
        let (min_x, max_x) = (min_x.min(max_x), min_x.max(max_x));
        let (min_y, max_y) = (min_y.min(max_y), min_y.max(max_y));
        let s = self.chunk_size;
        let (cx0, cy0) = (min_x.div_euclid(s), min_y.div_euclid(s));
        let (cx1, cy1) = (max_x.div_euclid(s), max_y.div_euclid(s));
        let mut out = Vec::new();
        for cy in cy0..=cy1 {
            for cx in cx0..=cx1 {
                if self.chunks.contains_key(&(cx, cy)) {
                    out.push((cx, cy));
                }
            }
        }
        out.sort_unstable();
        out
    }

    /// 卸载与视口中心 chunk 距离（切比雪夫，chunk 单位）超过 `keep_radius`
    /// 的块，返回卸载块数。
    pub fn unload_far(&mut self, min_x: i32, min_y: i32, max_x: i32, max_y: i32, keep_radius: i32) -> usize {
        let (ccx, ccy) = self.chunk_coords(CellPos::new(
            (min_x + max_x).div_euclid(2),
            (min_y + max_y).div_euclid(2),
        ));
        let before = self.chunks.len();
        self.chunks.retain(|&(cx, cy), _| {
            let dx = (cx - ccx).abs();
            let dy = (cy - ccy).abs();
            dx.max(dy) <= keep_radius
        });
        before - self.chunks.len()
    }

    /// 显式加载/取用一个 chunk（流式加载回调的落点）。
    pub fn ensure_chunk(&mut self, cx: i32, cy: i32) -> &mut Tilemap {
        self.chunks
            .entry((cx, cy))
            .or_insert_with(|| Tilemap::new(self.cell_size))
    }

    /// chunk 是否已加载。
    pub fn is_loaded(&self, cx: i32, cy: i32) -> bool {
        self.chunks.contains_key(&(cx, cy))
    }

    /// V673（#U-42 R3，觉醒帝王引擎篇 V2 存量单收口）：**分块视口剔除查询**
    /// ——视口相交的**已加载**块 × 块内局部 `tiles_in_rect` 直查，返回世界
    /// 坐标 `(CellPos, &Tile)`（块序 = chunk 坐标行序 cy 外 cx 内；块内保
    /// `tiles_in_rect` 行主序）。只触达已加载块（流式语义：未加载=不在
    /// 内存=不可见），未加载块即使落在视口内也不产生项（消费方走
    /// `ensure_chunk` + 流式回调补载后再查）。
    ///
    /// 与“单一大 Tilemap::tiles_in_rect 全图”产物逐格相等（awk42 钉），
    /// 但触达域 = O(视口∩已加载块) 不 O(地图)——大世界滚动无全量重推
    /// hitch 的引擎侧查询面。渲染帧循环配方（#U-42 接线段）在 BoxUniverse
    /// 参考仓的 `boxuniverse-render::render_2d` 模块文档里；该渲染器**未移植**
    /// 到本仓（本 crate 只产出数据，绘制由调用方负责）。
    ///
    /// ⚠ O(视口面积) 契约同 [`Tilemap::tiles_in_rect`]：矩形即遍历域，
    /// 禁巨型哨兵矩形。
    pub fn visible_tiles(
        &self,
        min_x: i32,
        min_y: i32,
        max_x: i32,
        max_y: i32,
    ) -> Vec<(CellPos, &Tile)> {
        let (min_x, max_x) = (min_x.min(max_x), min_x.max(max_x));
        let (min_y, max_y) = (min_y.min(max_y), min_y.max(max_y));
        let s = self.chunk_size;
        let mut out = Vec::new();
        for cy in min_y.div_euclid(s)..=max_y.div_euclid(s) {
            for cx in min_x.div_euclid(s)..=max_x.div_euclid(s) {
                let Some(chunk) = self.chunks.get(&(cx, cy)) else {
                    continue; // 未加载块：零遍历（流式语义）
                };
                let base = (cx * s, cy * s);
                let (lx0, ly0) = (min_x - base.0, min_y - base.1);
                let (lx1, ly1) = (max_x - base.0, max_y - base.1);
                for (local, tile) in chunk.tiles_in_rect(lx0, ly0, lx1, ly1) {
                    out.push((CellPos::new(base.0 + local.x, base.1 + local.y), tile));
                }
            }
        }
        out
    }

    /// 取已加载 chunk 的只读视图。
    pub fn chunk(&self, cx: i32, cy: i32) -> Option<&Tilemap> {
        self.chunks.get(&(cx, cy))
    }

    fn to_local(&self, pos: CellPos, chunk_key: (i32, i32)) -> CellPos {
        CellPos::new(
            pos.x - chunk_key.0 * self.chunk_size,
            pos.y - chunk_key.1 * self.chunk_size,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Tile;

    #[test]
    fn awk14_chunk_routing_negative_coords() {
        let mut world = ChunkedTilemap::with_chunk_size(Vec2::new(8.0, 8.0), 16);
        // 负象限落块：(-1,-1) → chunk (-1,-1) 的局部 (15,15)。
        assert_eq!(world.chunk_coords(CellPos::new(-1, -1)), (-1, -1));
        world.set_tile(CellPos::new(-1, -1), Tile::new(5));
        assert_eq!(world.chunk_coords(CellPos::new(-17, -1)), (-2, -1));

        assert_eq!(world.loaded_count(), 1);
        assert_eq!(world.get_tile(CellPos::new(-1, -1)).unwrap().tile_id, 5);
        assert!(world.get_tile(CellPos::new(-17, -1)).is_none(), "未写格为空");
    }

    #[test]
    fn awk14_active_chunks_and_unload_far() {
        let mut world = ChunkedTilemap::with_chunk_size(Vec2::new(8.0, 8.0), 16);
        // 5×5 格块铺 chunk (0,0)；远端一块 (10,0)。
        for y in 0..5 {
            for x in 0..5 {
                world.set_tile(CellPos::new(x, y), Tile::new(1));
            }
        }
        world.set_tile(CellPos::new(160, 0), Tile::new(2));
        assert_eq!(world.loaded_count(), 2);

        // 视口在原点 chunk：active 只含 (0,0)。
        assert_eq!(world.active_chunks(0, 0, 15, 15), vec![(0, 0)]);
        // 视口跨两块。
        assert_eq!(world.active_chunks(8, 0, 168, 15), vec![(0, 0), (10, 0)]);

        // 以视口中心为锚，保留半径 2 chunk：(10,0) 距 (0,0) 10 块 → 卸载。
        let unloaded = world.unload_far(0, 0, 15, 15, 2);
        assert_eq!(unloaded, 1);
        assert_eq!(world.loaded_count(), 1);
        assert!(world.get_tile(CellPos::new(160, 0)).is_none(), "卸载块不可见");
        assert_eq!(world.get_tile(CellPos::new(1, 1)).unwrap().tile_id, 1, "保留块完好");
    }

    #[test]
    fn awk14_big_map_150_sanity() {
        // 150×150 全铺（22500 格 / 32 格块 = 25 块）：路由与计数正确。
        let mut world = ChunkedTilemap::with_chunk_size(Vec2::new(16.0, 16.0), 32);
        for y in 0..150 {
            for x in 0..150 {
                world.set_tile(CellPos::new(x, y), Tile::new(((x + y) % 4) as u32));
            }
        }
        assert_eq!(world.loaded_count(), 25);
        assert_eq!(world.tile_count(), 22500);
        // 视口剔除：64×64 视口 ≈ 4 块（边界 5 块）。
        let active = world.active_chunks(0, 0, 63, 63);
        assert_eq!(active.len(), 4, "64×64 视口恰触 2×2 块：{active:?}");
        // 视口滚到远端：active 只含远端块。
        let far = world.active_chunks(128, 128, 149, 149);
        assert_eq!(far, vec![(4, 4)]);
    }

    // ------------------------------------------------------------------
    // V673（#U-42 R3）：分块视口剔除钉组。
    // ------------------------------------------------------------------

    /// 视口产物 = 全图逐格真值（跨正负 chunk 稀疏世界，排序后逐格相等）
    /// ——#U-42 验收主判据（批结果与全量等价，触达域不等地）。
    #[test]
    fn awk42_visible_tiles_equals_ground_truth() {
        let mut world = ChunkedTilemap::with_chunk_size(Vec2::new(8.0, 8.0), 16);
        // 块 (0,0) 铺 5×5；负象限块 (-1,-1) 撒 3 格；远端块 (1,0) 一格。
        for y in 0..5 {
            for x in 0..5 {
                world.set_tile(CellPos::new(x, y), Tile::new(((x * 3 + y) % 7) as u32));
            }
        }
        for (x, y, id) in [(-1i32, -1i32, 10u32), (-16, -5, 11), (-2, -16, 12)] {
            world.set_tile(CellPos::new(x, y), Tile::new(id));
        }
        world.set_tile(CellPos::new(20, 3), Tile::new(13));

        // 真值 = 逐格 get（同流式语义：只认已加载块）。
        let truth = |min_x: i32, min_y: i32, max_x: i32, max_y: i32| -> Vec<(i32, i32, u32)> {
            let mut v = Vec::new();
            for y in min_y.min(max_y)..=min_y.max(max_y) {
                for x in min_x.min(max_x)..=min_x.max(max_x) {
                    if let Some(t) = world.get_tile(CellPos::new(x, y)) {
                        v.push((x, y, t.tile_id));
                    }
                }
            }
            v.sort_unstable();
            v
        };
        let got = |min_x: i32, min_y: i32, max_x: i32, max_y: i32| -> Vec<(i32, i32, u32)> {
            let mut v: Vec<_> = world
                .visible_tiles(min_x, min_y, max_x, max_y)
                .into_iter()
                .map(|(p, t)| (p.x, p.y, t.tile_id))
                .collect();
            v.sort_unstable();
            v
        };
        // 跨三块的大视口 / 单块视口 / 负象限视口 / 空窗——四臂全等。
        assert_eq!(got(-17, -17, 24, 6), truth(-17, -17, 24, 6), "跨块大视口");
        assert_eq!(got(0, 0, 15, 15), truth(0, 0, 15, 15), "单块视口");
        assert_eq!(got(-16, -16, -1, -1), truth(-16, -16, -1, -1), "负象限视口");
        assert!(got(32, 32, 40, 40).is_empty(), "空白视口 = 空产物");
    }

    /// 流式语义：卸载块从视口产物中消失；min>max 自动归一；重载后（空块）
    /// 仍无瓦片（数据由流式回调回填，查询面不越权）。
    #[test]
    fn awk42_visible_tiles_streaming_semantics() {
        let mut world = ChunkedTilemap::with_chunk_size(Vec2::new(8.0, 8.0), 16);
        world.set_tile(CellPos::new(160, 5), Tile::new(7)); // 远端块 (10,0)
        assert_eq!(world.visible_tiles(160, 0, 170, 15).len(), 1);

        // min>max 归一：同产物。
        assert_eq!(world.visible_tiles(170, 15, 160, 0).len(), 1, "矩形归一");

        // 卸载远端块（视口锚在原点，保留半径 2 块）⇒ 视口内但已卸载 = 消失。
        world.unload_far(0, 0, 15, 15, 2);
        assert_eq!(
            world.visible_tiles(160, 0, 170, 15).len(),
            0,
            "未加载块（即使视口内）不得产出——流式契约"
        );

        // ensure_chunk 空块重载：查询面不虚构数据（回填归流式回调）。
        world.ensure_chunk(10, 0);
        assert_eq!(world.visible_tiles(160, 0, 170, 15).len(), 0, "空块零瓦片");
    }

    /// 合批器分块入口 == visible_tiles 直取（(col,row,tile_id) 形态一致）。
    #[test]
    fn awk42_batch_chunked_visible_matches_helper() {
        use crate::batching::TilemapBatcher;
        let mut world = ChunkedTilemap::with_chunk_size(Vec2::new(8.0, 8.0), 16);
        for y in 0..4 {
            for x in 0..6 {
                world.set_tile(CellPos::new(x, y), Tile::new((x + y) as u32));
            }
        }
        world.set_tile(CellPos::new(-1, -1), Tile::new(9));
        let batcher = TilemapBatcher::default();
        let got = batcher.batch_chunked_visible(&world, -2, -2, 8, 6);
        let want: Vec<_> = world
            .visible_tiles(-2, -2, 8, 6)
            .into_iter()
            .map(|(p, t)| (p.x, p.y, t.tile_id))
            .collect();
        assert_eq!(got, want, "合批器分块入口与助手产物不一致");
        assert_eq!(got.len(), 24 + 1, "24 格 + 负象限 1 格");
    }

    #[test]
    fn awk14_serde_roundtrip() {
        // 核心类型序列化闭环（R2 数据契约面）。
        let mut map = Tilemap::new(Vec2::new(16.0, 16.0));
        map.set_tile(CellPos::new(1, 2), Tile::new(9).with_color(0.5, 0.5, 0.5, 1.0));
        let json = serde_json::to_string(&map).expect("序列化");
        let back: Tilemap = serde_json::from_str(&json).expect("反序列化");
        assert_eq!(back.get_tile(CellPos::new(1, 2)).unwrap().tile_id, 9);
        assert_eq!(map.tile_count(), back.tile_count());
    }
}
