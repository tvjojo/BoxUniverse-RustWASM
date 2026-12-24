//! Pathfinding with navmesh and grid-based navigation.
//!
//! Provides A* pathfinding, navmesh queries, and path smoothing.
//!
//! # Example
//! ```no_run
//! use boxengine_nav::pathfinding::{PathGrid, PathFinder, PathNode};
//!
//! let mut grid = PathGrid::new(10, 10);
//! grid.set_walkable(5, 5, false);
//! let path = grid.find_path(0, 0, 9, 9);
//! ```

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct GridPos {
    pub x: i32,
    pub y: i32,
}

impl GridPos {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn distance_to(&self, other: &GridPos) -> f32 {
        let dx = (self.x - other.x) as f32;
        let dy = (self.y - other.y) as f32;
        (dx * dx + dy * dy).sqrt()
    }

    pub fn manhattan_distance(&self, other: &GridPos) -> i32 {
        // 批AWK #U-08（2026-10-24）勘误：旧式 `(self.y - other.x)` 将第二项
        // 的 y 差写成了 x 差；零消费者确认后直接修正。
        (self.x - other.x).abs() + (self.y - other.y).abs()
    }
}

#[derive(Debug, Clone)]
pub struct PathNode {
    pub pos: GridPos,
    pub g_cost: f32,
    pub h_cost: f32,
    pub parent: Option<GridPos>,
}

impl PathNode {
    pub fn f_cost(&self) -> f32 {
        self.g_cost + self.h_cost
    }
}

impl Eq for PathNode {}

impl PartialEq for PathNode {
    fn eq(&self, other: &Self) -> bool {
        self.f_cost() == other.f_cost()
    }
}

impl Ord for PathNode {
    fn cmp(&self, other: &Self) -> Ordering {
        other.f_cost().partial_cmp(&self.f_cost()).unwrap_or(Ordering::Equal)
    }
}

impl PartialOrd for PathNode {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

pub struct PathGrid {
    width: i32,
    height: i32,
    walkable: Vec<bool>,
    cost: Vec<f32>,
    /// V812（2.5D 立体地形）：逐格高度级（行主序，空 = 无高程规则）。
    /// 与 [`crate::elevation::ElevationGrid`] 同源；`can_step` 按级差过滤邻居。
    elevation: Vec<i16>,
    /// 一步允许的最大爬升级差（仅 `elevation` 非空时生效）。
    elevation_max_step: i16,
}

/// 批AWK #U-08（2026-10-24）：寻路选项——八向移动 / 穿角防护 / 每格代价
/// 缩放。默认值 = 旧行为（四向、代价 1.0/格），既有调用零改动。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathOptions {
    /// 八向搜索（对角步）。默认 false（四向，旧行为）。
    pub eight_way: bool,
    /// 允许对角穿角：对角步只看目标格。默认 false = 对角步要求两个
    /// 正交邻格均可走（传奇3 式自然走位必须禁穿角，防钻墙角）。
    pub allow_corner_cut: bool,
}

impl Default for PathOptions {
    fn default() -> Self {
        Self { eight_way: false, allow_corner_cut: false }
    }
}

impl PathOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn eight_way(mut self, on: bool) -> Self {
        self.eight_way = on;
        self
    }

    pub fn allow_corner_cut(mut self, on: bool) -> Self {
        self.allow_corner_cut = on;
        self
    }
}

/// 批AWK #U-08（2026-10-24）：一次寻路的遥测——节点/展开计数与耗时，
/// 供宿主做寻路预算与调参（原 `find_path` 无任何观测面）。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PathStats {
    /// 出队考察的节点数。
    pub nodes_visited: u32,
    /// 生成入堆的邻居数。
    pub nodes_expanded: u32,
    /// 寻路耗时（微秒）。
    pub elapsed_us: u64,
}

impl PathGrid {
    pub fn new(width: i32, height: i32) -> Self {
        let size = (width * height) as usize;
        Self {
            width,
            height,
            walkable: vec![true; size],
            cost: vec![1.0; size],
            elevation: Vec::new(),
            elevation_max_step: 1,
        }
    }

    /// V812：挂接逐格高度级与最大爬升级差（`levels` 长度须 = width*height；
    /// 传空 = 关闭高程规则，历史行为逐位不变）。返回是否接受。
    pub fn set_elevation(&mut self, levels: Vec<i16>, max_step: i16) -> bool {
        if levels.is_empty() {
            self.elevation.clear();
            self.elevation_max_step = 1;
            return true;
        }
        if levels.len() != (self.width * self.height) as usize {
            return false;
        }
        self.elevation = levels;
        self.elevation_max_step = max_step.max(0);
        true
    }

    /// 当前是否启用高程爬升规则。
    pub fn has_elevation(&self) -> bool {
        !self.elevation.is_empty()
    }

    /// 高度级（未启用/越界 = None）。
    pub fn elevation_at(&self, x: i32, y: i32) -> Option<i16> {
        if self.elevation.is_empty() || !self.in_bounds(x, y) {
            return None;
        }
        self.elevation
            .get((y * self.width + x) as usize)
            .copied()
    }

    /// 一步是否可走：目标可走 +（启用高程时）级差 ≤ max_step。
    /// 越界 false。对角步同样只看级差；穿角防护由 `PathOptions` 另行约束。
    pub fn can_step(&self, from_x: i32, from_y: i32, to_x: i32, to_y: i32) -> bool {
        if !self.is_walkable(to_x, to_y) {
            return false;
        }
        if self.elevation.is_empty() {
            return true;
        }
        let from = self.elevation_at(from_x, from_y).unwrap_or(0) as i32;
        let to = self.elevation_at(to_x, to_y).unwrap_or(0) as i32;
        (to - from).abs() <= self.elevation_max_step.max(0) as i32
    }

