//! 瓦片地图 → JS：瓦片增删查、规则瓦片（auto-tile）、blob 边缘过渡、分块流式容器。
//!
//! 规则瓦片用 JSON 装载（`boxengine_tilemap::RuleTile` 的 serde 形态）：
//!
//! ```json
//! { "name": "wall", "default_tile_id": 5,
//!   "rules": [ { "output_tile_id": 6,
//!                 "neighbors": [[1, 0, "Filled"], [-1, 0, "Empty"]] } ] }
//! ```
//!
//! 邻居条件：`Empty`（该格无瓦片）/ `Filled`（有瓦片）/ `SameTile` / `NotSameTile`。

use boxengine_tilemap::blob::{self, BlobTileSet};
use boxengine_tilemap::chunked::ChunkedTilemap as CoreChunked;
use boxengine_tilemap::{CellPos, RuleTile, Tile, TileColliderType};
use boxengine_tilemap::Tilemap as CoreTilemap;
use glam::Vec2;
use wasm_bindgen::prelude::*;

/// 碰撞体类型码 → 枚举：0 = None，1 = Sprite，2 = Grid，3 = Auto。
fn collider_from_code(code: u8) -> Option<TileColliderType> {
    Some(match code {
        0 => TileColliderType::None,
        1 => TileColliderType::Sprite,
        2 => TileColliderType::Grid,
        3 => TileColliderType::Auto,
        _ => return None,
    })
}

/// 单张瓦片地图：任意（可为负）整数坐标 → 瓦片。
#[wasm_bindgen]
pub struct Tilemap {
    map: CoreTilemap,
}

impl Tilemap {
    /// 本 crate 内部的裸引用（`TileBatch` 合批用；不对外暴露）。
    pub(crate) fn map(&self) -> &CoreTilemap {
        &self.map
    }
}

#[wasm_bindgen]
impl Tilemap {
    /// 以格尺寸（世界单位）创建。
    #[wasm_bindgen(constructor)]
    pub fn new(cell_width: f32, cell_height: f32) -> Tilemap {
        Tilemap { map: CoreTilemap::new(Vec2::new(cell_width, cell_height)) }
    }

    /// 格宽度（世界单位）。
    pub fn cell_width(&self) -> f32 {
        self.map.cell_size().x
    }

    /// 格高度（世界单位）。
    pub fn cell_height(&self) -> f32 {
        self.map.cell_size().y
    }

    /// 放置瓦片（白色、不翻转、无碰撞体）。
    pub fn set_tile(&mut self, x: i32, y: i32, tile_id: u32) {
        self.map.set_tile(CellPos::new(x, y), Tile::new(tile_id));
    }

    /// 放置完整形态的瓦片：颜色 RGBA 0..1、翻转 / 旋转、碰撞体类型码
    /// （0=None 1=Sprite 2=Grid 3=Auto；超出范围按 None）。
    #[allow(clippy::too_many_arguments)]
    pub fn set_tile_full(
        &mut self,
        x: i32,
        y: i32,
        tile_id: u32,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
        flip_x: bool,
        flip_y: bool,
        rotate_90: bool,
        collider: u8,
    ) {
        let tile = Tile::new(tile_id)
            .with_color(r, g, b, a)
            .with_flip_x(flip_x)
            .with_flip_y(flip_y)
            .with_collider(collider_from_code(collider).unwrap_or_default());
        let mut tile = tile;
        tile.flags.rotate_90 = rotate_90;
        self.map.set_tile(CellPos::new(x, y), tile);
    }

    /// 读取瓦片 id；该格无瓦片返回 `None`。
    pub fn get_tile(&self, x: i32, y: i32) -> Option<u32> {
        self.map.get_tile(CellPos::new(x, y)).map(|t| t.tile_id)
    }

    /// 该格是否有瓦片。
    pub fn has_tile(&self, x: i32, y: i32) -> bool {
        self.map.has_tile(CellPos::new(x, y))
    }

    /// 移除瓦片；原本有瓦片返回 `true`。
    pub fn remove_tile(&mut self, x: i32, y: i32) -> bool {
        self.map.remove_tile(CellPos::new(x, y)).is_some()
    }

