//! V708（REQ-IMAGE2WORLD UNI-15 Phase 3 前置）：大地图分瓦片 NavMesh。
//!
//! untiled [`NavMeshBuilder`] 受 `NavPolygon::vertices` u16 索引帽约束
//!（约 65k 顶点——300×300m @0.5m 格网即饱和）。本模块把世界按瓦片
//! （默认 64m）切分后逐瓦片独立烘焙，瓦片边界以接缝带内可行走顶点
//! 邻近配对自动发现**门户（portal）**；跨瓦片寻路 = 瓦片邻接图 Dijkstra
//! 选路 + 逐瓦片 [`Pathfinder::find_path`] 漏斗拼接。
//!
//! 与真实 Recast 的关键同构（V708 实测教训）：每瓦片用**扩核三角形集**
//! （核矩形外扩 `pad = 4×cell`）烘焙——跨界几何两侧都栅格化，接缝两侧
//! 必然都存在可行走顶点；若按质心单侧归属，边界格只被一侧覆盖，近半
//! 邻居对无门户、瓦片图碎片化（实测 portals 36/60 且不连通）。
//!
//! 语义约定：
//! - 门户 = 接缝（核边界中点）±1.5×cell 带内、两侧可行走顶点按沿边坐标
//!   贪心配对（容差 = cell_size）的中点（Y 取两侧较小值，保守贴合）；
//! - 任一瓦片段 `partial` ⇒ 整体 `partial=true`（诚实语义，与单瓦片一致）；
//! - 同输入同结果（瓦片序 = 行主序，门户点按坐标升序）。

use std::collections::BTreeMap;

use glam::Vec3;

use crate::navmesh::{
    project_point_to_navmesh, AreaType, CompactNavMesh, NavMeshBuilder, NavMeshConfig,
    PathQueryConfig, PathResult, Pathfinder,
};

/// 分瓦片构建参数。
#[derive(Debug, Clone)]
pub struct TiledNavMeshConfig {
    /// 单瓦片**核**世界边长（米）。默认 64m——0.5m 格网下单瓦片顶点 ≤ ~17k，
    /// 远低于 u16 帽（`NavPolygon` 索引约束）。
    pub tile_size: f32,
}

impl Default for TiledNavMeshConfig {
    fn default() -> Self {
        Self { tile_size: 64.0 }
    }
}

/// 分瓦片烘焙统计（诚实容量面）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TiledNavMeshStats {
    pub tiles_total: u32,
    pub tiles_walkable: u32,
    /// 因顶点饱和被诚实跳过/截断的瓦片数（>0 表示对应区域寻路覆盖不完整）。
    pub tiles_overflow_skipped: u32,
    pub polygons_total: u32,
    pub vertices_total: u32,
    pub portals_total: u32,
}

/// 分瓦片 NavMesh（跨瓦片寻路面）。
///
/// 注：相邻瓦片各含 `pad` 宽的重叠边带（Recast 同构）——同一几何可能在
/// 两个瓦片中各有一份网格，`project_point`/寻路按最近面解析，语义一致。
#[derive(Debug, Clone, Default)]
pub struct TiledNavMesh {
    /// 瓦片网格原点（世界 XZ 最小角，对齐 tile_size 整数倍）。
    pub origin: [f32; 2],
    pub tile_size: f32,
    pub tiles_x: u32,
    pub tiles_z: u32,
    /// 行主序（z * tiles_x + x）。`None` = 该瓦片无可行走区域。
    pub tiles: Vec<Option<CompactNavMesh>>,
    /// 门户表：键 = (tile_a, tile_b)（恒 a<b，行主序索引），值 = 门户点（按坐标升序）。
    portals: BTreeMap<(usize, usize), Vec<[f32; 3]>>,
    stats: TiledNavMeshStats,
}

