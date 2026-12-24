//! 2.5D 立体地形格网（V812）——逐格高度的**单一真源**，服务传奇3/剑网2 式
//! 「格网 + 高度差 + 崖面 + 坡面」地图。
//!
//! 设计边界（与 3D y-up 高度场的区别）：
//! - 本模块是 **2.5D 格网**：每格一个离散高度级（`i16`），世界高度 =
//!   `level * level_height` 米。它不替代 [`boxengine_ecs::terrain::HeightMap`]
//!   （连续 f32 高度场、3D 网格化）；两者服务不同宿主。
//! - 行走规则由 [`ElevationGrid::max_step`] 表达：正交/对角一步允许的
//!   最大高度级差。`max_step = 0` ⇒ 只有同层可走（纯台阶/崖壁）。
//! - 崖面（[`CliffEdge`]）是**数据面**：宿主按需生成可视面（南向/四向），
//!   引擎不强制渲染朝向。坡面由 [`ElevationGrid::bilinear_height_at_world`]
//!   提供连续插值（视觉坡），行走仍走离散格规则。
//! - 坐标：`origin` = 格 (0,0) 的**最小角**世界坐标；格心 =
//!   `origin + (x+0.5, y+0.5) * tile_size`。行主序 `y * width + x`。
//! - 序列化：`serde` 全字段；`levels`/`blocked` 可缺省（空 = 全 0 / 全可走），
//!   旧地图 JSON 直接反序列化不炸。

use serde::{Deserialize, Serialize};

use crate::pathfinding::PathGrid;

/// 默认最大爬升级差：1 级（台阶）。
pub const DEFAULT_MAX_STEP: i16 = 1;

/// 2.5D 高程格网错误。
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum ElevationError {
    #[error("levels 长度 {got} 与 width*height {want} 不一致")]
    LevelCountMismatch { got: usize, want: usize },
    #[error("blocked 长度 {got} 与 width*height {want} 不一致（空 = 全可走）")]
    BlockedCountMismatch { got: usize, want: usize },
    #[error("尺寸非法：width={width} height={height}（均须 > 0）")]
    InvalidSize { width: u32, height: u32 },
    #[error("tile_size/level_height 须为正有限值（tile={tile} level={level}）")]
    InvalidMetrics { tile: f32, level: f32 },
}

/// 崖面朝向（格网 +Y 朝北；与屏幕坐标解耦，由宿主映射）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CliffSide {
    /// -Y 邻格更低（南向崖面，2.5D 俯视最常画的一面）。
    South,
    /// +Y 邻格更低（北向）。
    North,
    /// +X 邻格更低（东向）。
    East,
    /// -X 邻格更低（西向）。
    West,
}

/// 一段崖面：格 (x,y) 在高 `top_level`，相邻格低 `bottom_level`。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct CliffEdge {
    pub x: u32,
    pub y: u32,
    pub side: CliffSide,
    pub top_level: i16,
    pub bottom_level: i16,
}

impl CliffEdge {
    /// 崖面高度（世界米）。
    pub fn height_m(&self, level_height: f32) -> f32 {
        (self.top_level - self.bottom_level) as f32 * level_height
    }
}

/// 2.5D 高程格网。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElevationGrid {
    pub width: u32,
    pub height: u32,
    /// 每格边长（世界米）。
    pub tile_size: f32,
    /// 每个高度级对应的世界高度（米/级）。
    pub level_height: f32,
    /// 一步允许的最大高度级差（>=0）。缺省 1 = 台阶。
    #[serde(default = "default_max_step")]
    pub max_step: i16,
    /// 格 (0,0) 最小角的世界坐标 `[x, z]`。
    #[serde(default)]
    pub origin: [f32; 2],
    /// 逐格高度级（行主序）。空 = 全 0（兼容旧地图）。
    #[serde(default)]
    pub levels: Vec<i16>,
    /// 逐格禁走掩码（行主序）。空 = 全可走。
    #[serde(default)]
    pub blocked: Vec<bool>,
}

fn default_max_step() -> i16 {
    DEFAULT_MAX_STEP
}

impl ElevationGrid {
    /// 新建全 0 高度、全可走的格网。
    pub fn new(width: u32, height: u32, tile_size: f32, level_height: f32) -> Self {
        let n = (width as usize) * (height as usize);
        Self {
            width,
            height,
            tile_size,
            level_height,
            max_step: DEFAULT_MAX_STEP,
            origin: [0.0, 0.0],
            levels: vec![0; n],
            blocked: vec![false; n],
        }
    }