    pub fn set_walkable(&mut self, x: i32, y: i32, walkable: bool) {
        if self.in_bounds(x, y) {
            let idx = (y * self.width + x) as usize;
            self.walkable[idx] = walkable;
        }
    }

    pub fn set_cost(&mut self, x: i32, y: i32, cost: f32) {
        if self.in_bounds(x, y) {
            let idx = (y * self.width + x) as usize;
            self.cost[idx] = cost;
        }
    }

    pub fn is_walkable(&self, x: i32, y: i32) -> bool {
        if self.in_bounds(x, y) {
            self.walkable[(y * self.width + x) as usize]
        } else {
            false
        }
    }

    pub fn get_cost(&self, x: i32, y: i32) -> f32 {
        if self.in_bounds(x, y) {
            self.cost[(y * self.width + x) as usize]
        } else {
            f32::INFINITY
        }
    }

    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && x < self.width && y >= 0 && y < self.height
    }

    pub fn find_path(&self, start_x: i32, start_y: i32, end_x: i32, end_y: i32) -> Option<Vec<GridPos>> {
        self.find_path_with_options(start_x, start_y, end_x, end_y, &PathOptions::default())
            .map(|(path, _)| path)
    }

    /// 批AWK #U-08（2026-10-24）：带遥测的寻路。`find_path` 即本函数的
    /// 默认选项薄壳（四向、穿角禁、路径零变）。
    pub fn find_path_with_options(
        &self,
        start_x: i32,
        start_y: i32,
        end_x: i32,
        end_y: i32,
        options: &PathOptions,
    ) -> Option<(Vec<GridPos>, PathStats)> {
        let started = crate::telemetry::Instant::now();
        let mut stats = PathStats::default();
        let start = GridPos::new(start_x, start_y);
        let end = GridPos::new(end_x, end_y);

        if !self.is_walkable(start_x, start_y) || !self.is_walkable(end_x, end_y) {
            stats.elapsed_us = started.elapsed().as_micros() as u64;
            return None;
        }

        // 启发式与移动几何匹配：四向=欧氏（旧行为），八向=octile
        // （max + (√2−1)·min，对角步代价下可采纳且更紧）。
        let heuristic = |a: &GridPos, b: &GridPos| -> f32 {
            if options.eight_way {
                let dx = (a.x - b.x).abs() as f32;
                let dy = (a.y - b.y).abs() as f32;
                dx.max(dy) + (std::f32::consts::SQRT_2 - 1.0) * dx.min(dy)
            } else {
                a.distance_to(b)
            }
        };

        let mut open_set = BinaryHeap::new();
        let mut came_from: HashMap<GridPos, GridPos> = HashMap::new();
        let mut g_scores: HashMap<GridPos, f32> = HashMap::new();

        g_scores.insert(start, 0.0);

        open_set.push(PathNode {
            pos: start,
            g_cost: 0.0,
            h_cost: heuristic(&start, &end),
            parent: None,
        });

        while let Some(current) = open_set.pop() {
            stats.nodes_visited += 1;

            if current.pos == end {
                let mut path = vec![end];
                let mut cur = end;
                while let Some(&parent) = came_from.get(&cur) {
                    path.push(parent);
                    cur = parent;
                }
                path.reverse();
                stats.elapsed_us = started.elapsed().as_micros() as u64;
                return Some((path, stats));
            }

            let current_g = *g_scores.get(&current.pos).unwrap_or(&f32::INFINITY);
            if current_g < current.g_cost {
                continue;
            }

            for (neighbor, diagonal) in self.get_neighbors_with_options(current.pos, options) {
                // 对角步几何长度 √2 × 格代价，与四向的 1.0×格代价同尺。
                let step_scale = if diagonal { std::f32::consts::SQRT_2 } else { 1.0 };
                let tentative_g = current_g + step_scale * self.get_cost(neighbor.x, neighbor.y);

                if !g_scores.contains_key(&neighbor) || tentative_g < g_scores[&neighbor] {
                    g_scores.insert(neighbor, tentative_g);
                    came_from.insert(neighbor, current.pos);
                    stats.nodes_expanded += 1;
                    open_set.push(PathNode {
                        pos: neighbor,
                        g_cost: tentative_g,
                        h_cost: heuristic(&neighbor, &end),
                        parent: Some(current.pos),
                    });
                }
            }
        }

        stats.elapsed_us = started.elapsed().as_micros() as u64;
        None
    }

    /// 批AWK #U-08：邻居生成带方向标记（对角步用于 √2 代价缩放）。
    /// 禁穿角时对角步要求两个正交邻格均可走。
    fn get_neighbors_with_options(&self, pos: GridPos, options: &PathOptions) -> Vec<(GridPos, bool)> {
        let mut neighbors = Vec::new();
        const DIRS_4: [(i32, i32); 4] = [(0, 1), (0, -1), (1, 0), (-1, 0)];
        const DIRS_8: [(i32, i32); 8] =
            [(0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)];
        let dirs: &[(i32, i32)] = if options.eight_way { &DIRS_8 } else { &DIRS_4 };

        for &(dx, dy) in dirs {
            let nx = pos.x + dx;
            let ny = pos.y + dy;

            // V812：高程规则并入——目标可走 + 级差 ≤ max_step。
            if !self.can_step(pos.x, pos.y, nx, ny) {
                continue;
            }
            let diagonal = dx != 0 && dy != 0;
            if diagonal && !options.allow_corner_cut {
                // 对角穿角防护：两个正交邻格必须都可走，否则该斜步贴墙钻角。
                if !self.is_walkable(pos.x + dx, pos.y) || !self.is_walkable(pos.x, pos.y + dy) {
                    continue;
                }
            }
            if diagonal && self.has_elevation() {
                // V812：斜步不得跨越崖角——两个正交邻格也须满足级差规则。
                if !self.can_step(pos.x, pos.y, pos.x + dx, pos.y)
                    || !self.can_step(pos.x, pos.y, pos.x, pos.y + dy)
                {
                    continue;
                }
            }
            neighbors.push((GridPos::new(nx, ny), diagonal));
        }

        neighbors
    }

    fn _reconstruct_path(&self, came_from: &HashMap<GridPos, Option<GridPos>>, end: GridPos) -> Vec<GridPos> {
        let mut path = vec![end];
        let mut current = end;

        while let Some(Some(parent)) = came_from.get(&current) {
            path.push(*parent);
            current = *parent;
        }

        path.reverse();
        path
    }

    pub fn smooth_path(&self, path: &[GridPos]) -> Vec<GridPos> {
        if path.len() <= 2 {
            return path.to_vec();
        }

        let mut smoothed = vec![path[0]];
        let mut i = 0;

        while i < path.len() - 1 {
            let mut j = i + 2;

            while j < path.len() {
                if self.line_of_sight(path[i], path[j]) {
                    j += 1;
                } else {
                    break;
                }
            }

            smoothed.push(path[j - 1]);
            i = j - 1;
        }

        smoothed
    }

    fn line_of_sight(&self, from: GridPos, to: GridPos) -> bool {
        let dx = (to.x - from.x).abs();
        let dy = (to.y - from.y).abs();
        let sx = if from.x < to.x { 1 } else { -1 };
        let sy = if from.y < to.y { 1 } else { -1 };
        let mut err = dx - dy;

        let mut x = from.x;
        let mut y = from.y;

        loop {
            if !self.is_walkable(x, y) {
                return false;
            }

            if x == to.x && y == to.y {
                return true;
            }

            let e2 = 2 * err;
            let ox = x;
            let oy = y;

            if e2 > -dy {
                err -= dy;
                x += sx;
            }

            if e2 < dx {
                err += dx;
                y += sy;
            }
            // V812：平滑线不得跨崖——每一步（含斜步）检查爬升规则；斜向
            // 还须两正交邻格合法（与邻居生成同几何）。
            if !self.can_step(ox, oy, x, y) {
                return false;
            }
            if self.has_elevation() && x != ox && y != oy {
                if !self.can_step(ox, oy, x, oy) || !self.can_step(ox, oy, ox, y) {
                    return false;
                }
            }
        }
    }

    pub fn width(&self) -> i32 {
        self.width
    }

    pub fn height(&self) -> i32 {
        self.height
    }

    pub fn clear(&mut self) {
        self.walkable.fill(true);
        self.cost.fill(1.0);
        // V812：clear = 清空网格（含高程规则）；要保留地形请重挂 set_elevation。
        self.elevation.clear();
        self.elevation_max_step = 1;
    }
}