/// 收集瓦片网格在 `axis`(0=x,1=z) 方向、以 `seam` 为中心 ±`band` 带内的可行走顶点
/// （返回沿边坐标排序表：[(along, pos)]，确定性升序）。
fn walkable_seam_verts_sorted(
    mesh: &CompactNavMesh,
    axis: u8,
    seam: f32,
    band: f32,
) -> Vec<(f32, Vec3)> {
    let mut out: Vec<(f32, Vec3)> = Vec::new();
    for poly in &mesh.polygons {
        if poly.area_type == AreaType::Blocked {
            continue;
        }
        for k in 0..poly.vertex_count as usize {
            let v = mesh.vertices[poly.vertices[k] as usize];
            let coord = if axis == 0 { v.x } else { v.z };
            if (coord - seam).abs() <= band {
                let along = if axis == 0 { v.z } else { v.x };
                out.push((along, v));
            }
        }
    }
    out.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    out
}

/// 发现相邻瓦片对在接缝 `seam` 处的门户点（axis=0: x 向邻接；axis=1: z 向邻接）。
///
/// 两侧各自收集接缝带内可行走顶点，按沿边坐标排序后双指针贪心配对
///（容差 = cell_size——边界可行走顶点最小间距 ≥ cell_size，不会错配）；
/// 门户点 = 配对中点 XZ + 保守低 Y。障碍/墙体区域单侧无顶点 ⇒ 自然无门户。
fn discover_portal(
    seam: f32,
    cell_size: f32,
    ma: Option<&CompactNavMesh>,
    mb: Option<&CompactNavMesh>,
    axis: u8,
    key: (usize, usize),
    portals: &mut BTreeMap<(usize, usize), Vec<[f32; 3]>>,
) {
    let (Some(ma), Some(mb)) = (ma, mb) else {
        return;
    };
    let band = cell_size * 1.5;
    let va = walkable_seam_verts_sorted(ma, axis, seam, band);
    let vb = walkable_seam_verts_sorted(mb, axis, seam, band);
    if va.is_empty() || vb.is_empty() {
        return;
    }
    let tol = cell_size.max(0.2);
    let mut shared: Vec<[f32; 3]> = Vec::new();
    let mut j = 0usize;
    for &(along_a, pa) in &va {
        while j < vb.len() && vb[j].0 < along_a - tol {
            j += 1;
        }
        let mut best: Option<(usize, f32)> = None;
        let mut k = j;
        while k < vb.len() && vb[k].0 <= along_a + tol {
            let d = (vb[k].0 - along_a).abs();
            if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((k, d));
            }
            k += 1;
        }
        if let Some((bi, _)) = best {
            let pb = vb[bi].1;
            shared.push([
                (pa.x + pb.x) * 0.5,
                pa.y.min(pb.y),
                (pa.z + pb.z) * 0.5,
            ]);
        }
    }
    shared.sort_by(|p, q| p.partial_cmp(q).unwrap());
    shared.dedup();
    if !shared.is_empty() && key.0 < key.1 {
        portals.insert(key, shared);
    }
}

impl TiledNavMesh {
    /// 瓦片行主序索引（世界坐标 → 瓦片；越界钳制到边缘瓦片）。
    pub fn tile_index_at(&self, x: f32, z: f32) -> Option<usize> {
        if self.tiles_x == 0 || self.tiles_z == 0 || self.tile_size <= 0.0 {
            return None;
        }
        let tx = (((x - self.origin[0]) / self.tile_size).floor() as i32)
            .clamp(0, self.tiles_x as i32 - 1);
        let tz = (((z - self.origin[1]) / self.tile_size).floor() as i32)
            .clamp(0, self.tiles_z as i32 - 1);
        Some((tz as usize) * self.tiles_x as usize + tx as usize)
    }

    /// 门户表只读访问。
    pub fn portals(&self) -> &BTreeMap<(usize, usize), Vec<[f32; 3]>> {
        &self.portals
    }

    /// 统计快照。
    pub fn stats(&self) -> &TiledNavMeshStats {
        &self.stats
    }

