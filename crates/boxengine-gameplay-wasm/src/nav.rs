//! 导航 → JS：网格 A* / 流场 / 三角面导航网格（Recast 式体素流水线）/ 群体。
//!
//! 坐标约定与引擎一致：右手系、Y 向上；导航网格的可行走面取 XZ 平面。
//! 遥测（`elapsed_us`）在 wasm32 上恒为 0，表示"未测量"—— 该目标没有 `Instant`。

use boxengine_nav::navmesh::{
    is_walkable, AreaType, CompactNavMesh, CrowdAgent, CrowdManager, NavMeshBuilder, NavMeshConfig,
    Pathfinder, PathQueryConfig, PathResult,
};
use boxengine_nav::pathfinding::{FlowField as CoreFlowField, GridPos, PathGrid, PathOptions, PathRequest, PathStats};
use boxengine_nav::tiled::{build_tiled, TiledNavMesh, TiledNavMeshConfig};
use glam::Vec3;
use wasm_bindgen::prelude::*;

fn flatten(path: &[GridPos]) -> Vec<i32> {
    path.iter().flat_map(|p| [p.x, p.y]).collect()
}

fn options(eight_way: bool, allow_corner_cut: bool) -> PathOptions {
    PathOptions::new().eight_way(eight_way).allow_corner_cut(allow_corner_cut)
}

/// 网格寻路图：每格可走 / 代价 / 高度级，四向或八向 A*。
#[wasm_bindgen]
pub struct NavGrid {
    grid: PathGrid,
    stats: PathStats,
}

#[wasm_bindgen]
impl NavGrid {
    /// 创建全可走的网格；宽 / 高小于 1 按 1 处理。
    #[wasm_bindgen(constructor)]
    pub fn new(width: i32, height: i32) -> NavGrid {
        NavGrid { grid: PathGrid::new(width.max(1), height.max(1)), stats: PathStats::default() }
    }

    /// 网格宽度（格数）。
    pub fn width(&self) -> i32 {
        self.grid.width()
    }

    /// 网格高度（格数）。
    pub fn height(&self) -> i32 {
        self.grid.height()
    }

    /// 坐标是否在网格内。
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        self.grid.in_bounds(x, y)
    }

    /// 设置某格是否可走；越界坐标忽略。
    pub fn set_walkable(&mut self, x: i32, y: i32, walkable: bool) {
        self.grid.set_walkable(x, y, walkable);
    }

    /// 某格是否可走；越界为 `false`。
    pub fn is_walkable(&self, x: i32, y: i32) -> bool {
        self.grid.is_walkable(x, y)
    }

    /// 设置某格的通行代价（缺省 1.0）；越界坐标忽略。
    pub fn set_cost(&mut self, x: i32, y: i32, cost: f32) {
        self.grid.set_cost(x, y, cost);
    }

    /// 某格的通行代价；越界为正无穷。
    pub fn get_cost(&self, x: i32, y: i32) -> f32 {
        self.grid.get_cost(x, y)
    }

    /// 挂接逐格高度级（长度须等于 宽×高；传空数组 = 关闭高程规则）。返回是否接受。
    pub fn set_elevation(&mut self, levels: &[i16], max_step: i16) -> bool {
        self.grid.set_elevation(levels.to_vec(), max_step)
    }

    /// 是否启用高程爬升规则。
    pub fn has_elevation(&self) -> bool {
        self.grid.has_elevation()
    }

    /// 某格高度级；未启用高程或越界返回 `None`。
    pub fn elevation_at(&self, x: i32, y: i32) -> Option<i16> {
        self.grid.elevation_at(x, y)
    }

    /// 能否从一格走到相邻格（目标可走 + 启用高程时级差 ≤ 最大爬升）；越界为 `false`。
    pub fn can_step(&self, from_x: i32, from_y: i32, to_x: i32, to_y: i32) -> bool {
        self.grid.can_step(from_x, from_y, to_x, to_y)
    }

    /// 恢复为全可走、代价 1.0（高程规则保留）。
    pub fn clear(&mut self) {
        self.grid.clear();
    }

    /// 四向 A*。返回 `[x, y, …]`（含起点与终点）；起点 / 终点不可走或不可达返回 `None`。
    /// 遥测见 `stats`。
    pub fn find_path(&mut self, start_x: i32, start_y: i32, end_x: i32, end_y: i32) -> Option<Vec<i32>> {
        let (path, stats) = self.grid.find_path_with_options(
            start_x, start_y, end_x, end_y,
            &PathOptions::default(),
        )?;
        self.stats = stats;
        Some(flatten(&path))
    }

    /// 可选四向 / 八向 A*。`eight_way` 允许对角步；`allow_corner_cut` 允许对角步只看目标格
    /// （关闭时对角步要求两个正交邻格都可走，防止钻墙角）。返回值同 `find_path`。
    pub fn find_path_options(
        &mut self,
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
        eight_way: bool,
        allow_corner_cut: bool,
    ) -> Option<Vec<i32>> {
        let (path, stats) = self.grid.find_path_with_options(
            start_x, start_y, end_x, end_y,
            &options(eight_way, allow_corner_cut),
        )?;
        self.stats = stats;
        Some(flatten(&path))
    }

    /// 最近一次寻路的遥测：`[nodes_visited, nodes_expanded, elapsed_us]`。
    /// `elapsed_us` 在 wasm32 上恒为 0（未测量）。
    pub fn stats(&self) -> Vec<f64> {
        vec![
            self.stats.nodes_visited as f64,
            self.stats.nodes_expanded as f64,
            self.stats.elapsed_us as f64,
        ]
    }

    /// 视线平滑：把路径里的拐点拉直（只保留能直线走到的转折点）。
    /// 入参 / 返回值都是 `[x, y, …]`。
    pub fn smooth_path(&self, path: &[i32]) -> Vec<i32> {
        let points: Vec<GridPos> =
            path.chunks_exact(2).map(|c| GridPos::new(c[0], c[1])).collect();
        flatten(&self.grid.smooth_path(&points))
    }

    /// 批量寻路（同图多请求，共享节点预算）。`requests = [sx, sy, ex, ey, …]`；
    /// `budget_nodes` 为 0 表示不设预算。每个请求输出 `[found(0|1), path_len, x, y, …]`，
    /// 预算耗尽后的请求 `found = 0, path_len = 0`。`requests` 长度不是 4 的倍数时抛错。
    pub fn find_paths_batch(
        &mut self,
        requests: &[i32],
        eight_way: bool,
        allow_corner_cut: bool,
        budget_nodes: u32,
    ) -> Result<Vec<i32>, JsValue> {
        let parsed = parse_requests(requests).map_err(|e| JsValue::from_str(&e))?;
        let (results, total) = self.grid.find_paths_batch_with_options(
            &parsed,
            &options(eight_way, allow_corner_cut),
            (budget_nodes != 0).then_some(budget_nodes),
        );
        self.stats = PathStats {
            nodes_visited: total.nodes_visited,
            nodes_expanded: total.nodes_expanded,
            elapsed_us: total.elapsed_us,
        };
        let mut out = Vec::with_capacity(requests.len() / 4 * 4);
        for result in results {
            match result.path {
                Some(path) => {
                    out.push(1);
                    out.push(path.len() as i32);
                    out.extend(flatten(&path));
                }
                None => {
                    out.push(0);
                    out.push(0);
                }
            }
        }
        Ok(out)
    }
}

