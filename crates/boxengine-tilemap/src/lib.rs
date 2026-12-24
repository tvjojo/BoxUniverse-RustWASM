//! > **Ported from BoxUniverse** (`boxuniverse-tilemap`, Apache-2.0, same authors), 2026-12-13.
//! > Source logic is copied verbatim. Changes: crate paths rewritten (`boxuniverse_tilemap` → `boxengine_tilemap`), `boxuniverse_math::Vec2` → `glam::Vec2` (same glam 0.29 type); one doc comment in `chunked.rs` reworded because it pointed at the upstream renderer `boxuniverse-render::render_2d`, which is **not** ported.
//! > Porting rules: `docs/plan/2026-12-WEB-PORT-AND-MCP.md` §3.2.

//! # BoxUniverse Tilemap System
//!
//! Tilemap system providing tile-based level editing, auto-tiles,
//! rule tiles, and efficient rendering.

use glam::Vec2;
use std::collections::HashMap;

/// 批AWK #U-14 R1（2026-10-24）：脏矩形跟踪 + 渲染合批辅助（增量上传面）。
pub mod batching;
/// 批AWK #U-14 R2（2026-10-24）：王氏 blob 边缘过渡（8 邻位掩码 → 视觉瓦片）。
pub mod blob;
/// 批AWK #U-14 R3（2026-10-24）：分块流式容器（大地图视口加载/卸载）。
pub mod chunked;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct CellPos {
    pub x: i32,
    pub y: i32,
}

impl CellPos {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn neighbors(&self) -> Vec<CellPos> {
        vec![
            CellPos::new(self.x - 1, self.y),
            CellPos::new(self.x + 1, self.y),
            CellPos::new(self.x, self.y - 1),
            CellPos::new(self.x, self.y + 1),
        ]
    }

    pub fn neighbors_with_diagonals(&self) -> Vec<CellPos> {
        let mut result = Vec::with_capacity(8);
        for dx in -1..=1 {
            for dy in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                result.push(CellPos::new(self.x + dx, self.y + dy));
            }
        }
        result
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub enum TileColliderType {
    #[default]
    None,
    Sprite,
    Grid,
    Auto,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, serde::Serialize, serde::Deserialize)]
pub struct TileFlags {
    pub flip_x: bool,
    pub flip_y: bool,
    pub rotate_90: bool,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct Tile {
    pub tile_id: u32,
    pub color: [f32; 4],
    pub flags: TileFlags,
    pub collider_type: TileColliderType,
}

impl Tile {
    pub fn new(tile_id: u32) -> Self {
        Self {
            tile_id,
            color: [1.0, 1.0, 1.0, 1.0],
            flags: TileFlags::default(),
            collider_type: TileColliderType::default(),
        }
    }

    pub fn with_color(mut self, r: f32, g: f32, b: f32, a: f32) -> Self {
        self.color = [r, g, b, a];
        self
    }

    pub fn with_flip_x(mut self, flip: bool) -> Self {
        self.flags.flip_x = flip;
        self
    }

    pub fn with_flip_y(mut self, flip: bool) -> Self {
        self.flags.flip_y = flip;
        self
    }

