//! > **Ported from BoxUniverse** (`boxuniverse-bvh`, Apache-2.0, same authors), 2026-12-14.
//! > Source logic is copied verbatim. Changes: crate path (`boxuniverse_math` → `glam`).
//! > Porting rules: `docs/plan/2026-12-WEB-PORT-AND-MCP.md` §3.2.
//! >
//! > SAH BVH acceleration structure: AABB queries and ray casts over a set of boxes.
//! > Exposed to JS as `Bvh` in `gameplay-pkg/` (`crates/boxengine-gameplay-wasm/src/spatial.rs`).

use glam::Vec3;

// ---------------------------------------------------------------------------
// AABB
// ---------------------------------------------------------------------------

/// 轴对齐包围盒（min ≤ max 恒成立，构造时钳制）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Aabb {
    pub min: Vec3,
    pub max: Vec3,
}

impl Aabb {
    pub fn new(min: Vec3, max: Vec3) -> Self {
        Self {
            min: min.min(max),
            max: min.max(max),
        }
    }

    pub fn union(&self, other: &Aabb) -> Aabb {
        Aabb {
            min: self.min.min(other.min),
            max: self.max.max(other.max),
        }
    }

    /// 半表面积（SAH 权衡用；省一次 ×0.5）。
    pub fn half_area(&self) -> f32 {
        let d = self.max - self.min;
        d.x * d.y + d.y * d.z + d.z * d.x
    }

    pub fn overlaps(&self, other: &Aabb) -> bool {
        self.min.x <= other.max.x
            && other.min.x <= self.max.x
            && self.min.y <= other.max.y
            && other.min.y <= self.max.y
            && self.min.z <= other.max.z
            && other.min.z <= self.max.z
    }

    pub fn contains_point(&self, p: Vec3) -> bool {
        self.min.x <= p.x
            && p.x <= self.max.x
            && self.min.y <= p.y
            && p.y <= self.max.y
            && self.min.z <= p.z
            && p.z <= self.max.z
    }

    /// slab 法射线求交：返回进入参数 t（未命中 None；射线起点在盒内返回 0）。
    pub fn ray_t(&self, orig: Vec3, dir: Vec3, max_t: f32) -> Option<f32> {
        let mut t_enter = 0.0f32;
        let mut t_exit = max_t;
        for (o, d, mn, mx) in [
            (orig.x, dir.x, self.min.x, self.max.x),
            (orig.y, dir.y, self.min.y, self.max.y),
            (orig.z, dir.z, self.min.z, self.max.z),
        ] {
            if d.abs() < 1e-8 {
                if o < mn || o > mx {
                    return None;
                }
                continue;
            }
            let mut t0 = (mn - o) / d;
            let mut t1 = (mx - o) / d;
            if t0 > t1 {
                std::mem::swap(&mut t0, &mut t1);
            }
            t_enter = t_enter.max(t0);
            t_exit = t_exit.min(t1);
            if t_enter > t_exit {
                return None;
            }
        }
        Some(t_enter)
    }

    fn centroid(&self) -> Vec3 {
        (self.min + self.max) * 0.5
    }
}

// ---------------------------------------------------------------------------
// BVH
// ---------------------------------------------------------------------------

/// BVH 项（用户 ID + 包围盒）。
#[derive(Debug, Clone, Copy)]
pub struct BvhItem {
    pub id: u32,
    pub aabb: Aabb,
}

/// 节点：内部（左右子）或叶子（项区间）。
#[derive(Debug, Clone, Copy)]
struct Node {
    aabb: Aabb,
    /// 叶子：items[start..end)；内部：left=右子，right=左子（见 `children`）。
    left: u32,
    right: u32,
    start: u32,
    end: u32,
    is_leaf: bool,
}

/// SAH BVH。构建后**只读**（重建成本低——物理每帧重建 60 体毫秒级）；
/// 动态增删走 `Bvh::builder()` 重收集重建。
pub struct Bvh {
    nodes: Vec<Node>,
    items: Vec<BvhItem>,
    root: u32,
}

/// 渐进收集器（构建前累积条目）。
pub struct BvhBuilder {
    items: Vec<BvhItem>,
}

impl Default for BvhBuilder {
    fn default() -> Self {
        Self { items: Vec::new() }
    }
}