fn parse_requests(requests: &[i32]) -> Result<Vec<PathRequest>, String> {
    if requests.len() % 4 != 0 {
        return Err(format!("requests 长度必须是 4 的倍数，实际 {}", requests.len()));
    }
    Ok(requests
        .chunks_exact(4)
        .map(|r| PathRequest { start: GridPos::new(r[0], r[1]), end: GridPos::new(r[2], r[3]) })
        .collect())
}

/// 流场：以一个目标点为根的整图方向场，所有单位共用一次计算。
#[wasm_bindgen]
pub struct FlowField {
    field: CoreFlowField,
    width: i32,
    height: i32,
}

#[wasm_bindgen]
impl FlowField {
    /// 为 `grid` 上的目标格构建流场；目标格不可走返回 `None`。
    pub fn build(grid: &NavGrid, goal_x: i32, goal_y: i32) -> Option<FlowField> {
        let field = CoreFlowField::build(&grid.grid, goal_x, goal_y)?;
        Some(FlowField { field, width: grid.width(), height: grid.height() })
    }

    /// 某格的行进方向单位向量 `[dx, dy]`。越界返回 `None`；目标格与不可达格（含墙格）
    /// 返回零向量 `[0, 0]`。
    pub fn sample(&self, x: i32, y: i32) -> Option<Vec<f32>> {
        self.field.sample(x, y).map(|(dx, dy)| vec![dx, dy])
    }

    /// 整图方向场：`[dx, dy, …]`（行优先，长度 = 宽×高×2）；不可达格为 `(0, 0)`。
    pub fn directions(&self) -> Vec<f32> {
        let mut out = Vec::with_capacity((self.width * self.height * 2) as usize);
        for y in 0..self.height {
            for x in 0..self.width {
                match self.field.sample(x, y) {
                    Some((dx, dy)) => out.extend_from_slice(&[dx, dy]),
                    None => out.extend_from_slice(&[0.0, 0.0]),
                }
            }
        }
        out
    }
}

/// 解析导航网格配置（JSON 对象，字段可省略；空串 = 全缺省）。
fn parse_config(json: &str) -> Result<NavMeshConfig, String> {
    let mut config = NavMeshConfig::default();
    if json.trim().is_empty() {
        return Ok(config);
    }
    let raw: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("导航网格配置 JSON 解析失败: {e}"))?;
    let unknown: Vec<&str> = raw
        .as_object()
        .ok_or("导航网格配置必须是一个 JSON 对象")?
        .keys()
        .map(String::as_str)
        .filter(|k| !matches!(*k, "cell_size" | "cell_height" | "agent_radius" | "agent_height" | "agent_max_slope" | "agent_max_climb" | "region_min_size" | "region_merge_size" | "edge_max_length" | "detail_sample_distance" | "detail_max_error"))
        .collect();
    if !unknown.is_empty() {
        return Err(format!("导航网格配置含未知字段: {unknown:?}"));
    }
    let num = |key: &str| raw.get(key).and_then(|v| v.as_f64()).map(|v| v as f32);
    let int = |key: &str| raw.get(key).and_then(|v| v.as_u64()).map(|v| v as u32);
    if let Some(v) = num("cell_size") { config.cell_size = v; }
    if let Some(v) = num("cell_height") { config.cell_height = v; }
    if let Some(v) = num("agent_radius") { config.agent_radius = v; }
    if let Some(v) = num("agent_height") { config.agent_height = v; }
    if let Some(v) = num("agent_max_slope") { config.agent_max_slope = v; }
    if let Some(v) = num("agent_max_climb") { config.agent_max_climb = v; }
    if let Some(v) = int("region_min_size") { config.region_min_size = v; }
    if let Some(v) = int("region_merge_size") { config.region_merge_size = v; }
    if let Some(v) = num("edge_max_length") { config.edge_max_length = v; }
    if let Some(v) = num("detail_sample_distance") { config.detail_sample_distance = v; }
    if let Some(v) = num("detail_max_error") { config.detail_max_error = v; }
    if config.cell_size <= 0.0 || config.cell_height <= 0.0 {
        return Err("cell_size 与 cell_height 必须大于 0".into());
    }
    Ok(config)
}