    pub fn with_collider(mut self, collider: TileColliderType) -> Self {
        self.collider_type = collider;
        self
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TileBase {
    pub name: String,
    pub tile_id: u32,
    pub collider_type: TileColliderType,
}

impl TileBase {
    pub fn new(name: impl Into<String>, tile_id: u32) -> Self {
        Self {
            name: name.into(),
            tile_id,
            collider_type: TileColliderType::default(),
        }
    }

    pub fn with_collider(mut self, collider: TileColliderType) -> Self {
        self.collider_type = collider;
        self
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct TilePalette {
    pub name: String,
    pub tile_size: Vec2,
    pub tiles: Vec<TileBase>,
}

impl TilePalette {
    pub fn new(name: impl Into<String>, tile_size: Vec2) -> Self {
        Self {
            name: name.into(),
            tile_size,
            tiles: Vec::new(),
        }
    }

    pub fn add_tile(&mut self, tile: TileBase) {
        self.tiles.push(tile);
    }

    pub fn get_tile(&self, tile_id: u32) -> Option<&TileBase> {
        self.tiles.iter().find(|t| t.tile_id == tile_id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum RuleTileCondition {
    Empty,
    Filled,
    SameTile,
    NotSameTile,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Rule {
    pub neighbors: Vec<(i32, i32, RuleTileCondition)>,
    pub output_tile_id: u32,
}

impl Rule {
    pub fn new(output_tile_id: u32) -> Self {
        Self {
            neighbors: Vec::new(),
            output_tile_id,
        }
    }

    pub fn with_neighbor(mut self, dx: i32, dy: i32, condition: RuleTileCondition) -> Self {
        self.neighbors.push((dx, dy, condition));
        self
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RuleTile {
    pub name: String,
    pub default_tile_id: u32,
    pub rules: Vec<Rule>,
}

impl RuleTile {
    pub fn new(name: impl Into<String>, default_tile_id: u32) -> Self {
        Self {
            name: name.into(),
            default_tile_id,
            rules: Vec::new(),
        }
    }

    pub fn add_rule(&mut self, rule: Rule) {
        self.rules.push(rule);
    }

    pub fn resolve(&self, pos: CellPos, tilemap: &Tilemap) -> u32 {
        for rule in &self.rules {
            if self.check_rule(&rule.neighbors, pos, tilemap) {
                return rule.output_tile_id;
            }
        }
        self.default_tile_id
    }

    fn check_rule(&self, neighbors: &[(i32, i32, RuleTileCondition)], pos: CellPos, tilemap: &Tilemap) -> bool {
        for &(dx, dy, ref condition) in neighbors {
            let neighbor_pos = CellPos::new(pos.x + dx, pos.y + dy);
            let neighbor_tile = tilemap.get_tile(neighbor_pos);

            match condition {
                RuleTileCondition::Empty => {
                    if neighbor_tile.is_some() {
                        return false;
                    }
                }
                RuleTileCondition::Filled => {
                    if neighbor_tile.is_none() {
                        return false;
                    }
                }
                RuleTileCondition::SameTile => {
                    if let (Some(current), Some(neighbor)) = (tilemap.get_tile(pos), neighbor_tile) {
                        if current.tile_id != neighbor.tile_id {
                            return false;
                        }
                    }
                }
                RuleTileCondition::NotSameTile => {
                    if let (Some(current), Some(neighbor)) = (tilemap.get_tile(pos), neighbor_tile) {
                        if current.tile_id == neighbor.tile_id {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }
}

#[derive(Debug, Clone, Default)]
pub struct Tilemap {
    cell_size: Vec2,
    tiles: HashMap<CellPos, Tile>,
    rule_tiles: Vec<RuleTile>,
}

impl Tilemap {
    pub fn new(cell_size: Vec2) -> Self {
        Self {
            cell_size,
            tiles: HashMap::new(),
            rule_tiles: Vec::new(),
        }
    }

    pub fn cell_size(&self) -> Vec2 {
        self.cell_size
    }

    pub fn set_tile(&mut self, pos: CellPos, tile: Tile) {
        self.tiles.insert(pos, tile);
    }

    pub fn get_tile(&self, pos: CellPos) -> Option<&Tile> {
        self.tiles.get(&pos)
    }

    pub fn get_tile_mut(&mut self, pos: CellPos) -> Option<&mut Tile> {
        self.tiles.get_mut(&pos)
    }

    pub fn remove_tile(&mut self, pos: CellPos) -> Option<Tile> {
        self.tiles.remove(&pos)
    }

    pub fn has_tile(&self, pos: CellPos) -> bool {
        self.tiles.contains_key(&pos)
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    /// 批AWK #U-14 R1（2026-10-24）：视口剔除查询——闭区间格矩形内的瓦片
    /// （含坐标）。这是"每帧全量重推"的替代入口：渲染侧只提交视口内的格子。
    ///
    /// 实现走**矩形直查**（逐格 `get`，O(视口) 不 O(地图)，行主序天然有序
    /// 免排序）——awk14_r1_cull_bench 两轮实测否决了"全 HashMap 扫描+分支"
    /// 形态（clone 版 290µs、扫描+分支版 338µs，均慢于全量遍历 85µs：随机
    /// 命中率的分支误预测税 + 克隆）；直查版 O(viewport)，伸缩性与大图见
    /// bench 的 600×600 组。返**借引用**，需所有权自行 clone。
    ///
    /// ⚠ O(矩形面积) 契约：矩形即遍历域——"全量"对照须用地图真实边界，
    /// 不得用 `i32::MIN/2..MAX/2` 之类的巨型矩形（= 十亿格遍历）。
    pub fn tiles_in_rect(
        &self,
        min_x: i32,
        min_y: i32,
        max_x: i32,
        max_y: i32,
    ) -> Vec<(CellPos, &Tile)> {
        let (min_x, max_x) = (min_x.min(max_x), min_x.max(max_x));
        let (min_y, max_y) = (min_y.min(max_y), min_y.max(max_y));
        let mut out: Vec<(CellPos, &Tile)> = Vec::new();
        for y in min_y..=max_y {
            for x in min_x..=max_x {
                if let Some(tile) = self.tiles.get(&CellPos::new(x, y)) {
                    out.push((CellPos::new(x, y), tile));
                }
            }
        }
        out
    }

    pub fn clear(&mut self) {
        self.tiles.clear();
    }

    pub fn tiles(&self) -> &HashMap<CellPos, Tile> {
        &self.tiles
    }

    pub fn add_rule_tile(&mut self, rule_tile: RuleTile) {
        self.rule_tiles.push(rule_tile);
    }

    pub fn get_rule_tile(&self, name: &str) -> Option<&RuleTile> {
        self.rule_tiles.iter().find(|r| r.name == name)
    }

    pub fn apply_rule_tile(&mut self, pos: CellPos, rule_tile_name: &str) -> Option<u32> {
        let rule_tile = self.get_rule_tile(rule_tile_name)?.clone();
        let new_tile_id = rule_tile.resolve(pos, self);
        let tile = self.tiles.entry(pos).or_insert_with(|| Tile::new(new_tile_id));
        tile.tile_id = new_tile_id;
        Some(new_tile_id)
    }

    pub fn apply_rule_tile_to_neighbors(&mut self, pos: CellPos, rule_tile_name: &str) {
        let neighbors = pos.neighbors_with_diagonals();
        for neighbor in neighbors {
            self.apply_rule_tile(neighbor, rule_tile_name);
        }
    }

    pub fn fill_rect(&mut self, min: CellPos, max: CellPos, tile: Tile) {
        for x in min.x..=max.x {
            for y in min.y..=max.y {
                self.set_tile(CellPos::new(x, y), tile.clone());
            }
        }
    }

    pub fn clear_rect(&mut self, min: CellPos, max: CellPos) {
        for x in min.x..=max.x {
            for y in min.y..=max.y {
                self.remove_tile(CellPos::new(x, y));
            }
        }
    }

    pub fn get_bounding_box(&self) -> Option<(CellPos, CellPos)> {
        if self.tiles.is_empty() {
            return None;
        }

        let mut min_x = i32::MAX;
        let mut max_x = i32::MIN;
        let mut min_y = i32::MAX;
        let mut max_y = i32::MIN;

        for pos in self.tiles.keys() {
            min_x = min_x.min(pos.x);
            max_x = max_x.max(pos.x);
            min_y = min_y.min(pos.y);
            max_y = max_y.max(pos.y);
        }

        Some((CellPos::new(min_x, min_y), CellPos::new(max_x, max_y)))
    }

    pub fn cell_to_world(&self, pos: CellPos) -> Vec2 {
        Vec2::new(pos.x as f32 * self.cell_size.x, pos.y as f32 * self.cell_size.y)
    }

    pub fn world_to_cell(&self, world: Vec2) -> CellPos {
        CellPos::new(
            (world.x / self.cell_size.x).floor() as i32,
            (world.y / self.cell_size.y).floor() as i32,
        )
    }

    pub fn get_tiles_in_range(&self, center: CellPos, radius: i32) -> Vec<(CellPos, &Tile)> {
        let mut result = Vec::new();
        for dx in -radius..=radius {
            for dy in -radius..=radius {
                let pos = CellPos::new(center.x + dx, center.y + dy);
                if let Some(tile) = self.get_tile(pos) {
                    result.push((pos, tile));
                }
            }
        }
        result
    }
}

pub struct TilemapBuilder {
    cell_size: Vec2,
    rule_tiles: Vec<RuleTile>,
}

impl TilemapBuilder {
    pub fn new(cell_size: Vec2) -> Self {
        Self {
            cell_size,
            rule_tiles: Vec::new(),
        }
    }

    pub fn add_rule_tile(mut self, rule_tile: RuleTile) -> Self {
        self.rule_tiles.push(rule_tile);
        self
    }

    pub fn build(self) -> Tilemap {
        let mut tilemap = Tilemap::new(self.cell_size);
        for rule_tile in self.rule_tiles {
            tilemap.add_rule_tile(rule_tile);
        }
        tilemap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cell_pos_neighbors() {
        let pos = CellPos::new(5, 5);
        let neighbors = pos.neighbors();

        assert_eq!(neighbors.len(), 4);
        assert!(neighbors.contains(&CellPos::new(4, 5)));
        assert!(neighbors.contains(&CellPos::new(6, 5)));
        assert!(neighbors.contains(&CellPos::new(5, 4)));
        assert!(neighbors.contains(&CellPos::new(5, 6)));
    }

    #[test]
    fn test_cell_pos_neighbors_with_diagonals() {
        let pos = CellPos::new(5, 5);
        let neighbors = pos.neighbors_with_diagonals();

        assert_eq!(neighbors.len(), 8);
        assert!(neighbors.contains(&CellPos::new(4, 4)));
        assert!(neighbors.contains(&CellPos::new(6, 6)));
    }

    #[test]
    fn test_tile_creation() {
        let tile = Tile::new(1);
        assert_eq!(tile.tile_id, 1);
        assert_eq!(tile.color, [1.0, 1.0, 1.0, 1.0]);
    }

    #[test]
    fn test_tile_builder() {
        let tile = Tile::new(1)
            .with_color(1.0, 0.0, 0.0, 1.0)
            .with_flip_x(true)
            .with_collider(TileColliderType::Grid);

        assert_eq!(tile.tile_id, 1);
        assert_eq!(tile.color, [1.0, 0.0, 0.0, 1.0]);
        assert!(tile.flags.flip_x);
        assert_eq!(tile.collider_type, TileColliderType::Grid);
    }

    #[test]
    fn test_tile_base() {
        let base = TileBase::new("grass", 1).with_collider(TileColliderType::Grid);

        assert_eq!(base.name, "grass");
        assert_eq!(base.tile_id, 1);
        assert_eq!(base.collider_type, TileColliderType::Grid);
    }

    #[test]
    fn test_tile_palette() {
        let mut palette = TilePalette::new("default", Vec2::new(32.0, 32.0));
        palette.add_tile(TileBase::new("grass", 1));
        palette.add_tile(TileBase::new("dirt", 2));

        assert_eq!(palette.tiles.len(), 2);
        assert!(palette.get_tile(1).is_some());
        assert!(palette.get_tile(2).is_some());
        assert!(palette.get_tile(3).is_none());
    }

    #[test]
    fn test_tilemap_set_get() {
        let mut tilemap = Tilemap::new(Vec2::new(32.0, 32.0));
        let pos = CellPos::new(5, 5);

        tilemap.set_tile(pos, Tile::new(1));

        assert!(tilemap.has_tile(pos));
        assert_eq!(tilemap.get_tile(pos).unwrap().tile_id, 1);
        assert_eq!(tilemap.tile_count(), 1);
    }

    #[test]
    fn test_tilemap_remove() {
        let mut tilemap = Tilemap::new(Vec2::new(32.0, 32.0));
        let pos = CellPos::new(5, 5);

        tilemap.set_tile(pos, Tile::new(1));
        tilemap.remove_tile(pos);

        assert!(!tilemap.has_tile(pos));
        assert_eq!(tilemap.tile_count(), 0);
    }

    #[test]
    fn test_tilemap_fill_rect() {
        let mut tilemap = Tilemap::new(Vec2::new(32.0, 32.0));
        let min = CellPos::new(0, 0);
        let max = CellPos::new(2, 2);

        tilemap.fill_rect(min, max, Tile::new(1));

        assert_eq!(tilemap.tile_count(), 9);
        assert!(tilemap.has_tile(CellPos::new(1, 1)));
    }

    #[test]
    fn test_tilemap_clear_rect() {
        let mut tilemap = Tilemap::new(Vec2::new(32.0, 32.0));
        let min = CellPos::new(0, 0);
        let max = CellPos::new(2, 2);

        tilemap.fill_rect(min, max, Tile::new(1));
        tilemap.clear_rect(min, max);

        assert_eq!(tilemap.tile_count(), 0);
    }

    #[test]
    fn test_tilemap_bounding_box() {
        let mut tilemap = Tilemap::new(Vec2::new(32.0, 32.0));

        tilemap.set_tile(CellPos::new(2, 3), Tile::new(1));
        tilemap.set_tile(CellPos::new(5, 7), Tile::new(2));

        let (min, max) = tilemap.get_bounding_box().unwrap();
        assert_eq!(min, CellPos::new(2, 3));
        assert_eq!(max, CellPos::new(5, 7));
    }

    #[test]
    fn test_tilemap_empty_bounding_box() {
        let tilemap = Tilemap::new(Vec2::new(32.0, 32.0));
        assert!(tilemap.get_bounding_box().is_none());
    }

    #[test]
    fn test_tilemap_cell_to_world() {
        let tilemap = Tilemap::new(Vec2::new(32.0, 32.0));
        let world = tilemap.cell_to_world(CellPos::new(5, 3));

        assert_eq!(world, Vec2::new(160.0, 96.0));
    }

    #[test]
    fn test_tilemap_world_to_cell() {
        let tilemap = Tilemap::new(Vec2::new(32.0, 32.0));
        let cell = tilemap.world_to_cell(Vec2::new(100.0, 50.0));

        assert_eq!(cell, CellPos::new(3, 1));
    }

    #[test]
    fn test_rule_tile() {
        let mut rule_tile = RuleTile::new("grass", 1);

        let rule = Rule::new(2)
            .with_neighbor(0, 1, RuleTileCondition::Filled)
            .with_neighbor(0, -1, RuleTileCondition::Empty);

        rule_tile.add_rule(rule);

        let mut tilemap = Tilemap::new(Vec2::new(32.0, 32.0));
        tilemap.set_tile(CellPos::new(0, 0), Tile::new(1));
        tilemap.set_tile(CellPos::new(0, 1), Tile::new(1));

        let result = rule_tile.resolve(CellPos::new(0, 0), &tilemap);
        assert_eq!(result, 2);
    }

    #[test]
    fn test_rule_tile_default() {
        let rule_tile = RuleTile::new("grass", 1);

        let tilemap = Tilemap::new(Vec2::new(32.0, 32.0));
        let result = rule_tile.resolve(CellPos::new(0, 0), &tilemap);

        assert_eq!(result, 1);
    }

    #[test]
    fn test_tilemap_get_tiles_in_range() {
        let mut tilemap = Tilemap::new(Vec2::new(32.0, 32.0));
        tilemap.set_tile(CellPos::new(0, 0), Tile::new(1));
        tilemap.set_tile(CellPos::new(1, 0), Tile::new(2));
        tilemap.set_tile(CellPos::new(0, 1), Tile::new(3));
        tilemap.set_tile(CellPos::new(10, 10), Tile::new(4));

        let tiles = tilemap.get_tiles_in_range(CellPos::new(0, 0), 1);
        assert_eq!(tiles.len(), 3);
    }

    #[test]
    fn test_tilemap_builder() {
        let rule_tile = RuleTile::new("grass", 1);
        let tilemap = TilemapBuilder::new(Vec2::new(32.0, 32.0))
            .add_rule_tile(rule_tile)
            .build();

        assert!(tilemap.get_rule_tile("grass").is_some());
    }
}

/// 批AWK #U-14 R2（2026-10-24）：Tilemap 的 serde 手工实现——`tiles` 是
/// `HashMap<CellPos, Tile>`，结构体键不能进 JSON 对象键位，故序列化为
/// `Vec<(CellPos, Tile)>`（反序列化回填 HashMap；规则瓦片缺省空表）。
impl serde::Serialize for Tilemap {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeStruct;
        let mut s = serializer.serialize_struct("Tilemap", 3)?;
        s.serialize_field("cell_size", &[self.cell_size.x, self.cell_size.y])?;
        let mut tiles: Vec<(CellPos, &Tile)> = self.tiles.iter().map(|(k, v)| (*k, v)).collect();
        tiles.sort_by_key(|(pos, _)| (pos.y, pos.x));
        s.serialize_field("tiles", &tiles)?;
        s.serialize_field("rule_tiles", &self.rule_tiles)?;
        s.end()
    }
}

impl<'de> serde::Deserialize<'de> for Tilemap {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(serde::Deserialize)]
        struct Raw {
            cell_size: [f32; 2],
            #[serde(default)]
            tiles: Vec<(CellPos, Tile)>,
            #[serde(default)]
            rule_tiles: Vec<RuleTile>,
        }
        let raw = Raw::deserialize(deserializer)?;
        let mut map = Tilemap::new(Vec2::new(raw.cell_size[0], raw.cell_size[1]));
        for (pos, tile) in raw.tiles {
            map.tiles.insert(pos, tile);
        }
        map.rule_tiles = raw.rule_tiles;
        Ok(map)
    }
}