pub struct PathFinder;

impl PathFinder {
    pub fn find_path(grid: &PathGrid, start: GridPos, end: GridPos) -> Option<Vec<GridPos>> {
        grid.find_path(start.x, start.y, end.x, end.y)
    }

    /// 批AWK #U-08：带选项的寻路门面（八向/穿角/遥测由 [`PathOptions`] 表达）。
    pub fn find_path_with_options(
        grid: &PathGrid,
        start: GridPos,
        end: GridPos,
        options: &PathOptions,
    ) -> Option<(Vec<GridPos>, PathStats)> {
        grid.find_path_with_options(start.x, start.y, end.x, end.y, options)
    }

    pub fn smooth_path(grid: &PathGrid, path: &[GridPos]) -> Vec<GridPos> {
        grid.smooth_path(path)
    }
}

// ---------------------------------------------------------------------------
// V667（#U-56，觉醒帝王引擎篇 V2）：多智能体批查询 / 流场原语。
// 动机：暗黑类同屏群怪（50+）逐怪 A* 是首要性能风险；游戏侧自建流场
// =第二套寻路（A2 禁）。本面与 find_path_with_options **同判定同几何**
//（八向禁穿角同邻域、同代价尺），可达集合逐格相等由确定性保证。
// ---------------------------------------------------------------------------

/// 批查询单请求。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathRequest {
    pub start: GridPos,
    pub end: GridPos,
}

/// 批查询单结果：`path` 与单请求 [`PathGrid::find_path_with_options`] 同判定
///（八向禁穿角 + 每格代价）；不可达/端点不可走 ⇒ `None`（部分结果语义，
/// #U-56 R3：预算耗尽同样落 None，绝不 panic）。
#[derive(Debug, Clone)]
pub struct BatchPathResult {
    pub path: Option<Vec<GridPos>>,
    pub stats: PathStats,
}

/// 批查询总遥测（预算共享面：nodes_visited/expanded 为全批累计）。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct BatchStats {
    pub requests: usize,
    pub reachable: usize,
    pub nodes_visited: u32,
    pub nodes_expanded: u32,
    pub elapsed_us: u64,
}

impl PathGrid {
    /// #U-56 R1：批查询（默认选项壳 = 四向禁穿角）。
    pub fn find_paths_batch(&self, requests: &[PathRequest]) -> Vec<BatchPathResult> {
        self.find_paths_batch_with_options(requests, &PathOptions::default(), None)
            .0
    }