/// 区域标签 → `AreaType`：0 Walkable / 1 Blocked / 2 Water / 3 Road / 4 Grass / 5 Dirt / 其他 Custom(tag)。
/// 与上游 `AreaType::from_tag` 同码。
fn parse_triangles(
    vertices: &[f32],
    indices: &[u32],
    areas: &[u8],
) -> Result<Vec<(Vec3, Vec3, Vec3, AreaType)>, String> {
    parse_triangles_with(vertices, indices, areas, true)
}

/// `require_non_empty = false` 允许空世界（分瓦片网格的流式用法）。
fn parse_triangles_with(
    vertices: &[f32],
    indices: &[u32],
    areas: &[u8],
    require_non_empty: bool,
) -> Result<Vec<(Vec3, Vec3, Vec3, AreaType)>, String> {
    if vertices.len() % 3 != 0 {
        return Err(format!("vertices 长度必须是 3 的倍数，实际 {}", vertices.len()));
    }
    if (require_non_empty && indices.is_empty()) || indices.len() % 3 != 0 {
        return Err(format!(
            "indices {}且长度为 3 的倍数，实际 {}",
            if require_non_empty { "必须非空" } else { "" },
            indices.len()
        ));
    }
    let vertex_count = vertices.len() / 3;
    if let Some(bad) = indices.iter().find(|&&i| i as usize >= vertex_count) {
        return Err(format!("indices 含越界下标 {bad}（顶点数 {vertex_count}）"));
    }
    if !areas.is_empty() && areas.len() != indices.len() / 3 {
        return Err(format!(
            "areas 长度必须是三角形数 {}（或传空数组），实际 {}",
            indices.len() / 3,
            areas.len()
        ));
    }
    let points: Vec<Vec3> =
        vertices.chunks_exact(3).map(|c| Vec3::new(c[0], c[1], c[2])).collect();
    Ok(indices
        .chunks_exact(3)
        .enumerate()
        .map(|(i, t)| {
            let area = areas.get(i).map_or(AreaType::Walkable, |&tag| AreaType::from_tag(tag));
            (points[t[0] as usize], points[t[1] as usize], points[t[2] as usize], area)
        })
        .collect())
}

fn build_mesh(
    vertices: &[f32],
    indices: &[u32],
    areas: &[u8],
    config_json: &str,
) -> Result<CompactNavMesh, String> {
    let triangles = parse_triangles(vertices, indices, areas)?;
    let config = parse_config(config_json)?;
    Ok(NavMeshBuilder::build_from_triangles(&triangles, &config))
}

/// 三角面导航网格：由三角网格体素化烘焙，支持多边形 A* + 漏斗平滑。
#[wasm_bindgen]
pub struct NavMesh {
    mesh: CompactNavMesh,
    last: PathResult,
}

#[wasm_bindgen]
impl NavMesh {
    /// 从三角网格烘焙导航网格。
    /// `vertices = [x, y, z, …]`；`indices` 每 3 个一三角形；`areas` 为每个三角形的区域标签
    /// （空数组 = 全可走）；`config_json` 为体素 / 半径 / 坡度等配置，空串 = 缺省。
    /// 输入不合法时抛错。
    #[wasm_bindgen(constructor)]
    pub fn build(vertices: &[f32], indices: &[u32], areas: &[u8], config_json: &str) -> Result<NavMesh, JsValue> {
        let mesh = build_mesh(vertices, indices, areas, config_json).map_err(|e| JsValue::from_str(&e))?;
        Ok(NavMesh { mesh, last: PathResult::default() })
    }

    /// 烘焙出的可行走多边形数。为 0 表示输入没有产生可行走面。
    pub fn polygon_count(&self) -> usize {
        self.mesh.polygons.len()
    }

    /// 烘焙出的顶点数。
    pub fn vertex_count(&self) -> usize {
        self.mesh.vertices.len()
    }

    /// A* + 漏斗平滑。返回世界坐标路径 `[x, y, z, …]`（含起终点）。
    /// 网格没有多边形时返回空数组。长度与是否部分路径见 `path_length` / `path_partial`。
    pub fn find_path(&mut self, start_x: f32, start_y: f32, start_z: f32, end_x: f32, end_y: f32, end_z: f32) -> Vec<f32> {
        self.last = if self.mesh.polygons.is_empty() {
            PathResult::default()
        } else {
            Pathfinder::find_path(
                &self.mesh,
                Vec3::new(start_x, start_y, start_z),
                Vec3::new(end_x, end_y, end_z),
                &PathQueryConfig::default(),
            )
        };
        self.last.points.iter().flat_map(|p| [p.x, p.y, p.z]).collect()
    }

    /// 最近一次寻路的路径长度（世界单位）。
    pub fn path_length(&self) -> f32 {
        self.last.length
    }

    /// 最近一次寻路是否只到达"最接近的可走点"（目标不可达时为 `true`）。
    pub fn path_partial(&self) -> bool {
        self.last.partial
    }