    /// 从行主序高度级构造并校验。
    pub fn from_levels(
        width: u32,
        height: u32,
        tile_size: f32,
        level_height: f32,
        levels: Vec<i16>,
    ) -> Result<Self, ElevationError> {
        if width == 0 || height == 0 {
            return Err(ElevationError::InvalidSize { width, height });
        }
        if !tile_size.is_finite() || tile_size <= 0.0 || !level_height.is_finite() || level_height <= 0.0 {
            return Err(ElevationError::InvalidMetrics { tile: tile_size, level: level_height });
        }
        let want = (width as usize) * (height as usize);
        if levels.len() != want {
            return Err(ElevationError::LevelCountMismatch { got: levels.len(), want });
        }
        Ok(Self {
            width,
            height,
            tile_size,
            level_height,
            max_step: DEFAULT_MAX_STEP,
            origin: [0.0, 0.0],
            levels,
            blocked: vec![false; want],
        })
    }

    /// 只读校验（反序列化后调用；旧 JSON 的 `levels` 缺省自动补齐）。
    pub fn validate(&self) -> Result<(), ElevationError> {
        if self.width == 0 || self.height == 0 {
            return Err(ElevationError::InvalidSize { width: self.width, height: self.height });
        }
        if !self.tile_size.is_finite() || self.tile_size <= 0.0
            || !self.level_height.is_finite() || self.level_height <= 0.0
        {
            return Err(ElevationError::InvalidMetrics {
                tile: self.tile_size,
                level: self.level_height,
            });
        }
        let want = (self.width as usize) * (self.height as usize);
        if !self.levels.is_empty() && self.levels.len() != want {
            return Err(ElevationError::LevelCountMismatch { got: self.levels.len(), want });
        }
        if !self.blocked.is_empty() && self.blocked.len() != want {
            return Err(ElevationError::BlockedCountMismatch { got: self.blocked.len(), want });
        }
        Ok(())
    }

    /// 反序列化后把缺省 `levels` 补成全 0（避免调用方到处判空）。
    pub fn normalize(&mut self) {
        let want = (self.width as usize) * (self.height as usize);
        if self.levels.len() != want {
            self.levels.resize(want, 0);
        }
        if !self.blocked.is_empty() && self.blocked.len() != want {
            self.blocked.resize(want, false);
        }
    }