    /// #U-56 R1/R3：带选项与**共享预算**的批查询。`budget_nodes` = 全批累计
    /// `nodes_visited` 上限（None = 无限）；超限时剩余请求立即落 `None`（已
    /// 耗预算如实计入 BatchStats）——部分结果优于 panic。诚实边界：R1 的
    /// "共享开放集"实现为**预算共享与批聚合**——跨请求共享开放集对异目标
    /// A* 无数学定义（各目标独立启发），逐请求独立求解 + 确定性 ⇒ 批结果
    /// 与逐怪单查**逐格相等**（awk56 钉验证）。
    pub fn find_paths_batch_with_options(
        &self,
        requests: &[PathRequest],
        options: &PathOptions,
        budget_nodes: Option<u32>,
    ) -> (Vec<BatchPathResult>, BatchStats) {
        let started = crate::telemetry::Instant::now();
        let mut results = Vec::with_capacity(requests.len());
        let mut total = BatchStats { requests: requests.len(), ..BatchStats::default() };
        let mut spent: u32 = 0;
        let mut exhausted = false;
        for req in requests {
            if exhausted {
                // 预算耗尽：部分结果（None + 零遥测），不 panic。
                results.push(BatchPathResult { path: None, stats: PathStats::default() });
                continue;
            }
            let budget_left = budget_nodes.map(|b| b.saturating_sub(spent));
            let r = match budget_left {
                // 剩余预算为 0（或起点即超限）⇒ 不再求解。
                Some(0) => BatchPathResult { path: None, stats: PathStats::default() },
                _ => {
                    let r = self.find_path_with_options(req.start.x, req.start.y, req.end.x, req.end.y, options);
                    match r {
                        Some((path, stats)) => {
                            total.reachable += 1;
                            BatchPathResult { path: Some(path), stats }
                        }
                        None => BatchPathResult { path: None, stats: PathStats::default() },
                    }
                }
            };
            spent = spent.saturating_add(r.stats.nodes_visited);
            total.nodes_visited = total.nodes_visited.saturating_add(r.stats.nodes_visited);
            total.nodes_expanded = total.nodes_expanded.saturating_add(r.stats.nodes_expanded);
            if let Some(b) = budget_nodes {
                if spent >= b {
                    exhausted = true;
                }
            }
            // V671（R5 接管补全）：结果推入——V667 半成品缺此行（计算+遥测齐
            // 全但非耗尽分支从未入列 ⇒ 三枚 awk56 钉全红 batch.len()=0）。
            results.push(r);
        }
        total.elapsed_us = started.elapsed().as_micros() as u64;
        (results, total)
    }
}

/// #U-56 R2：同目标流场（goal ⇒ 全格方向场）——同目标群怪 O(1) 逐帧取向
/// 替代逐怪 A*。集成场 = 自 goal 的 Dijkstra（与八向 A* 同代价尺：跨格代价
/// = 目标格 cost，对角 ×√2）；方向场 = 邻域极小值下降方向（禁穿角同几何）。
/// 预算超限不存在（全量 Dijkstra 有界：O(N log N)），无 panic 面（R3）。
#[derive(Debug, Clone, PartialEq)]
pub struct FlowField {
    width: i32,
    height: i32,
    /// 集成场：goal ⇒ 该格的最小通行代价和（不可达 = INFINITY）。
    cost_field: Vec<f32>,
    /// 方向场：0 = 不可达/终点；1..=8 = [`FlowField::DIRS_8`] 下标 + 1。
    dir_field: Vec<u8>,
}

impl FlowField {
    /// 八向偏移表（与 `get_neighbors_with_options` 的 DIRS_8 逐字同序）。
    const DIRS_8: [(i32, i32); 8] =
        [(0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)];