    /// 离给定点最近的多边形：`[polygon_index, x, y, z]`；网格为空返回 `None`。
    pub fn find_nearest(&self, x: f32, y: f32, z: f32) -> Option<Vec<f32>> {
        if self.mesh.polygons.is_empty() {
            return None;
        }
        let (index, point) = Pathfinder::find_nearest_polygon(&self.mesh, Vec3::new(x, y, z));
        Some(vec![index as f32, point.x, point.y, point.z])
    }

    /// 点附近 `radius` 内是否有可行走多边形。
    pub fn is_walkable(&self, x: f32, y: f32, z: f32, radius: f32) -> bool {
        is_walkable(&self.mesh, Vec3::new(x, y, z), radius)
    }

    /// 可行走性射线：直线 `start → end` 是否全程可走。返回
    /// `[t, walkable(0|1), hit_x, hit_y, hit_z]`，全程可走时 `t = -1` 且命中点为 0。
    pub fn raycast(&self, start_x: f32, start_y: f32, start_z: f32, end_x: f32, end_y: f32, end_z: f32) -> Vec<f32> {
        if self.mesh.polygons.is_empty() {
            return vec![-1.0, 0.0, 0.0, 0.0, 0.0];
        }
        let result = Pathfinder::raycast(
            &self.mesh,
            Vec3::new(start_x, start_y, start_z),
            Vec3::new(end_x, end_y, end_z),
        );
        let (t, hit) = match result.hit_point {
            Some(point) if result.t.is_finite() => (result.t, [point.x, point.y, point.z]),
            _ => (-1.0, [0.0; 3]),
        };
        vec![t, if result.walkable { 1.0 } else { 0.0 }, hit[0], hit[1], hit[2]]
    }
}

/// 群体：共享一张导航网格的多智能体，各自寻路 + 前往目标。
#[wasm_bindgen]
pub struct Crowd {
    manager: CrowdManager,
}

fn agent_state_code(state: boxengine_nav::navmesh::AgentState) -> u8 {
    use boxengine_nav::navmesh::AgentState;
    match state {
        AgentState::Idle => 0,
        AgentState::Moving => 1,
        AgentState::Waiting => 2,
        AgentState::Invalid => 3,
    }
}

#[wasm_bindgen]
impl Crowd {
    /// 创建空群体。
    #[wasm_bindgen(constructor)]
    pub fn new() -> Crowd {
        Crowd { manager: CrowdManager::new(PathQueryConfig::default()) }
    }

    /// 添加智能体；返回其下标。
    pub fn add_agent(&mut self, x: f32, y: f32, z: f32, max_speed: f32, radius: f32) -> usize {
        let mut agent = CrowdAgent::default();
        agent.position = Vec3::new(x, y, z);
        agent.max_speed = max_speed;
        agent.radius = radius;
        self.manager.add_agent(agent)
    }

    /// 移除智能体；下标无效返回 `false`。
    pub fn remove_agent(&mut self, index: usize) -> bool {
        self.manager.remove_agent(index).is_some()
    }

    /// 设置智能体目标（下一帧重新寻路）；下标无效返回 `false`。
    pub fn set_target(&mut self, index: usize, x: f32, y: f32, z: f32) -> bool {
        if index >= self.manager.agents.len() {
            return false;
        }
        self.manager.set_target(index, Vec3::new(x, y, z));
        true
    }

    /// 智能体数。
    pub fn agent_count(&self) -> usize {
        self.manager.agents.len()
    }

    /// 推进 `dt` 秒（对需要新路径的智能体在 `navmesh` 上寻路，然后积分）。
    pub fn update(&mut self, navmesh: &NavMesh, dt: f32) {
        self.manager.update(&navmesh.mesh, dt);
    }

    /// 全部智能体位置：`[x, y, z, …]`（按下标）。
    pub fn positions(&self) -> Vec<f32> {
        self.manager
            .agents
            .iter()
            .flat_map(|a| [a.position.x, a.position.y, a.position.z])
            .collect()
    }

    /// 全部智能体状态码（按下标）：0 = Idle / 1 = Moving / 2 = Waiting / 3 = Invalid。
    pub fn states(&self) -> Vec<u8> {
        self.manager.agents.iter().map(|a| agent_state_code(a.state)).collect()
    }
}

/// 分瓦片导航网格 → JS：大地图按瓦片烘焙，跨瓦片寻路（门户拼接）。
///
/// 与 `NavMesh` 同一套三角形输入（`vertices` / `indices` / `areas`），但世界会按
/// `tile_size`（米）切块分别体素化，瓦片边界自动发现门户。`NavPolygon` 的 u16 顶点索引帽
/// 让 untiled 网格在约 65k 顶点饱和（≈300×300 m @0.5 m），大地图必须用它。
///
/// 返回布局：
/// - `find_path` → `[x, y, z, …]`（世界坐标；不可达 / 投影超出 5 m 返回空数组并 `path_partial` = true）；
/// - `stats` → `[tiles_total, tiles_walkable, tiles_overflow_skipped, polygons_total, vertices_total, portals_total]`；
/// - `project_point` → `[tile_index, x, y, z]`；
/// - `portal_pairs` → `[tile_a, tile_b, …]`（`a < b`，行主序索引）；`portal_points(a, b)` → `[x, y, z, …]`。
#[wasm_bindgen]
pub struct TiledNav {
    mesh: TiledNavMesh,
    last: PathResult,
}