    /// 瓦片总数。
    pub fn tile_count(&self) -> usize {
        self.map.tile_count()
    }

    /// 矩形填充（含两端）。
    pub fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, tile_id: u32) {
        self.map.fill_rect(CellPos::new(x0, y0), CellPos::new(x1, y1), Tile::new(tile_id));
    }

    /// 矩形清除（含两端）。
    pub fn clear_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        self.map.clear_rect(CellPos::new(x0, y0), CellPos::new(x1, y1));
    }

    /// 清空整张地图。
    pub fn clear(&mut self) {
        self.map.clear();
    }

    /// 矩形内的瓦片：`[x, y, tile_id, …]`（按行优先）。
    pub fn tiles_in_rect(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<i32> {
        self.map
            .tiles_in_rect(x0, y0, x1, y1)
            .into_iter()
            .flat_map(|(pos, tile)| [pos.x, pos.y, tile.tile_id as i32])
            .collect()
    }

    /// 包围盒 `[min_x, min_y, max_x, max_y]`；空地图返回 `None`。
    pub fn bounding_box(&self) -> Option<Vec<i32>> {
        self.map
            .get_bounding_box()
            .map(|(min, max)| vec![min.x, min.y, max.x, max.y])
    }

    /// 格坐标 → 世界坐标 `[wx, wy]`（格左下角）。
    pub fn cell_to_world(&self, x: i32, y: i32) -> Vec<f32> {
        let world = self.map.cell_to_world(CellPos::new(x, y));
        vec![world.x, world.y]
    }

    /// 世界坐标 → 格坐标 `[x, y]`。
    pub fn world_to_cell(&self, world_x: f32, world_y: f32) -> Vec<i32> {
        let cell = self.map.world_to_cell(Vec2::new(world_x, world_y));
        vec![cell.x, cell.y]
    }

    /// 8 邻位同 id 掩码（blob 过渡用）：位序 N=1 NE=2 E=4 SE=8 S=16 SW=32 W=64 NW=128；
    /// 该格无瓦片返回 0。
    pub fn blob_mask(&self, x: i32, y: i32) -> u8 {
        blob::blob_mask_8(CellPos::new(x, y), &self.map)
    }

    /// 登记规则瓦片（JSON 格式见模块文档）；JSON 不合法时抛错。
    pub fn add_rule_tile(&mut self, json: &str) -> Result<(), JsValue> {
        let rule_tile = parse_rule_tile(json).map_err(|e| JsValue::from_str(&e))?;
        self.map.add_rule_tile(rule_tile);
        Ok(())
    }

    /// 在一格上应用规则瓦片，返回写入的瓦片 id；规则瓦片不存在返回 `None`。
    pub fn apply_rule_tile(&mut self, x: i32, y: i32, name: &str) -> Option<u32> {
        self.map.apply_rule_tile(CellPos::new(x, y), name)
    }

    /// 在一格及其 8 个邻格上应用规则瓦片。
    pub fn apply_rule_tile_neighbors(&mut self, x: i32, y: i32, name: &str) {
        self.map.apply_rule_tile_to_neighbors(CellPos::new(x, y), name);
    }

    /// 把本图的 blob 过渡层画到 `dst` 上（矩形含两端），返回写入的瓦片数。
    /// `mapping_json` 形如 `{"default": 10, "by_mask": {"255": 12, "0": 11}}`。
    pub fn paint_blob(
        &mut self,
        dst: &mut Tilemap,
        mapping_json: &str,
        x0: i32,
        y0: i32,
        x1: i32,
        y1: i32,
    ) -> Result<usize, JsValue> {
        let set: BlobTileSet =
            serde_json::from_str(mapping_json).map_err(|e| JsValue::from_str(&format!("blob 映射 JSON 解析失败: {e}")))?;
        Ok(blob::paint_blob_layer(&self.map, &mut dst.map, &set, x0, y0, x1, y1))
    }
}

fn parse_rule_tile(json: &str) -> Result<RuleTile, String> {
    serde_json::from_str(json).map_err(|e| format!("规则瓦片 JSON 解析失败: {e}"))
}

/// 分块瓦片地图：块按需创建，可卸载远处块 —— 大地图流式加载用。
#[wasm_bindgen]
pub struct ChunkedTilemap {
    map: CoreChunked,
}