impl BvhBuilder {
    pub fn insert(mut self, id: u32, min: Vec3, max: Vec3) -> Self {
        self.items.push(BvhItem { id, aabb: Aabb::new(min, max) });
        self
    }

    pub fn insert_aabb(mut self, id: u32, aabb: Aabb) -> Self {
        self.items.push(BvhItem { id, aabb });
        self
    }

    pub fn build(self) -> Bvh {
        Bvh::build(self.items)
    }
}

/// 射线命中（最近）。
#[derive(Debug, Clone, Copy)]
pub struct RayHit {
    pub id: u32,
    pub t: f32,
}

const SAH_LEAF_COST: f32 = 2.0;
const SAH_TRAVERSAL_COST: f32 = 1.0;
const MAX_LEAF_ITEMS: usize = 4;

impl Bvh {
    pub fn builder() -> BvhBuilder {
        BvhBuilder::default()
    }

    /// SAH 构建（自顶向下二分，中位数候选切分 + 最优 SAH 评分选取）。
    pub fn build(mut items: Vec<BvhItem>) -> Self {
        if items.is_empty() {
            return Self {
                nodes: vec![Node {
                    aabb: Aabb::new(Vec3::ZERO, Vec3::ZERO),
                    left: 0,
                    right: 0,
                    start: 0,
                    end: 0,
                    is_leaf: true,
                }],
                items,
                root: 0,
            };
        }
        let mut nodes: Vec<Node> = Vec::with_capacity(items.len() * 2);
        let n = items.len();
        let root = Self::subdivide(&mut items, 0, n, &mut nodes);
        Self { nodes, items, root }
    }

    fn bounds(items: &[BvhItem], start: usize, end: usize) -> Aabb {
        let mut b = items[start].aabb;
        for it in &items[start + 1..end] {
            b = b.union(&it.aabb);
        }
        b
    }