#[wasm_bindgen]
impl TiledNav {
    /// 烘焙分瓦片导航网格；`tile_size` ≤ 0 时用缺省 64 m。
    #[wasm_bindgen(constructor)]
    pub fn new(
        vertices: &[f32],
        indices: &[u32],
        areas: &[u8],
        config_json: &str,
        tile_size: f32,
    ) -> Result<TiledNav, JsValue> {
        let build = || -> Result<TiledNav, String> {
            let triangles = parse_triangles_with(vertices, indices, areas, false)?;
            let config = parse_config(config_json)?;
            let tile_size = if tile_size > 0.0 { tile_size } else { 64.0 };
            let mesh = build_tiled(&triangles, &config, &TiledNavMeshConfig { tile_size });
            Ok(TiledNav { mesh, last: PathResult { points: Vec::new(), polygons: Vec::new(), length: 0.0, partial: true } })
        };
        build().map_err(|e| JsValue::from_str(&e))
    }

    pub fn tile_size(&self) -> f32 {
        self.mesh.tile_size
    }

    pub fn tiles_x(&self) -> u32 {
        self.mesh.tiles_x
    }

    pub fn tiles_z(&self) -> u32 {
        self.mesh.tiles_z
    }

    /// 瓦片原点（世界 XZ 最小角）。
    pub fn origin(&self) -> Vec<f32> {
        self.mesh.origin.to_vec()
    }

    /// 统计见模块文档；`tiles_overflow_skipped > 0` 表示该区域顶点饱和、寻路覆盖不完整。
    pub fn stats(&self) -> Vec<u32> {
        let stats = self.mesh.stats();
        vec![
            stats.tiles_total,
            stats.tiles_walkable,
            stats.tiles_overflow_skipped,
            stats.polygons_total,
            stats.vertices_total,
            stats.portals_total,
        ]
    }

    /// 跨瓦片寻路（世界坐标）；结果同时供 `path_length` / `path_partial` 读取。
    #[allow(clippy::too_many_arguments)]
    pub fn find_path(&mut self, start_x: f32, start_y: f32, start_z: f32, end_x: f32, end_y: f32, end_z: f32) -> Vec<f32> {
        let start = Vec3::new(start_x, start_y, start_z);
        let end = Vec3::new(end_x, end_y, end_z);
        self.last = self.mesh.find_path(start, end, &PathQueryConfig::default());
        self.last.points.iter().flat_map(|p| [p.x, p.y, p.z]).collect()
    }

    /// 最近一次寻路的长度（米）。
    pub fn path_length(&self) -> f32 {
        self.last.length
    }

    /// 最近一次寻路是否是部分结果（起点 / 终点投影不到网格，或跨瓦片图不连通）。
    pub fn path_partial(&self) -> bool {
        self.last.partial
    }

    /// 点投影到最近的可走瓦片：`[tile_index, x, y, z]`；5 m 内没有可行走面返回 `undefined`。
    pub fn project_point(&self, x: f32, y: f32, z: f32) -> Option<Vec<f32>> {
        self.mesh
            .project_point(Vec3::new(x, y, z))
            .map(|(tile, p)| vec![tile as f32, p.x, p.y, p.z])
    }

    /// 世界 XZ 所在瓦片的下标；世界为空返回 `undefined`。
    pub fn tile_index_at(&self, x: f32, z: f32) -> Option<u32> {
        self.mesh.tile_index_at(x, z).map(|i| i as u32)
    }

    /// 门户对 `[tile_a, tile_b, …]`（`a < b`）。
    pub fn portal_pairs(&self) -> Vec<u32> {
        self.mesh.portals().keys().flat_map(|(a, b)| [*a as u32, *b as u32]).collect()
    }