impl ChunkedTilemap {
    pub(crate) fn map(&self) -> &CoreChunked {
        &self.map
    }
}

#[wasm_bindgen]
impl ChunkedTilemap {
    /// 以格尺寸与块边长（格数，钳制到 1..1024）创建。
    #[wasm_bindgen(constructor)]
    pub fn new(cell_width: f32, cell_height: f32, chunk_size: u32) -> ChunkedTilemap {
        ChunkedTilemap {
            map: CoreChunked::with_chunk_size(Vec2::new(cell_width, cell_height), chunk_size),
        }
    }

    /// 块边长（格数）。
    pub fn chunk_size(&self) -> i32 {
        self.map.chunk_size()
    }

    /// 放置瓦片；所在块不存在时自动创建。
    pub fn set_tile(&mut self, x: i32, y: i32, tile_id: u32) {
        self.map.set_tile(CellPos::new(x, y), Tile::new(tile_id));
    }

    /// 读取瓦片 id；无瓦片返回 `None`。
    pub fn get_tile(&self, x: i32, y: i32) -> Option<u32> {
        self.map.get_tile(CellPos::new(x, y)).map(|t| t.tile_id)
    }

    /// 移除瓦片；原本有瓦片返回 `true`。
    pub fn remove_tile(&mut self, x: i32, y: i32) -> bool {
        self.map.remove_tile(CellPos::new(x, y)).is_some()
    }

    /// 瓦片总数。
    pub fn tile_count(&self) -> usize {
        self.map.tile_count()
    }

    /// 已加载的块数。
    pub fn loaded_count(&self) -> usize {
        self.map.loaded_count()
    }

    /// 格坐标所在的块坐标 `[cx, cy]`。
    pub fn chunk_coords(&self, x: i32, y: i32) -> Vec<i32> {
        let (cx, cy) = self.map.chunk_coords(CellPos::new(x, y));
        vec![cx, cy]
    }

    /// 该块是否已加载。
    pub fn is_loaded(&self, cx: i32, cy: i32) -> bool {
        self.map.is_loaded(cx, cy)
    }