    #[inline]
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as u32) < self.width && (y as u32) < self.height
    }

    #[inline]
    fn index(&self, x: u32, y: u32) -> usize {
        (y as usize) * (self.width as usize) + (x as usize)
    }

    /// 高度级（越界 = 0）。
    pub fn level_at(&self, x: i32, y: i32) -> i16 {
        if !self.in_bounds(x, y) {
            return 0;
        }
        self.levels.get(self.index(x as u32, y as u32)).copied().unwrap_or(0)
    }

    /// 写高度级（越界静默忽略）。
    pub fn set_level(&mut self, x: i32, y: i32, level: i16) {
        if self.in_bounds(x, y) {
            let i = self.index(x as u32, y as u32);
            if i < self.levels.len() {
                self.levels[i] = level;
            }
        }
    }

    /// 是否禁走（越界 = true，与 [`PathGrid::is_walkable`] 同口径）。
    pub fn is_blocked(&self, x: i32, y: i32) -> bool {
        if !self.in_bounds(x, y) {
            return true;
        }
        if self.blocked.is_empty() {
            return false;
        }
        self.blocked
            .get(self.index(x as u32, y as u32))
            .copied()
            .unwrap_or(false)
    }

    /// 写禁走掩码（越界静默忽略）。
    pub fn set_blocked(&mut self, x: i32, y: i32, blocked: bool) {
        if !self.in_bounds(x, y) {
            return;
        }
        let i = self.index(x as u32, y as u32);
        if self.blocked.is_empty() {
            self.blocked = vec![false; (self.width as usize) * (self.height as usize)];
        }
        if i < self.blocked.len() {
            self.blocked[i] = blocked;
        }
    }

    /// 一步是否可走：目标可走且 `|Δlevel| <= max_step`（越界 false）。
    ///
    /// 对角步同样只看级差；穿角防护由 `PathOptions::allow_corner_cut` 另行
    /// 约束（与 [`PathGrid`] 既有几何一致）。
    pub fn can_step(&self, from_x: i32, from_y: i32, to_x: i32, to_y: i32) -> bool {
        if self.is_blocked(to_x, to_y) {
            return false;
        }
        let delta = (self.level_at(to_x, to_y) as i32) - (self.level_at(from_x, from_y) as i32);
        delta.abs() <= self.max_step.max(0) as i32
    }

    /// 格 (0,0) 最小角的世界坐标 → 格坐标（floor）。
    pub fn world_to_tile(&self, world_x: f32, world_z: f32) -> (i32, i32) {
        let fx = (world_x - self.origin[0]) / self.tile_size;
        let fz = (world_z - self.origin[1]) / self.tile_size;
        (fx.floor() as i32, fz.floor() as i32)
    }

    /// 格心世界坐标。
    pub fn tile_center_world(&self, x: u32, y: u32) -> [f32; 2] {
        [
            self.origin[0] + (x as f32 + 0.5) * self.tile_size,
            self.origin[1] + (y as f32 + 0.5) * self.tile_size,
        ]
    }

    /// 世界点所在格的**离散**高度（米；越界 None）。
    pub fn height_at_world(&self, world_x: f32, world_z: f32) -> Option<f32> {
        let (x, y) = self.world_to_tile(world_x, world_z);
        if !self.in_bounds(x, y) || self.is_blocked(x, y) {
            return None;
        }
        Some(self.level_at(x, y) as f32 * self.level_height)
    }

    /// 世界点的**双线性**高度（米）——供坡面/视觉贴合；不参与行走规则判定。
    ///
    /// 以格心为采样点：格心之间线性插值。越界 None。
    pub fn bilinear_height_at_world(&self, world_x: f32, world_z: f32) -> Option<f32> {
        let fx = (world_x - self.origin[0]) / self.tile_size - 0.5;
        let fz = (world_z - self.origin[1]) / self.tile_size - 0.5;
        let x0 = fx.floor() as i32;
        let y0 = fz.floor() as i32;
        let tx = fx - x0 as f32;
        let ty = fz - y0 as f32;
        if !self.in_bounds(x0, y0) || !self.in_bounds(x0 + 1, y0 + 1) {
            return None;
        }
        if self.is_blocked(x0, y0)
            || self.is_blocked(x0 + 1, y0)
            || self.is_blocked(x0, y0 + 1)
            || self.is_blocked(x0 + 1, y0 + 1)
        {
            return None;
        }
        let h00 = self.level_at(x0, y0) as f32;
        let h10 = self.level_at(x0 + 1, y0) as f32;
        let h01 = self.level_at(x0, y0 + 1) as f32;
        let h11 = self.level_at(x0 + 1, y0 + 1) as f32;
        let a = h00 + (h10 - h00) * tx;
        let b = h01 + (h11 - h01) * tx;
        Some((a + (b - a) * ty) * self.level_height)
    }

    /// 全部崖面（邻格更低的一侧；地图边界不算崖）。
    pub fn cliff_edges(&self) -> Vec<CliffEdge> {
        let mut out = Vec::new();
        for y in 0..self.height {
            for x in 0..self.width {
                if self.is_blocked(x as i32, y as i32) {
                    continue;
                }
                let top = self.level_at(x as i32, y as i32);
                let probes = [
                    (0, -1, CliffSide::South),
                    (0, 1, CliffSide::North),
                    (1, 0, CliffSide::East),
                    (-1, 0, CliffSide::West),
                ];
                for (dx, dy, side) in probes {
                    let nx = x as i32 + dx;
                    let ny = y as i32 + dy;
                    if !self.in_bounds(nx, ny) || self.is_blocked(nx, ny) {
                        continue;
                    }
                    let bottom = self.level_at(nx, ny);
                    if bottom < top {
                        out.push(CliffEdge { x, y, side, top_level: top, bottom_level: bottom });
                    }
                }
            }
        }
        out
    }

    /// 是否与邻格存在高度差（崖/坡边界）。
    pub fn has_cliff_at(&self, x: u32, y: u32) -> bool {
        let top = self.level_at(x as i32, y as i32);
        [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|&(dx, dy)| {
            let nx = x as i32 + dx;
            let ny = y as i32 + dy;
            self.in_bounds(nx, ny) && !self.is_blocked(nx, ny) && self.level_at(nx, ny) != top
        })
    }

    /// 转为带逐边爬升规则的 [`PathGrid`]（walkable = !blocked）。
    pub fn to_path_grid(&self) -> PathGrid {
        let mut grid = PathGrid::new(self.width as i32, self.height as i32);
        for y in 0..self.height {
            for x in 0..self.width {
                if self.is_blocked(x as i32, y as i32) {
                    grid.set_walkable(x as i32, y as i32, false);
                }
            }
        }
        let mut levels = self.levels.clone();
        levels.resize((self.width as usize) * (self.height as usize), 0);
        grid.set_elevation(levels, self.max_step);
        grid
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid2() -> ElevationGrid {
        // 3x2：每行高度 0 / 1 / 3（第三格与第二格差 2 级，超出 max_step=1）。
        ElevationGrid::from_levels(3, 2, 1.0, 0.5, vec![0, 1, 3, 0, 1, 3]).unwrap()
    }

    #[test]
    fn v812_elevation_validation_and_defaults() {
        assert!(ElevationGrid::from_levels(0, 1, 1.0, 1.0, vec![]).is_err());
        assert!(ElevationGrid::from_levels(2, 1, 0.0, 1.0, vec![0, 0]).is_err());
        assert!(matches!(
            ElevationGrid::from_levels(2, 1, 1.0, 1.0, vec![0]),
            Err(ElevationError::LevelCountMismatch { .. })
        ));
        let mut g = ElevationGrid::new(2, 2, 2.0, 0.25);
        g.levels.clear();
        g.normalize();
        assert_eq!(g.levels, vec![0, 0, 0, 0]);
        assert_eq!(g.max_step, DEFAULT_MAX_STEP);
    }

    #[test]
    fn v812_elevation_world_sampling_and_bilinear() {
        let g = grid2();
        // 格心 (0.5,0.5)/(1.5,0.5)/(2.5,0.5) 高 0/0.5/1.5 米。
        assert_eq!(g.height_at_world(0.5, 0.5), Some(0.0));
        assert_eq!(g.height_at_world(1.5, 0.5), Some(0.5));
        // 格心之间双线性：(1.0,1.0) 是四角 (0,1)/(1,1) 的中点。
        let h = g.bilinear_height_at_world(1.0, 1.0).unwrap();
        assert!((h - 0.25).abs() < 1e-6, "bilinear={h}");
        // 越界/禁走 None。
        assert_eq!(g.height_at_world(-0.1, 0.5), None);
        let mut b = grid2();
        b.set_blocked(1, 0, true);
        assert_eq!(b.height_at_world(1.5, 0.5), None);
        assert!(b.bilinear_height_at_world(1.0, 1.0).is_none());
    }

    #[test]
    fn v812_elevation_step_rule() {
        let mut g = grid2();
        g.max_step = 1;
        assert!(g.can_step(0, 0, 1, 0), "0→1 级可走");
        assert!(!g.can_step(1, 0, 2, 0), "1→3 级差 2 超限");
        g.max_step = 2;
        assert!(g.can_step(1, 0, 2, 0), "max_step=2 可走");
        g.max_step = 0;
        assert!(!g.can_step(0, 0, 1, 0), "max_step=0 只能同层");
        assert!(g.can_step(0, 0, 0, 0), "原地恒可");
    }

    #[test]
    fn v812_elevation_cliff_edges() {
        // 3x3：中央高 2 级，四邻 0 级 ⇒ 四条崖面（南/北/东/西）。
        let mut levels = vec![0i16; 9];
        levels[4] = 2;
        let mut g = ElevationGrid::from_levels(3, 3, 1.0, 0.5, levels).unwrap();
        g.max_step = 1;
        let edges = g.cliff_edges();
        assert_eq!(edges.len(), 4, "edges={edges:?}");
        for side in [CliffSide::South, CliffSide::North, CliffSide::East, CliffSide::West] {
            assert!(
                edges.iter().any(|e| e.x == 1 && e.y == 1 && e.side == side),
                "缺 {side:?} 崖面"
            );
        }
        assert!(g.has_cliff_at(1, 1));
        assert!(!g.has_cliff_at(0, 0));
        let e = edges.iter().find(|e| e.side == CliffSide::West).unwrap();
        assert!((e.height_m(0.5) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn v812_elevation_serde_roundtrip_and_legacy_defaults() {
        let mut g = grid2();
        g.origin = [-1.5, 2.0];
        g.set_blocked(2, 0, true);
        let json = serde_json::to_string(&g).unwrap();
        let back: ElevationGrid = serde_json::from_str(&json).unwrap();
        assert_eq!(back, g);
        // 旧 JSON 只有尺寸/尺度 → levels 缺省空，validate 通过，normalize 补 0。
        let legacy = r#"{"width":2,"height":1,"tile_size":1.0,"level_height":0.5}"#;
        let mut old: ElevationGrid = serde_json::from_str(legacy).unwrap();
        assert!(old.validate().is_ok());
        assert!(old.levels.is_empty());
        old.normalize();
        assert_eq!(old.levels, vec![0, 0]);
    }

    #[test]
    fn v812_elevation_to_path_grid_blocks_overstep() {
        let g = grid2();
        let pg = g.to_path_grid();
        assert_eq!(pg.elevation_at(1, 0), Some(1));
        assert!(!pg.can_step(1, 0, 2, 0));
        assert!(pg.can_step(0, 0, 1, 0));
    }
}