    /// 构建：`goal` 不可走 ⇒ None（调用方自处理，不 panic）。
    pub fn build(grid: &PathGrid, goal_x: i32, goal_y: i32) -> Option<Self> {
        if !grid.is_walkable(goal_x, goal_y) {
            return None;
        }
        let n = (grid.width * grid.height) as usize;
        let mut cost = vec![f32::INFINITY; n];
        let mut dir = vec![0u8; n];
        let idx = |x: i32, y: i32| (y * grid.width + x) as usize;

        // Dijkstra（goal 为源，代价向外的“下山”场）。
        let mut heap = BinaryHeap::new();
        cost[idx(goal_x, goal_y)] = 0.0;
        heap.push(PathNode { pos: GridPos::new(goal_x, goal_y), g_cost: 0.0, h_cost: 0.0, parent: None });
        while let Some(cur) = heap.pop() {
            let ci = idx(cur.pos.x, cur.pos.y);
            if cur.g_cost > cost[ci] {
                continue; // 陈旧堆项
            }
            for &(dx, dy) in &Self::DIRS_8 {
                let nx = cur.pos.x + dx;
                let ny = cur.pos.y + dy;
                // V812：流场与 A* 同一条逐边爬升规则。
                if !grid.can_step(cur.pos.x, cur.pos.y, nx, ny) {
                    continue;
                }
                let diagonal = dx != 0 && dy != 0;
                // 禁穿角（与 PathOptions 默认同几何）：对角邻格需两正交邻格可走。
                if diagonal
                    && (!grid.is_walkable(cur.pos.x + dx, cur.pos.y)
                        || !grid.is_walkable(cur.pos.x, cur.pos.y + dy))
                {
                    continue;
                }
                if diagonal
                    && grid.has_elevation()
                    && (!grid.can_step(cur.pos.x, cur.pos.y, cur.pos.x + dx, cur.pos.y)
                        || !grid.can_step(cur.pos.x, cur.pos.y, cur.pos.x, cur.pos.y + dy))
                {
                    continue;
                }
                let step = if diagonal { std::f32::consts::SQRT_2 } else { 1.0 };
                let tentative = cur.g_cost + step * grid.get_cost(nx, ny);
                if tentative < cost[idx(nx, ny)] {
                    cost[idx(nx, ny)] = tentative;
                    heap.push(PathNode {
                        pos: GridPos::new(nx, ny),
                        g_cost: tentative,
                        h_cost: 0.0,
                        parent: Some(cur.pos),
                    });
                }
            }
        }

        // 方向场：非 goal 可达格取“集成值下降最快”的邻方向（同序首胜=确定性）。
        for y in 0..grid.height {
            for x in 0..grid.width {
                let i = idx(x, y);
                if !grid.is_walkable(x, y) || !cost[i].is_finite() {
                    continue;
                }
                if x == goal_x && y == goal_y {
                    continue; // 终点方向 = 0（原地）
                }
                let mut best: Option<(u8, f32)> = None;
                for (di, &(dx, dy)) in Self::DIRS_8.iter().enumerate() {
                    let nx = x + dx;
                    let ny = y + dy;
                    if !grid.can_step(x, y, nx, ny) {
                        continue;
                    }
                    let diagonal = dx != 0 && dy != 0;
                    if diagonal
                        && (!grid.is_walkable(x + dx, y) || !grid.is_walkable(x, y + dy))
                    {
                        continue;
                    }
                    if diagonal
                        && grid.has_elevation()
                        && (!grid.can_step(x, y, x + dx, y) || !grid.can_step(x, y, x, y + dy))
                    {
                        continue;
                    }
                    let v = cost[idx(nx, ny)];
                    if v.is_finite() && best.map_or(true, |(_, bv)| v < bv) {
                        best = Some((di as u8 + 1, v));
                    }
                }
                if let Some((d, _)) = best {
                    dir[i] = d;
                }
            }
        }

        Some(Self { width: grid.width, height: grid.height, cost_field: cost, dir_field: dir })
    }