    /// 某对瓦片之间的门户点 `[x, y, z, …]`；没有这对门户返回空数组。
    pub fn portal_points(&self, a: u32, b: u32) -> Vec<f32> {
        let key = if a < b { (a as usize, b as usize) } else { (b as usize, a as usize) };
        self.mesh
            .portals()
            .get(&key)
            .map(|points| points.iter().flat_map(|p| [p[0], p[1], p[2]]).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10×10 网格，x = 4 的 y ∈ 0..=6 一列是墙。
    fn walled_grid() -> NavGrid {
        let mut grid = NavGrid::new(10, 10);
        for y in 0..=6 {
            grid.set_walkable(4, y, false);
        }
        grid
    }

    fn pairs(path: &[i32]) -> Vec<(i32, i32)> {
        path.chunks_exact(2).map(|c| (c[0], c[1])).collect()
    }

    #[test]
    fn grid_paths_route_around_walls() {
        let mut grid = walled_grid();
        assert_eq!((grid.width(), grid.height()), (10, 10));
        assert!(grid.in_bounds(9, 9) && !grid.in_bounds(10, 0) && !grid.in_bounds(-1, 0));
        assert!(!grid.is_walkable(4, 3));
        assert!(grid.is_walkable(4, 8), "墙只到 y = 6");
        grid.set_walkable(10, 10, false);
        assert!(!grid.in_bounds(10, 10), "越界写入被忽略");
        assert_eq!(grid.get_cost(4, 3), 1.0, "墙格仍有代价；越界为无穷");
        assert!(grid.get_cost(-1, -1).is_infinite());

        let four = grid.find_path(0, 0, 9, 0).expect("绕墙可达");
        let cells = pairs(&four);
        assert_eq!(cells.len(), 24);
        assert_eq!((cells[0], cells[23]), ((0, 0), (9, 0)), "含起点与终点");
        for (a, b) in cells.windows(2).map(|w| (w[0], w[1])) {
            assert_eq!((a.0 - b.0).abs() + (a.1 - b.1).abs(), 1, "四向路径每步走一格");
            assert!(grid.is_walkable(b.0, b.1), "路径不穿墙");
        }
        let stats = grid.stats();
        assert_eq!(stats.len(), 3);
        assert!(stats[0] > 0.0 && stats[1] > 0.0, "遥测：考察 / 生成节点数 {stats:?}");

        let eight = grid.find_path_options(0, 0, 9, 0, true, false).unwrap();
        assert_eq!(pairs(&eight).len(), 17, "八向更短");
        for (a, b) in pairs(&eight).windows(2).map(|w| (w[0], w[1])) {
            assert!((a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1);
            assert!(grid.is_walkable(b.0, b.1));
        }
        let cut = grid.find_path_options(0, 0, 9, 0, true, true).unwrap();
        assert!(pairs(&cut).len() <= pairs(&eight).len(), "允许穿角不会更长");

        assert!(grid.find_path(4, 0, 9, 0).is_none(), "起点在墙里 ⇒ None");
        assert!(grid.find_path(0, 0, 4, 3).is_none(), "终点在墙里 ⇒ None");
        grid.clear();
        assert!(grid.is_walkable(4, 3), "clear 恢复全可走");
    }

    #[test]
    fn smoothing_batch_and_telemetry_shape() {
        let mut grid = walled_grid();
        let four = grid.find_path(0, 0, 9, 0).unwrap();
        let smooth = grid.smooth_path(&four);
        let cells = pairs(&smooth);
        assert!(cells.len() < pairs(&four).len(), "平滑后拐点更少: {} vs {}", cells.len(), four.len() / 2);
        assert_eq!((cells[0], cells[cells.len() - 1]), ((0, 0), (9, 0)));
        assert_eq!(grid.smooth_path(&[]), Vec::<i32>::new());

        let requests = [0, 0, 9, 0, 4, 0, 4, 5, 0, 0, 0, 0];
        let batch = grid.find_paths_batch(&requests, true, false, 0).unwrap();
        // 请求 1 可达；请求 2 起点在墙里；请求 3 原地。
        assert_eq!(&batch[..2], &[1, 17]);
        assert_eq!(batch[2 + 34..2 + 34 + 2], [0, 0]);
        assert_eq!(&batch[batch.len() - 3..], &[1, 1, 0, 0][1..], "原地路径 found=1 len=1 (0,0)");
        assert_eq!(batch[batch.len() - 4], 1);

        // 节点预算只够第一个请求：其余请求回"未找到"而不是 panic。
        let tight = grid.find_paths_batch(&[0, 0, 9, 0, 0, 0, 9, 0, 0, 0, 9, 0], true, false, 10).unwrap();
        assert_eq!(&tight[..2], &[1, 17]);
        assert_eq!(&tight[2 + 34..], &[0, 0, 0, 0]);

        let err = parse_requests(&[1, 2, 3]).err().unwrap();
        assert!(err.contains("4 的倍数"), "{err}");
    }

    #[test]
    fn flow_field_points_every_reachable_cell_towards_the_goal() {
        let grid = walled_grid();
        let field = FlowField::build(&grid, 9, 0).expect("目标格可走");
        assert_eq!(field.sample(9, 0), Some(vec![0.0, 0.0]), "目标格方向为零");
        assert!(field.sample(10, 0).is_none(), "越界返回 None，实际 {:?}", field.sample(10, 0));
        assert_eq!(field.sample(4, 3), Some(vec![0.0, 0.0]), "墙格不可达 ⇒ 零向量");
        let dirs = field.directions();
        assert_eq!(dirs.len(), 200, "宽×高×2");
        for y in 0..10i32 {
            for x in 0..10i32 {
                let at = ((y * 10 + x) * 2) as usize;
                let (dx, dy) = (dirs[at], dirs[at + 1]);
                if (x, y) != (9, 0) && grid.is_walkable(x, y) {
                    assert!(((dx * dx + dy * dy).sqrt() - 1.0).abs() < 1e-5, "({x},{y}) 应为单位向量");
                } else if (x, y) == (9, 0) {
                    assert_eq!((dx, dy), (0.0, 0.0));
                } else {
                    assert_eq!((dx, dy), (0.0, 0.0), "墙格为 (0, 0)");
                }
            }
        }
        assert!(FlowField::build(&grid, 4, 0).is_none(), "目标在墙里 ⇒ None");
    }

    #[test]
    fn elevation_rules_block_steps_that_climb_too_high() {
        let mut grid = NavGrid::new(3, 2);
        assert!(!grid.has_elevation());
        assert!(grid.can_step(0, 0, 1, 0), "未启用高程：只看可走");
        // 左列高度 0，中 / 右列高度 5：最大爬升 1 时翻不过去。
        assert!(grid.set_elevation(&[0, 5, 5, 0, 5, 5], 1));
        assert!(grid.has_elevation());
        assert_eq!(grid.elevation_at(1, 0), Some(5));
        assert_eq!(grid.elevation_at(9, 9), None);
        assert!(!grid.can_step(0, 0, 1, 0));
        assert!(grid.can_step(1, 0, 2, 0), "同高度可走");
        assert!(grid.set_elevation(&[], 1), "传空 = 关闭高程规则");
        assert!(!grid.has_elevation());
        assert!(grid.can_step(0, 0, 1, 0));
        assert!(!grid.set_elevation(&[0, 1], 1), "长度不符被拒绝");
    }

    /// 20×20 的地面，切成 8×8 个四边形（128 个三角形）。
    fn ground_quad() -> (Vec<f32>, Vec<u32>) {
        let (n, half) = (8.0f32, 10.0f32);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for j in 0..8 {
            for i in 0..8 {
                let (x0, x1) = (-half + 20.0 * i as f32 / n, -half + 20.0 * (i + 1) as f32 / n);
                let (z0, z1) = (-half + 20.0 * j as f32 / n, -half + 20.0 * (j + 1) as f32 / n);
                let base = (vertices.len() / 3) as u32;
                vertices.extend_from_slice(&[x0, 0.0, z0, x1, 0.0, z0, x1, 0.0, z1, x0, 0.0, z1]);
                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
        (vertices, indices)
    }

    #[test]
    fn triangle_mesh_bakes_into_a_walkable_navmesh() {
        let (vertices, indices) = ground_quad();
        let mut mesh = NavMesh::build(&vertices, &indices, &[], r#"{"cell_size": 0.25}"#).unwrap();
        assert!(mesh.polygon_count() > 0);
        assert!(mesh.vertex_count() > 0);
        assert!(mesh.is_walkable(0.0, 0.0, 0.0, 1.0));
        assert!(!mesh.is_walkable(0.0, 50.0, 0.0, 1.0), "离地 50 m 不可走");

        let path = mesh.find_path(-8.0, 0.0, -8.0, 8.0, 0.0, 8.0);
        let points: Vec<[f32; 3]> = path.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        assert!(points.len() >= 2, "至少起终点: {points:?}");
        assert!(!mesh.path_partial(), "开阔地面可达");
        assert!((points[0][0] + 8.0).abs() < 0.3 && (points[0][2] + 8.0).abs() < 0.3, "起点贴齐 {points:?}");
        assert!((points[points.len() - 1][0] - 8.0).abs() < 0.3, "终点贴齐 {points:?}");
        // 起终点直线距离 16√2 ≈ 22.63；路径不会比直线短。
        assert!(mesh.path_length() >= 22.6, "长度 {}", mesh.path_length());
        assert_eq!(mesh.raycast(-8.0, 0.0, -8.0, 8.0, 0.0, 8.0), vec![-1.0, 1.0, 0.0, 0.0, 0.0], "全程可走");

        let nearest = mesh.find_nearest(0.0, 0.0, 0.0).unwrap();
        assert_eq!(nearest.len(), 4);
        assert!(nearest[1].abs() < 0.5 && nearest[3].abs() < 0.5, "最近点在原点附近 {nearest:?}");
    }

    #[test]
    fn fully_blocked_mesh_degrades_to_empty_results() {
        let (vertices, indices) = ground_quad();
        let mut mesh = NavMesh::build(&vertices, &indices, &[1u8; 128], "").unwrap();
        assert_eq!(mesh.polygon_count(), 0, "全部 Blocked ⇒ 没有可行走面");
        assert!(mesh.find_path(0.0, 0.0, 0.0, 1.0, 0.0, 0.0).is_empty());
        assert!(!mesh.path_partial());
        assert_eq!(mesh.find_nearest(0.0, 0.0, 0.0), None);
        assert!(!mesh.is_walkable(0.0, 0.0, 0.0, 5.0));
        assert_eq!(mesh.raycast(0.0, 0.0, 0.0, 1.0, 0.0, 0.0), vec![-1.0, 0.0, 0.0, 0.0, 0.0]);
    }

    /// 96 m × 32 m 的地面条带，切成 3×1 个 32 m 瓦片（跨瓦片寻路的最小场景）。
    fn strip_terrain() -> (Vec<f32>, Vec<u32>) {
        let (length, depth, step) = (96.0f32, 32.0f32, 2.0f32);
        let (nx, nz) = ((length / step) as usize, (depth / step) as usize);
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for iz in 0..nz {
            for ix in 0..nx {
                let x0 = -length / 2.0 + ix as f32 * step;
                let z0 = -depth / 2.0 + iz as f32 * step;
                let x1 = x0 + step;
                let z1 = z0 + step;
                let base = (vertices.len() / 3) as u32;
                vertices.extend_from_slice(&[x0, 0.0, z0, x1, 0.0, z0, x1, 0.0, z1, x0, 0.0, z1]);
                indices.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
            }
        }
        (vertices, indices)
    }

    #[test]
    fn tiled_nav_bakes_multiple_tiles_and_paths_across_them() {
        let (vertices, indices) = strip_terrain();
        let mut tiled = TiledNav::new(&vertices, &indices, &[], r#"{"cell_size":0.5}"#, 32.0).unwrap();
        // 原点按 tile_size 向下取整（-48 → -64），所以 96×32 m 覆盖 4×2 个 32 m 瓦片。
        assert_eq!((tiled.tiles_x(), tiled.tiles_z()), (4, 2));
        assert!((tiled.tile_size() - 32.0).abs() < 1e-6);
        let stats = tiled.stats();
        assert_eq!(stats.len(), 6);
        assert_eq!(stats[0], 8, "4×2 瓦片");
        assert!(stats[1] >= 4, "整条地面至少覆盖 4 个瓦片: {stats:?}");
        assert_eq!(stats[2], 0, "32 m 瓦片远低于顶点帽");
        assert!(stats[4] > 0 && stats[5] >= 4, "相邻瓦片必须有门户: {stats:?}");

        let path = tiled.find_path(-45.0, 0.0, 0.0, 45.0, 0.0, 0.0);
        assert!(path.len() >= 6, "至少起终点: {path:?}");
        assert!(!tiled.path_partial(), "整条地面应连通");
        assert!(tiled.path_length() > 88.0, "长度 {}", tiled.path_length());
        assert!((path[0] + 45.0).abs() < 1.0 && (path[path.len() - 3] - 45.0).abs() < 1.0);

        let projected = tiled.project_point(40.0, 0.0, 0.0).unwrap();
        // 行主序索引 = tz * tiles_x + tx；地面在 z ∈ [-16, 16] ⇒ tz = 1。
        assert_eq!(projected[0], 7.0, "最右侧瓦片");
        assert_eq!(tiled.tile_index_at(-45.0, 0.0), Some(4));
        assert_eq!(tiled.tile_index_at(45.0, 0.0), Some(7));

        let pairs = tiled.portal_pairs();
        assert_eq!(pairs.len() % 2, 0);
        assert!(pairs.len() >= 8, "4×2 瓦片至少 8 对相邻: {pairs:?}");
        assert_eq!((pairs[0], pairs[1]), (0, 1));
        let points = tiled.portal_points(1, 0);
        assert!(!points.is_empty() && points.len() % 3 == 0, "{points:?}");
        assert!(tiled.portal_points(0, 3).is_empty(), "不相邻瓦片没有门户");
    }

    #[test]
    fn tiled_nav_rejects_bad_input_and_handles_empty_world() {
        let (vertices, indices) = strip_terrain();
        assert!(parse_triangles(&vertices, &[0, 1], &[]).is_err());
        assert!(parse_triangles(&[0.0, 0.0], &indices, &[]).is_err());
        // 空三角网：合法但没有任何瓦片可走。
        let mut empty = TiledNav::new(&[], &[], &[], "", 16.0).unwrap();
        assert_eq!(empty.stats()[0], 0);
        assert!(empty.find_path(0.0, 0.0, 0.0, 1.0, 0.0, 1.0).is_empty());
        assert!(empty.path_partial());
        assert_eq!(empty.project_point(0.0, 0.0, 0.0), None);
        assert_eq!(empty.tile_index_at(0.0, 0.0), None);
    }

    #[test]
    fn invalid_mesh_inputs_are_rejected_with_actionable_messages() {
        let (vertices, indices) = ground_quad();
        assert!(build_mesh(&[0.0, 0.0], &indices, &[], "").err().unwrap().contains("3 的倍数"));
        assert!(build_mesh(&vertices, &[], &[], "").err().unwrap().contains("非空"));
        assert!(build_mesh(&vertices, &[0, 1], &[], "").err().unwrap().contains("3 的倍数"));
        assert!(build_mesh(&vertices, &[0, 1, 999_999], &[], "").err().unwrap().contains("越界下标"));
        assert!(build_mesh(&vertices, &indices, &[0, 0], "").err().unwrap().contains("三角形数"));
        assert!(build_mesh(&vertices, &indices, &[], "{not json").err().unwrap().contains("解析失败"));
        assert!(build_mesh(&vertices, &indices, &[], "[1]").err().unwrap().contains("JSON 对象"));
        assert!(build_mesh(&vertices, &indices, &[], r#"{"cell_siez": 1}"#)
            .err()
            .unwrap()
            .contains("未知字段"));
        assert!(build_mesh(&vertices, &indices, &[], r#"{"cell_size": 0}"#)
            .err()
            .unwrap()
            .contains("大于 0"));

        let config = parse_config(r#"{"cell_size": 0.4, "agent_radius": 0.5, "region_min_size": 4}"#).unwrap();
        assert!((config.cell_size - 0.4).abs() < 1e-6);
        assert!((config.agent_radius - 0.5).abs() < 1e-6);
        assert_eq!(config.region_min_size, 4);
        assert!((config.cell_height - 0.2).abs() < 1e-6, "未给的字段保持缺省");
        assert!((parse_config("").unwrap().cell_size - 0.3).abs() < 1e-6);
    }

    #[test]
    fn crowd_walks_agents_towards_their_targets() {
        let (vertices, indices) = ground_quad();
        let mesh = NavMesh::build(&vertices, &indices, &[], r#"{"cell_size": 0.25}"#).unwrap();
        let mut crowd = Crowd::new();
        assert_eq!(crowd.agent_count(), 0);
        assert_eq!(crowd.add_agent(-8.0, 0.0, -8.0, 3.5, 0.5), 0);
        assert_eq!(crowd.add_agent(-8.0, 0.0, 8.0, 3.5, 0.5), 1);
        assert_eq!(crowd.states(), vec![0, 0], "初始 Idle");
        assert!(crowd.set_target(0, 8.0, 0.0, 8.0));
        assert!(crowd.set_target(1, 8.0, 0.0, -8.0));
        assert!(!crowd.set_target(7, 0.0, 0.0, 0.0), "下标无效");
        assert_eq!(crowd.states(), vec![1, 1], "设目标后 Moving");

        let start = crowd.positions();
        for _ in 0..300 {
            crowd.update(&mesh, 1.0 / 60.0);
        }
        let end = crowd.positions();
        assert_eq!(end.len(), 6);
        let moved = |i: usize| {
            ((end[i * 3] - start[i * 3]).powi(2) + (end[i * 3 + 2] - start[i * 3 + 2]).powi(2)).sqrt()
        };
        // 5 s × 3.5 m/s = 17.5 m 的预算；沿对角线走向目标，至少走过一半路程。
        assert!(moved(0) > 8.0 && moved(1) > 8.0, "两个智能体都朝目标走了 {end:?}");
        assert!(end[1].abs() < 1.0 && end[4].abs() < 1.0, "贴着地面 y ≈ 0");
        assert!(end[0] > start[0] && end[2] > start[2], "0 号朝 (+x, +z) 走");
        assert!(end[3] > start[3] && end[5] < start[5], "1 号朝 (+x, −z) 走");

        assert!(crowd.remove_agent(0));
        assert!(!crowd.remove_agent(9));
        assert_eq!(crowd.agent_count(), 1);
    }
}