    fn tile_center(&self, idx: usize) -> Vec3 {
        let tx = (idx % self.tiles_x as usize) as f32;
        let tz = (idx / self.tiles_x as usize) as f32;
        Vec3::new(
            self.origin[0] + (tx + 0.5) * self.tile_size,
            0.0,
            self.origin[1] + (tz + 0.5) * self.tile_size,
        )
    }

    /// 把世界点投影到所在瓦片的最近可行走点；本瓦片无结果时按确定性顺序
    /// 探测相邻 8 瓦片。返回 (瓦片索引, 投影点)。
    pub fn project_point(&self, point: Vec3) -> Option<(usize, Vec3)> {
        let home = self.tile_index_at(point.x, point.z)?;
        let mut candidates: Vec<(usize, Vec3)> = Vec::new();
        if let Some(mesh) = self.tiles[home].as_ref() {
            if let Some(p) = project_point_to_navmesh(mesh, point) {
                candidates.push((home, p));
            }
        }
        let hx = home % self.tiles_x as usize;
        let hz = home / self.tiles_x as usize;
        let mut neighbors: Vec<usize> = Vec::new();
        for dz in -1i32..=1 {
            for dx in -1i32..=1 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let nx = hx as i32 + dx;
                let nz = hz as i32 + dz;
                if nx < 0 || nz < 0 || nx >= self.tiles_x as i32 || nz >= self.tiles_z as i32 {
                    continue;
                }
                neighbors.push((nz as usize) * self.tiles_x as usize + nx as usize);
            }
        }
        neighbors.sort();
        for t in neighbors {
            if let Some(mesh) = self.tiles[t].as_ref() {
                if let Some(p) = project_point_to_navmesh(mesh, point) {
                    candidates.push((t, p));
                }
            }
        }
        candidates.sort_by(|a, b| {
            let da = (a.1 - point).length_squared();
            let db = (b.1 - point).length_squared();
            da.partial_cmp(&db).unwrap().then(a.0.cmp(&b.0))
        });
        candidates.into_iter().next()
    }

    /// 单瓦片段寻路。
    fn leg(&self, tile: usize, from: Vec3, to: Vec3, config: &PathQueryConfig) -> PathResult {
        let Some(mesh) = self.tiles[tile].as_ref() else {
            return PathResult { points: Vec::new(), polygons: Vec::new(), length: 0.0, partial: true };
        };
        Pathfinder::find_path(mesh, from, to, config)
    }

    /// 跨瓦片寻路：瓦片邻接图 Dijkstra 选路 + 逐瓦片 [`Pathfinder::find_path`] 拼接。
    ///
    /// 语义与单瓦片一致：完全连通 ⇒ `partial=false`；任一段不可达 ⇒ 尽力
    /// 前行并 `partial=true`（点列非空时仍可用）。
    pub fn find_path(&self, start: Vec3, end: Vec3, config: &PathQueryConfig) -> PathResult {
        let empty = || PathResult { points: Vec::new(), polygons: Vec::new(), length: 0.0, partial: true };
        let Some((start_tile, start_pt)) = self.project_point(start) else {
            return empty();
        };
        let Some((end_tile, end_pt)) = self.project_point(end) else {
            return empty();
        };
        if start_tile == end_tile {
            return self.leg(start_tile, start_pt, end_pt, config);
        }

        // 瓦片图 Dijkstra（节点少，朴素 O(V²) 足够且确定性）。
        let n = self.tiles.len();
        let mut dist = vec![f32::INFINITY; n];
        let mut prev = vec![usize::MAX; n];
        let mut done = vec![false; n];
        dist[start_tile] = 0.0;
        loop {
            let mut best = usize::MAX;
            let mut best_d = f32::INFINITY;
            for (i, &d) in dist.iter().enumerate() {
                if !done[i] && d < best_d {
                    best_d = d;
                    best = i;
                }
            }
            if best == usize::MAX || best == end_tile {
                break;
            }
            done[best] = true;
            // 门户表键恒 a<b：正邻接（best=a）与反邻接（best=b）双向松弛。
            for ((a, b), portals) in self.portals.iter() {
                let to = if *a == best {
                    *b
                } else if *b == best {
                    *a
                } else {
                    continue;
                };
                if done[to] {
                    continue;
                }
                let center_a = self.tile_center(best);
                let center_b = self.tile_center(to);
                let mut best_gap = f32::INFINITY;
                for p in portals {
                    let gap = (Vec3::from_array(*p) - center_a).length()
                        + (center_b - Vec3::from_array(*p)).length();
                    best_gap = best_gap.min(gap);
                }
                if best_gap.is_finite() && best_d + best_gap < dist[to] {
                    dist[to] = best_d + best_gap;
                    prev[to] = best;
                }
            }
        }
        if dist[end_tile].is_infinite() {
            // 瓦片图不连通：起点瓦片内尽力前行，诚实 partial=true。
            let mut r = self.leg(start_tile, start_pt, end_pt, config);
            r.partial = true;
            return r;
        }
        // 回溯瓦片走廊。
        let mut corridor = vec![end_tile];
        let mut cur = end_tile;
        while prev[cur] != usize::MAX {
            cur = prev[cur];
            corridor.push(cur);
        }
        corridor.reverse();

        // 逐瓦片拼接（每段门户按“段长 + 坐标”确定性择优；失败诚实降级推进）。
        let mut points: Vec<Vec3> = vec![start_pt];
        let mut cursor = start_pt;
        let mut cursor_tile = start_tile;
        let mut any_partial = false;
        for window in corridor.windows(2) {
            let (a, b) = (window[0], window[1]);
            let key = if a < b { (a, b) } else { (b, a) };
            let mut leg_done = false;
            if let Some(portals) = self.portals.get(&key) {
                let mut ranked: Vec<[f32; 3]> = portals.clone();
                ranked.sort_by(|p, q| {
                    let dp = (Vec3::from_array(*p) - cursor).length_squared();
                    let dq = (Vec3::from_array(*q) - cursor).length_squared();
                    dp.partial_cmp(&dq).unwrap().then(p.partial_cmp(q).unwrap())
                });
                for portal in ranked {
                    let portal_v = Vec3::from_array(portal);
                    let r = self.leg(cursor_tile, cursor, portal_v, config);
                    if r.partial || r.points.is_empty() {
                        continue;
                    }
                    for p in r.points.iter().skip(1) {
                        points.push(*p);
                    }
                    cursor = portal_v;
                    leg_done = true;
                    break;
                }
            }
            if !leg_done {
                any_partial = true;
            }
            cursor_tile = b;
        }
        let r = self.leg(cursor_tile, cursor, end_pt, config);
        any_partial |= r.partial;
        for p in r.points.iter().skip(1) {
            points.push(*p);
        }
        // 诚实终检：末点距原始终点 >2m ⇒ 实际未抵达，强制 partial=true
        //（防单瓦片投影语义把“到最近边界点”误报成完整到达）。
        if let Some(last) = points.last() {
            if (*last - end_pt).length() > 2.0 {
                any_partial = true;
            }
        }
        let length = points.windows(2).map(|w| (w[1] - w[0]).length()).sum();
        PathResult {
            points,
            polygons: Vec::new(),
            length,
            partial: any_partial,
        }
    }
}