    /// 矩形范围内已加载的块：`[cx, cy, …]`。
    pub fn active_chunks(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<i32> {
        self.map
            .active_chunks(x0, y0, x1, y1)
            .into_iter()
            .flat_map(|(cx, cy)| [cx, cy])
            .collect()
    }

    /// 卸载距矩形中心超过 `keep_radius`（按块计）的块；返回卸载的块数。
    pub fn unload_far(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, keep_radius: i32) -> usize {
        self.map.unload_far(x0, y0, x1, y1, keep_radius)
    }

    /// 矩形内的瓦片：`[x, y, tile_id, …]`。只遍历已加载的块，未加载块零成本。
    pub fn visible_tiles(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> Vec<i32> {
        self.map
            .visible_tiles(x0, y0, x1, y1)
            .into_iter()
            .flat_map(|(pos, tile)| [pos.x, pos.y, tile.tile_id as i32])
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WALL_RULE: &str = r#"{ "name": "wall", "default_tile_id": 5,
        "rules": [ { "output_tile_id": 6,
                     "neighbors": [[1, 0, "Filled"], [-1, 0, "Empty"]] } ] }"#;

    #[test]
    fn tiles_can_be_placed_queried_and_converted() {
        let mut map = Tilemap::new(16.0, 16.0);
        assert_eq!((map.cell_width(), map.cell_height()), (16.0, 16.0));
        assert_eq!(map.get_tile(3, 4), None);
        map.set_tile(3, 4, 42);
        map.set_tile_full(-2, 7, 9, 1.0, 0.5, 0.25, 0.75, true, false, true, 3);
        assert_eq!(map.get_tile(3, 4), Some(42));
        assert_eq!(map.get_tile(-2, 7), Some(9), "负坐标也可用");
        assert!(map.has_tile(-2, 7));
        assert_eq!(map.tile_count(), 2);
        assert_eq!(map.bounding_box(), Some(vec![-2, 4, 3, 7]));
        assert_eq!(map.cell_to_world(3, 4), vec![48.0, 64.0]);
        assert_eq!(map.world_to_cell(47.9, 64.0), vec![2, 4]);
        assert!(map.remove_tile(3, 4));
        assert!(!map.remove_tile(3, 4));
        assert_eq!(map.tile_count(), 1);
    }

    #[test]
    fn fill_clear_and_rect_queries() {
        let mut map = Tilemap::new(1.0, 1.0);
        map.fill_rect(0, 0, 2, 1, 7);
        assert_eq!(map.tile_count(), 6);
        assert_eq!(map.tiles_in_rect(0, 0, 1, 1), vec![0, 0, 7, 1, 0, 7, 0, 1, 7, 1, 1, 7]);
        map.clear_rect(1, 0, 2, 1);
        assert_eq!(map.tile_count(), 2);
        map.clear();
        assert_eq!(map.tile_count(), 0);
        assert_eq!(map.bounding_box(), None);
    }

    #[test]
    fn rule_tiles_resolve_from_neighbours() {
        let mut map = Tilemap::new(16.0, 16.0);
        assert!(parse_rule_tile("{not json").unwrap_err().contains("解析失败"));
        map.add_rule_tile(WALL_RULE).unwrap();
        map.set_tile(1, 0, 5);
        // (0,0)：右邻有瓦片、左邻无 ⇒ 命中规则 ⇒ 6。
        assert_eq!(map.apply_rule_tile(0, 0, "wall"), Some(6));
        // (5,5)：右邻无瓦片 ⇒ 规则不命中 ⇒ 缺省 5。
        assert_eq!(map.apply_rule_tile(5, 5, "wall"), Some(5));
        assert_eq!(map.apply_rule_tile(0, 0, "nope"), None);
        assert_eq!(map.tile_count(), 3);
    }

    #[test]
    fn blob_masks_and_paint() {
        let mut map = Tilemap::new(1.0, 1.0);
        assert_eq!(map.blob_mask(0, 0), 0, "无瓦片 ⇒ 掩码 0");
        map.fill_rect(0, 0, 2, 2, 1);
        assert_eq!(map.blob_mask(1, 1), 255, "中心格 8 邻位同 id");
        assert_eq!(map.blob_mask(0, 0), 4 + 8 + 16, "角格只有 E / SE / S 邻位");
        let mut dst = Tilemap::new(1.0, 1.0);
        // 角格掩码 28 = 4 + 8 + 16 显式映射；其余（含中心格的 255）走缺省。
        let mapping = r#"{"default": 10, "by_mask": {"28": 11}}"#;
        assert_eq!(map.paint_blob(&mut dst, mapping, 0, 0, 2, 2).unwrap(), 9);
        assert_eq!(dst.get_tile(0, 0), Some(11));
        assert_eq!(dst.get_tile(1, 1), Some(10), "255 不在映射里 ⇒ 缺省");
        assert_eq!(dst.tile_count(), 9);
    }

    #[test]
    fn chunked_map_streams_chunks() {
        let mut map = ChunkedTilemap::new(16.0, 16.0, 4);
        assert_eq!(map.chunk_size(), 4);
        assert_eq!(map.chunk_coords(5, -1), vec![1, -1]);
        assert!(!map.is_loaded(1, -1));
        map.set_tile(5, -1, 3);
        map.set_tile(40, 40, 4);
        assert!(map.is_loaded(1, -1));
        assert_eq!(map.get_tile(5, -1), Some(3));
        assert_eq!((map.tile_count(), map.loaded_count()), (2, 2));
        assert_eq!(map.active_chunks(0, -10, 50, 50), vec![1, -1, 10, 10]);
        assert_eq!(map.visible_tiles(0, -4, 16, 0), vec![5, -1, 3]);
        // 视野收窄到远处块附近 ⇒ 近处块被卸载。
        assert_eq!(map.unload_far(36, 36, 44, 44, 1), 1);
        assert_eq!(map.loaded_count(), 1);
        assert_eq!(map.get_tile(5, -1), None);
        assert!(map.remove_tile(40, 40));
        assert_eq!(map.tile_count(), 0);
        assert_eq!(ChunkedTilemap::new(1.0, 1.0, 0).chunk_size(), 1, "块边长钳制到 ≥ 1");
    }
}
