//! 王氏 blob 边缘过渡（批AWK #U-14 R2，2026-10-24）。
//!
//! 8 邻位掩码（["blob mask"]）→ 视觉瓦片 id 的纯函数映射：同族地块相邻处
//! 选过渡瓦片（传奇3 式手绘瓦片的"边缘过渡"观感的地基）。既有
//! [`crate::RuleTile`] 是"手写任意邻域规则"；本模块是**自动 blob**——
//! 掩码算式固定，宿主只供 47/16-blob 查表。
//!
//! 位序（bit0..bit7，顺时针自北）：N=1, NE=2, E=4, SE=8, S=16, SW=32, W=64, NW=128。
//! "同族"判定 = 邻格 `tile_id` 与中心相同。

use crate::{CellPos, Tile, Tilemap};
use std::collections::HashMap;

/// 8 邻位 blob 掩码：`pos` 的邻居中与 `pos` 同 `tile_id` 的位置按位序置 1。
/// 越界格视为不同族（空）。
pub fn blob_mask_8(pos: CellPos, map: &Tilemap) -> u8 {
    let center = map.get_tile(pos).map(|t| t.tile_id);
    let Some(center_id) = center else { return 0 };
    const DIRS: [(i32, i32, u8); 8] = [
        (0, -1, 1),    // N
        (1, -1, 2),    // NE
        (1, 0, 4),     // E
        (1, 1, 8),     // SE
        (0, 1, 16),    // S
        (-1, 1, 32),   // SW
        (-1, 0, 64),   // W
        (-1, -1, 128), // NW
    ];
    let mut mask = 0u8;
    for (dx, dy, bit) in DIRS {
        if map
            .get_tile(CellPos::new(pos.x + dx, pos.y + dy))
            .map(|t| t.tile_id == center_id)
            .unwrap_or(false)
        {
            mask |= bit;
        }
    }
    mask
}

/// 掩码 → 视觉瓦片 id 查表。缺表掩码落 `default`（典型=全不相连的基础瓦片）。
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct BlobTileSet {
    /// 256 掩码的子集查表（通常 16-blob 用 16 项、47-blob 用 47 项）。
    pub by_mask: HashMap<u8, u32>,
    /// 缺省视觉瓦片。
    pub default: u32,
}

impl BlobTileSet {
    pub fn new(default: u32) -> Self {
        Self { by_mask: HashMap::new(), default }
    }

    /// 登记一条掩码映射。
    pub fn with_mask(mut self, mask: u8, tile_id: u32) -> Self {
        self.by_mask.insert(mask, tile_id);
        self
    }

    /// 解析掩码 → 视觉瓦片 id。
    pub fn resolve(&self, mask: u8) -> u32 {
        self.by_mask.get(&mask).copied().unwrap_or(self.default)
    }
}

/// 把源层的 blob 过渡"画"到目标层：对闭区间区域内每格，按**源层**的
/// tile_id 算 8 邻掩码，把解析出的视觉 id 写入目标层（源层保持语义 id
/// 不被视觉 id 污染——这是可复算的两层法，与"就地改写"的关键差异）。
pub fn paint_blob_layer(
    src: &Tilemap,
    dst: &mut Tilemap,
    set: &BlobTileSet,
    min_x: i32,
    min_y: i32,
    max_x: i32,
    max_y: i32,
) -> usize {
    let (min_x, max_x) = (min_x.min(max_x), min_x.max(max_x));
    let (min_y, max_y) = (min_y.min(max_y), min_y.max(max_y));
    let mut painted = 0;
    for y in min_y..=max_y {
        for x in min_x..=max_x {
            let pos = CellPos::new(x, y);
            if let Some(tile) = src.get_tile(pos) {
                let mask = blob_mask_8(pos, src);
                let mut visual = Tile::new(set.resolve(mask));
                visual.color = tile.color;
                visual.flags = tile.flags;
                visual.collider_type = tile.collider_type;
                dst.set_tile(pos, visual);
                painted += 1;
            }
        }
    }
    painted
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec2;

    fn grass_map() -> Tilemap {
        let mut map = Tilemap::new(Vec2::new(16.0, 16.0));
        // 2×2 草地块位于原点。
        for y in 0..2 {
            for x in 0..2 {
                map.set_tile(CellPos::new(x, y), Tile::new(10));
            }
        }
        map
    }

    #[test]
    fn awk14_blob_mask_bit_order() {
        let map = grass_map();
        // (1,1) 的同族邻居：N=(1,0)→bit1、W=(0,1)→bit64、NW=(0,0)→bit128；
        // NE=(2,0)/E=(2,1)/SE=(2,2)/S=(1,2)/SW=(0,2) 皆异族。
        assert_eq!(blob_mask_8(CellPos::new(1, 1), &map), 1 | 64 | 128);
        // 孤立格：全零；空格：0。
        assert_eq!(blob_mask_8(CellPos::new(5, 5), &map), 0);
        assert_eq!(blob_mask_8(CellPos::new(9, 9), &map), 0);
    }

    #[test]
    fn awk14_blob_resolve_default_fallback() {
        let set = BlobTileSet::new(99).with_mask(0, 10).with_mask(255, 11);
        assert_eq!(set.resolve(0), 10);
        assert_eq!(set.resolve(255), 11);
        assert_eq!(set.resolve(0b1010), 99, "缺表掩码落 default");
    }

    #[test]
    fn awk14_paint_blob_two_layer_no_pollution() {
        let src = grass_map();
        let mut dst = Tilemap::new(Vec2::new(16.0, 16.0));
        // 查表：中心无同族=边缘瓦片 12，全连通=内部瓦片 13。
        let set = BlobTileSet::new(12).with_mask(255, 13);
        let painted = paint_blob_layer(&src, &mut dst, &set, 0, 0, 9, 9);
        assert_eq!(painted, 4, "只画源层已有的 4 格");

        // (0,0)：S/E/SE 同族 → 掩码 4|8|16=28 ≠ 255 → 边缘瓦片 12。
        assert_eq!(dst.get_tile(CellPos::new(0, 0)).unwrap().tile_id, 12);
        // 全 2×2 都是边缘（没有一格 8 邻全同族）。
        for y in 0..2 {
            for x in 0..2 {
                assert_eq!(dst.get_tile(CellPos::new(x, y)).unwrap().tile_id, 12);
            }
        }
        // 源层语义 id 未被视觉 id 污染（可复算）。
        assert_eq!(src.get_tile(CellPos::new(0, 0)).unwrap().tile_id, 10);
        // 大块内部出内部瓦片：再铺一圈使 (1,1) 八邻不全同族——改为 3×3。
        let mut big = Tilemap::new(Vec2::new(16.0, 16.0));
        for y in 0..3 {
            for x in 0..3 {
                big.set_tile(CellPos::new(x, y), Tile::new(10));
            }
        }
        let mut dst2 = Tilemap::new(Vec2::new(16.0, 16.0));
        paint_blob_layer(&big, &mut dst2, &set, 0, 0, 3, 3);
        assert_eq!(dst2.get_tile(CellPos::new(1, 1)).unwrap().tile_id, 13, "3×3 中心八邻全同族");
    }
}