/// 三角形按轴对齐矩形（XZ）裁剪（Sutherland–Hodgman；y 沿裁剪边线性插值
/// ——同一平面三角形裁剪后仍共面，高度保持）。
///
/// V712 实测必修：巨三角形（整片地面 2 个三角形跨 520m）按质心/AABB 进桶后，
/// 每瓦片高度场按**桶内三角形 AABB** 展开为全图 → 36 瓦片全部顶点饱和
/// u16::MAX（polys 全垃圾）。裁到扩核矩形后每瓦片高度场 ≈ 瓦片矩形大小。
fn clip_tri_to_rect(
    tri: (Vec3, Vec3, Vec3),
    x0: f32,
    x1: f32,
    z0: f32,
    z1: f32,
) -> Vec<(Vec3, Vec3, Vec3)> {
    let coord = |p: &Vec3, axis: u8| if axis == 0 { p.x } else { p.z };
    let mut poly: Vec<Vec3> = vec![tri.0, tri.1, tri.2];
    for (axis, value, keep_ge) in [
        (0u8, x0, true),
        (0u8, x1, false),
        (2u8, z0, true),
        (2u8, z1, false),
    ] {
        if poly.is_empty() {
            break;
        }
        let inside = |p: &Vec3| -> bool {
            let c = coord(p, axis);
            if keep_ge {
                c >= value
            } else {
                c <= value
            }
        };
        let interp = |a: &Vec3, b: &Vec3| -> Vec3 {
            let ca = coord(a, axis);
            let cb = coord(b, axis);
            let t = (value - ca) / (cb - ca);
            Vec3::new(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t, a.z + (b.z - a.z) * t)
        };
        let mut next: Vec<Vec3> = Vec::new();
        for i in 0..poly.len() {
            let cur = poly[i];
            let nxt = poly[(i + 1) % poly.len()];
            if inside(&cur) {
                next.push(cur);
                if !inside(&nxt) {
                    next.push(interp(&cur, &nxt));
                }
            } else if inside(&nxt) {
                next.push(interp(&cur, &nxt));
            }
        }
        poly = next;
    }
    // 扇形三角化（≥3 顶点；退化 <3 丢弃）。
    if poly.len() < 3 {
        return Vec::new();
    }
    (1..poly.len() - 1)
        .map(|i| (poly[0], poly[i], poly[i + 1]))
        .collect()
}