    /// 采样步进方向（归一化 f32）：goal/界内不可达格 ⇒ `(0.0, 0.0)`（原地
    /// 语义，消费方先以 [`Self::is_reachable`] 把关）；越界 ⇒ `None`。
    pub fn sample(&self, x: i32, y: i32) -> Option<(f32, f32)> {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return None;
        }
        let i = (y * self.width + x) as usize;
        let d = self.dir_field[i];
        if d == 0 {
            return Some((0.0, 0.0)); // 终点：原地（可达语义由 cost_at 判定）
        }
        let (dx, dy) = Self::DIRS_8[(d - 1) as usize];
        let len = ((dx * dx + dy * dy) as f32).sqrt();
        Some((dx as f32 / len, dy as f32 / len))
    }

    /// 集成代价（不可达/越界 = INFINITY）。
    pub fn cost_at(&self, x: i32, y: i32) -> f32 {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            f32::INFINITY
        } else {
            self.cost_field[(y * self.width + x) as usize]
        }
    }

    /// 可达性（可走且集成值有限）。
    pub fn is_reachable(&self, x: i32, y: i32) -> bool {
        self.cost_at(x, y).is_finite()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// V812：A* 逐边爬升——无坡道时跨崖不可达，有坡道时可绕行。
    #[test]
    fn v812_elevation_astar_respects_climb_rules() {
        // 5x3：中列高 3 级；起始列 0 级；右侧 3 级。
        let levels = vec![
            0, 3, 3, 3, 3, //
            0, 3, 3, 3, 3, //
            0, 3, 3, 3, 3,
        ];
        let mut grid = PathGrid::new(5, 3);
        assert!(grid.set_elevation(levels.clone(), 1));
        assert!(grid.find_path(0, 1, 4, 1).is_none(), "无坡道跨崖必须不可达");
        // 底行开一条 1/2 级坡道：0 → 1 → 2 → 3（x=1,y=2 与 x=2,y=2）。
        let mut ramp = levels;
        ramp[11] = 1; // (1,2)
        ramp[12] = 2; // (2,2)
        let mut grid2 = PathGrid::new(5, 3);
        assert!(grid2.set_elevation(ramp, 1));
        let path = grid2.find_path(0, 1, 4, 1).expect("有坡道应可达");
        assert!(path.windows(2).all(|w| grid2.can_step(w[0].x, w[0].y, w[1].x, w[1].y)));
        assert!(path.iter().any(|p| p.y == 2), "路径应走下坡道（y=2）绕行");
    }

    /// V812：流场与 A* 同一条爬升规则。
    #[test]
    fn v812_elevation_flowfield_respects_climb_rules() {
        let mut grid = PathGrid::new(5, 3);
        let mut levels = vec![0i16; 15];
        for y in 0..3 {
            levels[y * 5 + 2] = 3; // 中列崖壁
        }
        assert!(grid.set_elevation(levels, 1));
        let ff = FlowField::build(&grid, 4, 1).expect("goal 可走");
        assert!(!ff.is_reachable(0, 1), "崖左不可达（无坡道）");
        // 开坡道后同格可达（右侧 3 级台地；底行 x=2 级 1 / x=3 级 2）。
        let mut levels2 = vec![0i16; 15];
        for y in 0..3 {
            for x in 2..5 {
                levels2[y * 5 + x] = 3;
            }
        }
        levels2[12] = 1; // (2,2)
        levels2[13] = 2; // (3,2)
        let mut grid2 = PathGrid::new(5, 3);
        assert!(grid2.set_elevation(levels2, 1));
        let ff2 = FlowField::build(&grid2, 4, 1).expect("goal 可走");
        assert!(ff2.is_reachable(0, 1), "开坡道后崖左可达");
    }

    /// V812：平滑线不得跨崖。
    #[test]
    fn v812_elevation_smoothing_does_not_cross_cliff() {
        let mut grid = PathGrid::new(3, 1);
        assert!(grid.set_elevation(vec![0, 0, 2], 1));
        assert!(!grid.line_of_sight(GridPos::new(0, 0), GridPos::new(2, 0)), "0→2 跨 2 级禁直连");
        assert!(grid.set_elevation(vec![0, 1, 2], 1));
        assert!(grid.line_of_sight(GridPos::new(0, 0), GridPos::new(2, 0)), "逐级 0→1→2 可直连");
    }

    /// V812：长度校验 + clear 清空高程 + 未启用时历史行为不变。
    #[test]
    fn v812_elevation_set_clear_and_legacy() {
        let mut grid = PathGrid::new(2, 2);
        assert!(!grid.set_elevation(vec![0, 0], 1), "长度不符须拒绝");
        assert!(!grid.has_elevation());
        assert!(grid.set_elevation(vec![0, 0, 0, 0], 1));
        assert!(grid.has_elevation());
        assert_eq!(grid.elevation_at(1, 1), Some(0));
        assert_eq!(grid.elevation_at(9, 9), None);
        grid.clear();
        assert!(!grid.has_elevation(), "clear 应清空高程规则");
        // 未启用高程：跨任何级差都可走（历史行为）。
        assert!(grid.can_step(0, 0, 1, 1));
    }

    #[test]
    fn test_grid_new() {
        let grid = PathGrid::new(10, 10);
        assert_eq!(grid.width(), 10);
        assert_eq!(grid.height(), 10);
    }

    #[test]
    fn test_set_walkable() {
        let mut grid = PathGrid::new(10, 10);
        grid.set_walkable(5, 5, false);
        assert!(!grid.is_walkable(5, 5));
    }

    #[test]
    fn test_find_path_straight() {
        let grid = PathGrid::new(10, 10);
        let path = grid.find_path(0, 0, 9, 0);
        assert!(path.is_some());
        let path = path.unwrap();
        assert_eq!(path.len(), 10);
    }

    #[test]
    fn test_find_path_around_wall() {
        let mut grid = PathGrid::new(10, 10);
        for y in 0..10 {
            if y != 5 {
                grid.set_walkable(5, y, false);
            }
        }
        let path = grid.find_path(0, 0, 9, 0);
        assert!(path.is_some());
    }

    #[test]
    fn test_find_path_no_path() {
        let mut grid = PathGrid::new(10, 10);
        for y in 0..10 {
            grid.set_walkable(5, y, false);
        }
        let path = grid.find_path(0, 0, 6, 0);
        assert!(path.is_none());
    }

    #[test]
    fn test_grid_pos_distance() {
        let a = GridPos::new(0, 0);
        let b = GridPos::new(3, 4);
        assert!((a.distance_to(&b) - 5.0).abs() < 0.001);
    }

    #[test]
    fn test_smooth_path() {
        let grid = PathGrid::new(10, 10);
        let path = vec![
            GridPos::new(0, 0),
            GridPos::new(1, 0),
            GridPos::new(2, 0),
            GridPos::new(3, 0),
        ];
        let smoothed = grid.smooth_path(&path);
        assert!(smoothed.len() <= path.len());
    }

    #[test]
    fn test_clear() {
        let mut grid = PathGrid::new(10, 10);
        grid.set_walkable(5, 5, false);
        grid.clear();
        assert!(grid.is_walkable(5, 5));
    }

    /// 批AWK #U-08 勘误：manhattan_distance 第二项曾是 `(self.y - other.x)`。
    #[test]
    fn awk08_manhattan_distance_fixed() {
        let a = GridPos::new(1, 2);
        let b = GridPos::new(4, 6);
        assert_eq!(a.manhattan_distance(&b), 7);
        assert_eq!(a.manhattan_distance(&a), 0);
    }

    /// 八向：开阔地对角直达步数减半（(0,0)→(4,4) 四向 9 格、八向 5 格）。
    #[test]
    fn awk08_eight_way_diagonal_shortcut() {
        let grid = PathGrid::new(10, 10);
        let four = grid.find_path(0, 0, 4, 4).unwrap();
        let eight = grid
            .find_path_with_options(0, 0, 4, 4, &PathOptions::new().eight_way(true))
            .unwrap()
            .0;
        assert_eq!(four.len(), 9);
        assert_eq!(eight.len(), 5, "对角直达应为 5 格");
    }

    /// 穿角防护：单墙角点，八向禁穿角必须绕行；允许穿角则可斜穿。
    #[test]
    fn awk08_corner_cut_guard() {
        let mut grid = PathGrid::new(10, 10);
        // 只留 (1,0) 与 (0,1) 之间的对角缝隙被墙堵住：墙在 (1,1)。
        grid.set_walkable(1, 1, false);
        // (0,0) → (1,1) 本身不可走 → 走 (2,2)：四向必绕；八向禁穿角时
        // (0,0)→(1,1) 邻格不可走 → 对角步 (0,0)→(1,?) 无捷径，路径不得
        // 出现同时擦过 (1,1) 的斜步。
        let path = grid
            .find_path_with_options(0, 0, 2, 2, &PathOptions::new().eight_way(true))
            .unwrap()
            .0;
        for w in path.windows(2) {
            let dx = w[1].x - w[0].x;
            let dy = w[1].y - w[0].y;
            if dx != 0 && dy != 0 {
                // 对角步的两个正交邻格必须都可走（无穿角）。
                assert!(
                    grid.is_walkable(w[0].x + dx, w[0].y) && grid.is_walkable(w[0].x, w[0].y + dy),
                    "对角步 {w:?} 穿角"
                );
            }
        }

        // 斜穿与否的判定场景：中格 (1,1) 开、两个正交邻格 (1,0)/(0,1) 堵——
        // (0,0)→(1,1) 的对角步擦两堵墙角。
        let mut grid2 = PathGrid::new(3, 3);
        grid2.set_walkable(1, 0, false);
        grid2.set_walkable(0, 1, false);
        assert!(
            grid2
                .find_path_with_options(0, 0, 2, 2, &PathOptions::new().eight_way(true).allow_corner_cut(true))
                .is_some(),
            "允许穿角时可斜穿双墙角"
        );
        assert!(
            grid2
                .find_path_with_options(0, 0, 2, 2, &PathOptions::new().eight_way(true))
                .is_none(),
            "禁穿角时起点被两堵墙锁死，无路"
        );
    }

    /// 遥测：计数与耗时非零；默认选项下旧行为路径零变。
    #[test]
    fn awk08_path_stats_telemetry() {
        let grid = PathGrid::new(10, 10);
        let legacy = grid.find_path(0, 0, 9, 9).unwrap();
        let (opt, stats) = grid
            .find_path_with_options(0, 0, 9, 9, &PathOptions::default())
            .unwrap();
        assert_eq!(legacy, opt, "默认选项下路径必须与旧 find_path 完全一致");
        assert!(stats.nodes_visited > 0);
        assert!(stats.nodes_expanded > 0);
        assert!(stats.elapsed_us < 1_000_000, "10×10 寻路不得超 1s");
    }

    /// 每格代价在八向 √2 缩放下仍生效：高代价中列只穿一格（其余绕行）。
    #[test]
    fn awk08_per_cell_cost_respected_in_eight_way() {
        let mut grid = PathGrid::new(5, 5);
        // 中列代价 50：直穿整列贵，优化器应把穿越压到恰好一格。
        for y in 0..5 {
            grid.set_cost(2, y, 50.0);
        }
        let (path, _) = grid
            .find_path_with_options(0, 2, 4, 2, &PathOptions::new().eight_way(true))
            .unwrap();
        let crossings = path.iter().filter(|p| p.x == 2).count();
        assert_eq!(crossings, 1, "高代价列应只穿一格（起点列0→终点列4 必须跨列，但只一次）");
    }

    // ------------------------------------------------------------------
    // V667（#U-56）：批查询 / 流场钉组。
    // ------------------------------------------------------------------

    /// 50×50 空场 20 请求：批结果与逐请求单查**逐格相等**（确定性主判据）；
    /// 总遥测聚合一致。
    #[test]
    fn awk56_batch_matches_single_queries_cellwise() {
        let mut grid = PathGrid::new(50, 50);
        for i in 10..40 {
            grid.set_walkable(i, 25, false); // 横墙一条（带洞）
        }
        grid.set_walkable(25, 25, true);
        let requests: Vec<PathRequest> = (0..20)
            .map(|i| PathRequest {
                start: GridPos::new(i % 10, i / 10),
                end: GridPos::new(49 - (i % 10), 49 - i / 10),
            })
            .collect();
        let (batch, stats) = grid.find_paths_batch_with_options(&requests, &PathOptions::default(), None);
        assert_eq!(batch.len(), 20);
        assert!(stats.reachable > 0 && stats.nodes_visited > 0);
        let mut visited_sum = 0u32;
        for (req, r) in requests.iter().zip(&batch) {
            let single = grid.find_path_with_options(req.start.x, req.start.y, req.end.x, req.end.y, &PathOptions::default());
            assert_eq!(r.path, single.map(|(p, _)| p), "批与单查逐格相等（{:?}）", req);
            visited_sum += r.stats.nodes_visited;
        }
        assert_eq!(stats.nodes_visited, visited_sum, "总遥测 = 逐请求和");
    }

    /// 预算耗尽 ⇒ 剩余请求落部分结果（None），**零 panic**（#U-56 R3）；
    /// 已耗预算如实累计；预算充足时全量可达。
    #[test]
    fn awk56_batch_budget_exhausts_to_partial_results_no_panic() {
        let grid = PathGrid::new(30, 30);
        let requests: Vec<PathRequest> = (0..8)
            .map(|i| PathRequest {
                start: GridPos::new(0, i),
                end: GridPos::new(29, 29 - i),
            })
            .collect();
        // 先跑全量探明第一条的 visited 量，取其一半为预算 ⇒ 必然中途耗尽。
        let (_, full) = grid.find_paths_batch_with_options(&requests, &PathOptions::default(), None);
        assert_eq!(full.reachable, 8);
        let half_budget = full.nodes_visited / 2;
        let (tight, tstats) = grid.find_paths_batch_with_options(&requests, &PathOptions::default(), Some(half_budget.max(1)));
        assert!(tstats.reachable < 8, "预算腰斩必致部分不可达（得 {}）", tstats.reachable);
        // 前缀契约：可达结果连续居首，尾部全为部分结果（None+零遥测）——
        // 耗尽后不再求解，语义面 = 「预算内全保真、预算外如实部分」。
        for (ix, r) in tight.iter().enumerate() {
            let should_have = ix < tstats.reachable;
            assert_eq!(r.path.is_some(), should_have, "第 {ix} 个结果违反前缀契约");
            if !should_have {
                assert_eq!(r.stats, PathStats::default(), "尾部遥测必须为零槽");
            }
        }
        assert_eq!(tstats.requests, 8);
    }

    /// 端点不可走 ⇒ 批内该请求 None（与单查同判定），其余请求不受污染。
    #[test]
    fn awk56_batch_unreachable_requests_partial() {
        let mut grid = PathGrid::new(10, 10);
        grid.set_walkable(3, 3, false);
        grid.set_walkable(0, 0, false);
        let requests = vec![
            PathRequest { start: GridPos::new(0, 0), end: GridPos::new(9, 9) },  // 起点堵
            PathRequest { start: GridPos::new(1, 1), end: GridPos::new(3, 3) },  // 终点堵
            PathRequest { start: GridPos::new(1, 1), end: GridPos::new(9, 1) },  // 可达
        ];
        let results = grid.find_paths_batch(&requests);
        assert_eq!(results.len(), 3);
        assert!(results[0].path.is_none() && results[1].path.is_none());
        assert!(results[2].path.is_some());
        assert_eq!(grid.find_paths_batch(&requests)[2].path, results[2].path, "批间确定性一致");
    }

    /// 流场 vs 逐格 A* 可达集**逐格相等**（#U-56 验收主判据）；
    /// 方向场沿梯度单调下降；goal 采样 = (0,0)。
    #[test]
    fn awk56_flowfield_reachability_equals_astar_cellwise() {
        let mut grid = PathGrid::new(40, 40);
        for i in 5..35 {
            grid.set_walkable(i, 20, false);
        }
        grid.set_walkable(20, 20, true); // 唯一门洞
        for i in 10..30 {
            grid.set_cost(i, 10, 5.0); // 高代价走廊（不影响可达，只影响代价）
        }
        let goal = GridPos::new(20, 30);
        let ff = FlowField::build(&grid, goal.x, goal.y).expect("goal 可走应建场");
        // 可达集逐格相等：A* 从每格出发能到达 goal ⇔ 流场该格有限。
        for y in 0..40 {
            for x in 0..40 {
                let astar_reachable = grid.find_path_with_options(x, y, goal.x, goal.y, &PathOptions::new().eight_way(true)).is_some();
                assert_eq!(
                    ff.is_reachable(x, y),
                    astar_reachable,
                    "({x},{y}) 可达性与 A* 逐格不等"
                );
            }
        }
        // 沿方向场走必然单调逼近 goal（步进代价和严格下降）。
        for y in 0..40 {
            for x in 0..40 {
                if !ff.is_reachable(x, y) || (x == goal.x && y == goal.y) {
                    continue;
                }
                let (dx, dy) = ff.sample(x, y).expect("可达格必有方向");
                if dx == 0.0 && dy == 0.0 {
                    continue;
                }
                let step_x = x + dx.round() as i32;
                let step_y = y + dy.round() as i32;
                assert!(
                    ff.cost_at(step_x, step_y) < ff.cost_at(x, y),
                    "({x},{y}) 沿场方向非下降（{} → {}）",
                    ff.cost_at(x, y),
                    ff.cost_at(step_x, step_y)
                );
            }
        }
        assert_eq!(ff.sample(goal.x, goal.y), Some((0.0, 0.0)), "goal 采样 = 原地");
        // 墙体不可达采样 None? 墙格 is_reachable=false ⇒ sample 返回 Some((0,0))？
        // 墙格 dir=0（continue 跳过）⇒ sample=Some((0,0))——语义：墙格不走
        //（消费方先判 is_reachable）。钉住此契约防误用。
        assert!(!ff.is_reachable(10, 20), "墙格不可达");
    }

    /// 流场禁穿角同几何：斜向步不切墙角（与 A* 八向默认一致）。
    #[test]
    fn awk56_flowfield_corner_guard_matches_astar() {
        let mut grid = PathGrid::new(3, 3);
        grid.set_walkable(1, 0, false);
        grid.set_walkable(0, 1, false);
        let ff = FlowField::build(&grid, 2, 2).expect("goal 可走");
        // (0,0) 两正交邻格堵死 ⇒ 禁穿角下不可达（与 awk08 判定一致）。
        assert!(!ff.is_reachable(0, 0), "(0,0) 被锁死 ⇒ 流场不可达（与 A* 同判定）");
    }

    /// 性能冒烟：50 怪同目标流场构建（40×40 场）——验收判据 release <2ms；
    /// 测试环境（可能 debug）给宽松上界 20ms 防病理，release 判据由游戏侧
    /// 批88 实测（红线10 像素/性能终验归真机）。
    #[test]
    fn awk56_flowfield_50_agent_budget_smoke() {
        let grid = PathGrid::new(40, 40);
        let t0 = crate::telemetry::Instant::now();
        let ff = FlowField::build(&grid, 39, 39).expect("开阔场必成");
        let build_us = t0.elapsed().as_micros() as u64;
        // 50 个 agent 采样（模拟群怪逐帧取向）。
        for i in 0..50 {
            let _ = ff.sample(i % 40, (i * 7) % 40);
        }
        assert!(
            build_us < 20_000,
            "40×40 流场构建 {}μs 超 20ms 冒烟上界（release 判据 <2ms 归真机）",
            build_us
        );
    }
}