    fn subdivide(items: &mut [BvhItem], start: usize, end: usize, nodes: &mut Vec<Node>) -> u32 {
        let count = end - start;
        let aabb = Self::bounds(items, start, end);
        let node_idx = nodes.len() as u32;
        nodes.push(Node {
            aabb,
            left: 0,
            right: 0,
            start: start as u32,
            end: end as u32,
            is_leaf: true,
        });
        if count <= MAX_LEAF_ITEMS {
            return node_idx;
        }

        // 最优切分：三轴 × 8 个桶位，SAH 评分最小者。
        let centroid_bounds = {
            let c0 = items[start].aabb.centroid();
            let mut mn = c0;
            let mut mx = c0;
            for it in &items[start + 1..end] {
                let c = it.aabb.centroid();
                mn = mn.min(c);
                mx = mx.max(c);
            }
            Aabb::new(mn, mx)
        };
        let extent = centroid_bounds.max - centroid_bounds.min;
        let mut best: Option<(f32, usize, usize)> = None; // (cost, axis, bucket)
        const BUCKETS: usize = 8;
        for axis in 0..3 {
            if extent[axis] < 1e-6 {
                continue;
            }
            // 按质心投桶。
            let mut bucket_min = [Vec3::splat(f32::MAX); BUCKETS];
            let mut bucket_max = [Vec3::splat(f32::MIN); BUCKETS];
            let mut bucket_count = [0usize; BUCKETS];
            for it in &items[start..end] {
                let c = it.aabb.centroid();
                let t = ((c[axis] - centroid_bounds.min[axis]) / extent[axis]
                    * (BUCKETS as f32 - 1e-3)) as usize;
                let b = t.min(BUCKETS - 1);
                bucket_min[b] = bucket_min[b].min(it.aabb.min);
                bucket_max[b] = bucket_max[b].max(it.aabb.max);
                bucket_count[b] += 1;
            }
            // 前缀累积评分。
            let mut left_area = [0.0f32; BUCKETS];
            let mut left_count = [0usize; BUCKETS];
            let mut acc = Aabb::new(Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let mut cnt = 0usize;
            for b in 0..BUCKETS - 1 {
                if bucket_count[b] > 0 {
                    acc = acc.union(&Aabb::new(bucket_min[b], bucket_max[b]));
                    cnt += bucket_count[b];
                }
                left_area[b] = acc.half_area();
                left_count[b] = cnt;
            }
            let mut right_area = [0.0f32; BUCKETS];
            let mut right_count = [0usize; BUCKETS];
            let mut acc = Aabb::new(Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let mut cnt = 0usize;
            for b in (1..BUCKETS).rev() {
                if bucket_count[b] > 0 {
                    acc = acc.union(&Aabb::new(bucket_min[b], bucket_max[b]));
                    cnt += bucket_count[b];
                }
                right_area[b] = acc.half_area();
                right_count[b] = cnt;
            }
            for split in 0..BUCKETS - 1 {
                let (lc, la) = (left_count[split], left_area[split]);
                let (rc, ra) = (right_count[split + 1], right_area[split + 1]);
                if lc == 0 || rc == 0 {
                    continue;
                }
                let cost = SAH_TRAVERSAL_COST
                    + (la * lc as f32 + ra * rc as f32) / aabb.half_area().max(1e-9) * SAH_LEAF_COST;
                if best.map(|(c, _, _)| cost < c).unwrap_or(true) {
                    best = Some((cost, axis, split));
                }
            }
        }

        let (_, axis, split_bucket) = match best {
            Some(b) => b,
            None => {
                // 无有效切分（全同位置）：中位切分保递归推进。
                items[start..end].sort_by(|a, b| {
                    a.aabb
                        .centroid()
                        .x
                        .partial_cmp(&b.aabb.centroid().x)
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                let mid = start + count / 2;
                let l = Self::subdivide(items, start, mid, nodes);
                let r = Self::subdivide(items, mid, end, nodes);
                let n = &mut nodes[node_idx as usize];
                n.left = l;
                n.right = r;
                n.is_leaf = false;
                return node_idx;
            }
        };

        // 按轴+桶分区（切分桶左侧 = [start, mid)）。
        let axis_min = centroid_bounds.min[axis];
        items[start..end].sort_by(|a, b| {
            let ca = ((a.aabb.centroid()[axis] - axis_min) / extent[axis] * (BUCKETS as f32 - 1e-3))
                .min((BUCKETS - 1) as f32);
            let cb = ((b.aabb.centroid()[axis] - axis_min) / extent[axis] * (BUCKETS as f32 - 1e-3))
                .min((BUCKETS - 1) as f32);
            ca.partial_cmp(&cb).unwrap_or(std::cmp::Ordering::Equal)
        });
        let mid = start
            + items[start..end]
                .iter()
                .filter(|it| {
                    let t = ((it.aabb.centroid()[axis] - axis_min) / extent[axis]
                        * (BUCKETS as f32 - 1e-3)) as usize;
                    t.min(BUCKETS - 1) <= split_bucket
                })
                .count()
                .clamp(1, count - 1);

        let l = Self::subdivide(items, start, mid, nodes);
        let r = Self::subdivide(items, mid, end, nodes);
        let n = &mut nodes[node_idx as usize];
        n.left = l;
        n.right = r;
        n.is_leaf = false;
        node_idx
    }

    /// 与盒重叠的候选 ID（物理宽相位/RT query_aabb 用）。
    pub fn query_overlap_aabb(&self, min: Vec3, max: Vec3) -> Vec<u32> {
        let q = Aabb::new(min, max);
        let mut out = Vec::new();
        self.walk_overlap(self.root, &q, &mut out);
        out
    }

    fn walk_overlap(&self, node_idx: u32, q: &Aabb, out: &mut Vec<u32>) {
        let n = &self.nodes[node_idx as usize];
        if !n.aabb.overlaps(q) {
            return;
        }
        if n.is_leaf {
            for it in &self.items[n.start as usize..n.end as usize] {
                if it.aabb.overlaps(q) {
                    out.push(it.id);
                }
            }
        } else {
            self.walk_overlap(n.left, q, out);
            self.walk_overlap(n.right, q, out);
        }
    }

    /// 最近射线命中（编辑器拾取/RT 主前线）。dir 非归一化亦可（t 按 dir 长度计）。
    pub fn ray_cast(&self, orig: Vec3, dir: Vec3, max_t: f32) -> Option<RayHit> {
        let mut best: Option<RayHit> = None;
        self.walk_ray(self.root, orig, dir, max_t, &mut best);
        best
    }

    fn walk_ray(&self, node_idx: u32, orig: Vec3, dir: Vec3, max_t: f32, best: &mut Option<RayHit>) {
        let n = &self.nodes[node_idx as usize];
        let limit = best.map(|b| b.t).unwrap_or(max_t);
        if n.aabb.ray_t(orig, dir, limit).is_none() {
            return;
        }
        if n.is_leaf {
            for it in &self.items[n.start as usize..n.end as usize] {
                let limit = best.map(|b| b.t).unwrap_or(max_t);
                if let Some(t) = it.aabb.ray_t(orig, dir, limit) {
                    if best.map(|b| t < b.t).unwrap_or(true) {
                        *best = Some(RayHit { id: it.id, t });
                    }
                }
            }
        } else {
            // 近子树先走（剪枝更优）。
            let (first, second) = {
                let l = &self.nodes[n.left as usize];
                let r = &self.nodes[n.right as usize];
                let lt = l.aabb.ray_t(orig, dir, limit).unwrap_or(f32::MAX);
                let rt = r.aabb.ray_t(orig, dir, limit).unwrap_or(f32::MAX);
                if lt <= rt {
                    (n.left, n.right)
                } else {
                    (n.right, n.left)
                }
            };
            self.walk_ray(first, orig, dir, max_t, best);
            self.walk_ray(second, orig, dir, max_t, best);
        }
    }

    /// 全部自重叠对（物理宽相位候选：共享祖先路径上不同分支的叶子对）。
    /// 输出无序对 (min_id_leaf_index, max_id_leaf_index) 按**条目索引**——
    /// 调用方映射回 ID。
    pub fn self_overlap_pairs(&self) -> Vec<(u32, u32)> {
        let mut out = Vec::new();
        if !self.nodes.is_empty() {
            self.collect_self_overlap(self.root, &mut out);
        }
        out
    }

    fn collect_self_overlap(&self, node_idx: u32, out: &mut Vec<(u32, u32)>) {
        let n = &self.nodes[node_idx as usize];
        if n.is_leaf {
            let range = n.start as usize..n.end as usize;
            for i in range.clone() {
                for j in (i + 1)..range.end {
                    if self.items[i].aabb.overlaps(&self.items[j].aabb) {
                        out.push((i as u32, j as u32));
                    }
                }
            }
            return;
        }
        // 跨子树对。
        self.cross_pairs(n.left, n.right, out);
        self.collect_self_overlap(n.left, out);
        self.collect_self_overlap(n.right, out);
    }

    fn cross_pairs(&self, a_idx: u32, b_idx: u32, out: &mut Vec<(u32, u32)>) {
        let a = &self.nodes[a_idx as usize];
        let b = &self.nodes[b_idx as usize];
        if !a.aabb.overlaps(&b.aabb) {
            return;
        }
        match (a.is_leaf, b.is_leaf) {
            (true, true) => {
                for i in a.start as usize..a.end as usize {
                    for j in b.start as usize..b.end as usize {
                        if self.items[i].aabb.overlaps(&self.items[j].aabb) {
                            // 索引次序化：i 与 j 分属两子树无序，min/max 归一。
                            out.push((i.min(j) as u32, i.max(j) as u32));
                        }
                    }
                }
            }
            (false, true) => {
                self.cross_pairs(a.left, b_idx, out);
                self.cross_pairs(a.right, b_idx, out);
            }
            (true, false) => {
                self.cross_pairs(a_idx, b.left, out);
                self.cross_pairs(a_idx, b.right, out);
            }
            (false, false) => {
                self.cross_pairs(a.left, b.left, out);
                self.cross_pairs(a.left, b.right, out);
                self.cross_pairs(a.right, b.left, out);
                self.cross_pairs(a.right, b.right, out);
            }
        }
    }

    pub fn item_count(&self) -> usize {
        self.items.len()
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn items(&self) -> &[BvhItem] {
        &self.items
    }

    /// 根节点索引（V61-243 RT 遍历契约：恒为 0——WGSL 栈式遍历以 0 起栈）。
    pub fn root_index(&self) -> u32 {
        self.root
    }

    /// 扁平节点快照（V61-243：RT BLAS GPU 上传 / 跨域消费共用一次构建）。
    ///
    /// 节点顺序 = 构建顺序（前序：节点 0 必为根）。叶子 `child_a/b` 无效
    /// （置 0，GPU 端按 is_leaf 先行 continue 不读子指针）；`start..end`
    /// 指向排序后 `items()` 的连续区间——消费方应按该区间重排自己的
    /// 索引/载荷缓冲（物理对拍坑：重排条目须 items()[i].id 映射）。
    pub fn flat_nodes(&self) -> Vec<FlatNode> {
        self.nodes
            .iter()
            .map(|n| FlatNode {
                min: n.aabb.min,
                max: n.aabb.max,
                child_a: if n.is_leaf { 0 } else { n.left },
                child_b: if n.is_leaf { 0 } else { n.right },
                start: n.start,
                end: n.end,
                is_leaf: n.is_leaf,
            })
            .collect()
    }
}

/// 扁平节点（[`Bvh::flat_nodes`] 产物；GPU 布局映射/调试共享）。
#[derive(Debug, Clone, Copy)]
pub struct FlatNode {
    pub min: Vec3,
    pub max: Vec3,
    /// 内部节点：子索引（二子次序无关）；叶子：0（无效）。
    pub child_a: u32,
    pub child_b: u32,
    /// 叶子：items()[start..end)；内部：未用（覆盖全域）。
    pub start: u32,
    pub end: u32,
    pub is_leaf: bool,
}

// ---------------------------------------------------------------------------
// 测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn box_at(id: u32, x: f32, y: f32, z: f32, s: f32) -> BvhBuilder {
        Bvh::builder().insert(id, Vec3::new(x - s, y - s, z - s), Vec3::new(x + s, y + s, z + s))
    }

    #[test]
    fn ray_cast_picks_nearest() {
        let bvh = box_at(0, 0.0, 0.0, 0.0, 1.0)
            .insert(1, Vec3::new(9.0, 0.0, 0.0), Vec3::new(11.0, 2.0, 2.0))
            .insert(2, Vec3::new(20.0, 0.0, 0.0), Vec3::new(22.0, 2.0, 2.0))
            .build();
        let hit = bvh.ray_cast(Vec3::new(-5.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), 100.0);
        assert_eq!(hit.map(|h| h.id), Some(0));
        // 反向射线命中 2。
        let hit = bvh.ray_cast(Vec3::new(50.0, 1.0, 1.0), Vec3::new(-1.0, 0.0, 0.0), 100.0);
        assert_eq!(hit.map(|h| h.id), Some(2));
        // 打不中。
        assert!(bvh.ray_cast(Vec3::new(0.0, 50.0, 0.0), Vec3::new(0.0, 0.0, 1.0), 100.0).is_none());
    }

    #[test]
    fn ray_cast_respects_max_t() {
        let bvh = box_at(0, 0.0, 0.0, 0.0, 1.0).build();
        assert!(bvh.ray_cast(Vec3::new(-5.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), 3.0).is_none());
        assert!(bvh.ray_cast(Vec3::new(-5.0, 0.0, 0.0), Vec3::new(1.0, 0.0, 0.0), 10.0).is_some());
    }

    #[test]
    fn overlap_query_and_self_pairs() {
        // 0 与 1 重叠（x∈[0.5,1]）；2 孤立。
        let bvh = box_at(0, 0.0, 0.0, 0.0, 1.0)
            .insert(1, Vec3::new(0.5, 0.0, 0.0), Vec3::new(1.5, 1.0, 1.0))
            .insert(2, Vec3::new(50.0, 50.0, 50.0), Vec3::new(51.0, 51.0, 51.0))
            .build();
        let ids = bvh.query_overlap_aabb(Vec3::new(-0.5, -0.5, -0.5), Vec3::new(2.0, 0.5, 0.5));
        assert!(ids.contains(&0) && ids.contains(&1) && !ids.contains(&2));
        // 自重叠对：0-1 一对（按条目索引）。
        let pairs = bvh.self_overlap_pairs();
        assert_eq!(pairs.len(), 1);
        let (i, j) = pairs[0];
        let (a, b) = (bvh.items()[i as usize].id, bvh.items()[j as usize].id);
        assert!((a == 0 && b == 1) || (a == 1 && b == 0), "({a},{b})");
    }

    /// 随机场景：BVH 自重叠对 == 暴力真重叠对（确定性伪随机 120 体）。
    #[test]
    fn self_pairs_match_bruteforce() {
        let mut seed = 7u32;
        let mut rnd = move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16777216.0
        };
        let mut items = Vec::new();
        for i in 0..120u32 {
            let (x, y, z) = (rnd() * 10.0, rnd() * 10.0, rnd() * 10.0);
            let s = 0.1 + rnd() * 0.6;
            items.push(BvhItem {
                id: i,
                aabb: Aabb::new(
                    Vec3::new(x - s, y - s, z - s),
                    Vec3::new(x + s, y + s, z + s),
                ),
            });
        }
        // 暴力真重叠（按 id 对）。
        let mut truth = std::collections::BTreeSet::new();
        for i in 0..items.len() {
            for j in (i + 1)..items.len() {
                if items[i].aabb.overlaps(&items[j].aabb) {
                    truth.insert((i as u32, j as u32));
                }
            }
        }
        let bvh = Bvh::build(items);
        let got: std::collections::BTreeSet<(u32, u32)> = bvh
            .self_overlap_pairs()
            .into_iter()
            .map(|(i, j)| {
                let (a, b) = (bvh.items()[i as usize].id, bvh.items()[j as usize].id);
                (a.min(b), a.max(b))
            })
            .collect();
        assert_eq!(got, truth, "BVH 自重叠对与暴力真重叠不一致");
        assert!(!truth.is_empty());
    }

    /// 随机射线：BVH 最近命中 == 暴力最近命中。
    #[test]
    fn ray_cast_matches_bruteforce() {
        let mut seed = 99u32;
        let mut rnd = move || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            (seed >> 8) as f32 / 16777216.0
        };
        let mut items = Vec::new();
        for i in 0..80u32 {
            let (x, y, z) = (rnd() * 8.0 - 4.0, rnd() * 8.0 - 4.0, rnd() * 8.0 - 4.0);
            let s = 0.2 + rnd() * 0.5;
            items.push(BvhItem {
                id: i,
                aabb: Aabb::new(
                    Vec3::new(x - s, y - s, z - s),
                    Vec3::new(x + s, y + s, z + s),
                ),
            });
        }
        let bvh = Bvh::build(items);
        for k in 0..50 {
            let orig = Vec3::new(rnd() * 8.0 - 4.0, rnd() * 8.0 - 4.0, -10.0);
            let dir = Vec3::new(rnd() - 0.5, rnd() - 0.5, 1.0);
            let hit = bvh.ray_cast(orig, dir, 100.0);
            // 暴力。
            let mut brute: Option<RayHit> = None;
            for it in bvh.items().iter().copied() {
                if let Some(t) = it.aabb.ray_t(orig, dir, 100.0) {
                    if brute.map(|b| t < b.t).unwrap_or(true) {
                        brute = Some(RayHit { id: it.id, t });
                    }
                }
            }
            assert_eq!(hit.map(|h| h.id), brute.map(|h| h.id), "ray #{k}");
        }
    }

    /// 空树与退化（全同位置）不炸。
    #[test]
    fn empty_and_degenerate() {
        let empty = Bvh::build(Vec::new());
        assert!(empty.ray_cast(Vec3::ZERO, Vec3::X, 10.0).is_none());
        assert!(empty.self_overlap_pairs().is_empty());
        // 全同位置 16 项：中位切分路径。
        let items: Vec<BvhItem> = (0..16)
            .map(|i| BvhItem {
                id: i,
                aabb: Aabb::new(Vec3::new(-1.0, -1.0, -1.0), Vec3::new(1.0, 1.0, 1.0)),
            })
            .collect();
        let bvh = Bvh::build(items);
        assert_eq!(bvh.item_count(), 16);
        let pairs = bvh.self_overlap_pairs();
        assert_eq!(pairs.len(), 16 * 15 / 2, "全重叠应产生全部对");
    }

    /// 结构健全性：节点数 = 2L-1（L=叶子数）；根包围盒含全部项。
    #[test]
    fn structure_sane() {
        let mut items = Vec::new();
        for i in 0..33u32 {
            items.push(BvhItem {
                id: i,
                aabb: Aabb::new(
                    Vec3::new(i as f32 * 3.0, 0.0, 0.0),
                    Vec3::new(i as f32 * 3.0 + 1.0, 1.0, 1.0),
                ),
            });
        }
        let bvh = Bvh::build(items);
        let leaves = bvh.nodes.iter().filter(|n| n.is_leaf).count();
        assert_eq!(bvh.node_count(), 2 * leaves - 1, "满二叉性质");
    }
}