/// V708：分瓦片烘焙入口——每瓦片以**扩核三角形集**（核外扩 `pad = 4×cell`）
/// 独立烘焙（Recast border 带同构，保证接缝两侧都有可行走顶点），并以接缝带
/// 内可行走顶点邻近配对自动发现相邻瓦片门户。巨三角形入桶时**裁剪到扩核矩形**
/// （V712 修复：防每瓦片高度场全图展开 → 顶点饱和）。
pub fn build_tiled(
    triangles: &[(Vec3, Vec3, Vec3, AreaType)],
    config: &NavMeshConfig,
    tiled_config: &TiledNavMeshConfig,
) -> TiledNavMesh {
    let tile_size = tiled_config.tile_size.max(1.0);
    let pad = (config.cell_size * 4.0).max(2.0);
    let mut out = TiledNavMesh {
        tile_size,
        ..Default::default()
    };
    if triangles.is_empty() {
        return out;
    }
    // 世界 AABB → 瓦片网格原点对齐 tile_size 整数倍（确定性）。
    let mut min_x = f32::MAX;
    let mut min_z = f32::MAX;
    let mut max_x = f32::MIN;
    let mut max_z = f32::MIN;
    for (a, b, c, _) in triangles {
        for v in [a, b, c] {
            min_x = min_x.min(v.x);
            max_x = max_x.max(v.x);
            min_z = min_z.min(v.z);
            max_z = max_z.max(v.z);
        }
    }
    let origin_x = (min_x / tile_size).floor() * tile_size;
    let origin_z = (min_z / tile_size).floor() * tile_size;
    let tiles_x = (((max_x - origin_x) / tile_size).floor() as u32 + 1).max(1);
    let tiles_z = (((max_z - origin_z) / tile_size).floor() as u32 + 1).max(1);
    out.origin = [origin_x, origin_z];
    out.tiles_x = tiles_x;
    out.tiles_z = tiles_z;
    let total = (tiles_x as usize) * (tiles_z as usize);

    // 每瓦片收集**扩核相交**三角形（核矩形外扩 pad；同一三角可入多瓦片——Recast
    // border 带同构，保证接缝两侧都栅格化跨界几何）。
    let tri_aabb = |t: &(Vec3, Vec3, Vec3, AreaType)| -> [f32; 4] {
        let mut b = [f32::MAX, f32::MIN, f32::MAX, f32::MIN];
        for v in [t.0, t.1, t.2] {
            b[0] = b[0].min(v.x);
            b[1] = b[1].max(v.x);
            b[2] = b[2].min(v.z);
            b[3] = b[3].max(v.z);
        }
        b
    };
    let mut buckets: Vec<Vec<(Vec3, Vec3, Vec3, AreaType)>> = vec![Vec::new(); total];
    for tri in triangles {
        let b = tri_aabb(tri);
        for tz in 0..tiles_z as usize {
            for tx in 0..tiles_x as usize {
                let cx0 = origin_x + tx as f32 * tile_size - pad;
                let cx1 = origin_x + (tx + 1) as f32 * tile_size + pad;
                let cz0 = origin_z + tz as f32 * tile_size - pad;
                let cz1 = origin_z + (tz + 1) as f32 * tile_size + pad;
                if b[1] >= cx0 && b[0] <= cx1 && b[3] >= cz0 && b[2] <= cz1 {
                    // V712：巨三角形裁剪到扩核矩形（防每瓦片高度场全图展开）。
                    for (a, b2, c) in clip_tri_to_rect((tri.0, tri.1, tri.2), cx0, cx1, cz0, cz1) {
                        buckets[tz * tiles_x as usize + tx].push((a, b2, c, tri.3));
                    }
                }
            }
        }
    }

    // 逐瓦片构建（行主序；顶点饱和瓦片诚实计数）。
    out.tiles = Vec::with_capacity(total);
    let mut overflow = 0u32;
    for bucket in &buckets {
        if bucket.is_empty() {
            out.tiles.push(None);
            continue;
        }
        let mesh = NavMeshBuilder::build_from_triangles(bucket, config);
        if mesh.vertices.len() >= u16::MAX as usize {
            overflow += 1;
        }
        out.tiles.push(if mesh.polygons.is_empty() { None } else { Some(mesh) });
    }

    // 门户发现：接缝 = 核边界（名义瓦片边界），两侧扩核网格都在接缝带内有顶点。
    let mut portals: BTreeMap<(usize, usize), Vec<[f32; 3]>> = BTreeMap::new();
    for tz in 0..tiles_z as usize {
        for tx in 0..tiles_x as usize {
            let idx = tz * tiles_x as usize + tx;
            if tx + 1 < tiles_x as usize {
                let seam = origin_x + (tx + 1) as f32 * tile_size;
                discover_portal(
                    seam,
                    config.cell_size,
                    out.tiles[idx].as_ref(),
                    out.tiles[idx + 1].as_ref(),
                    0,
                    (idx, idx + 1),
                    &mut portals,
                );
            }
            if tz + 1 < tiles_z as usize {
                let seam = origin_z + (tz + 1) as f32 * tile_size;
                discover_portal(
                    seam,
                    config.cell_size,
                    out.tiles[idx].as_ref(),
                    out.tiles[idx + tiles_x as usize].as_ref(),
                    1,
                    (idx, idx + tiles_x as usize),
                    &mut portals,
                );
            }
        }
    }
    let portals_total: u32 = portals.values().map(|v| v.len() as u32).sum();
    out.portals = portals;
    let mut stats = TiledNavMeshStats {
        tiles_total: total as u32,
        tiles_overflow_skipped: overflow,
        ..Default::default()
    };
    for t in out.tiles.iter().flatten() {
        stats.tiles_walkable += 1;
        stats.polygons_total += t.polygons.len() as u32;
        stats.vertices_total += t.vertices.len() as u32;
    }
    stats.portals_total = portals_total;
    out.stats = stats;
    out
}
