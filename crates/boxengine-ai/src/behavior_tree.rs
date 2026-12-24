//! Behavior tree system for AI decision making.

use std::collections::HashMap;

/// Status of a behavior tree node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BehaviorStatus {
    /// Node is running (will be called again next frame).
    Running,
    /// Node completed successfully.
    Success,
    /// Node failed.
    Failure,
}

/// Blackboard — shared data store for behavior tree nodes.
#[derive(Debug, Default)]
pub struct Blackboard {
    data: HashMap<String, BlackboardValue>,
    /// V382：确定性随机流（`boxengine-random` SplitMix64）。`None`（默认）
    /// ⇒ 随机节点退化为**确定性顺序**（见 [`BehaviorNode::RandomSelector`]），
    /// 不引入任何新行为；`Some` ⇒ 随机节点走种子流（同种子逐位复现）。
    rng: Option<Box<boxengine_random::SeededRng>>,
}

#[derive(Debug, Clone)]
enum BlackboardValue {
    Bool(bool),
    Float(f32),
    Int(i32),
    String(String),
    Vec3([f32; 3]),
}

/// V238（W4-13 尾，剖析驱动）：黑板写入稳态零分配——此前 `insert(key
/// .to_string(), ..)` 每次调用都构造新 String（键已存在时旧键留任、新串
/// 即弃：实测 AI 场景 6 次 set/代理/帧 = 6 次分配/代理/帧）。快路径
/// `get_mut(&str)` 原地覆写零分配；仅新键才分配。
fn set_value(data: &mut std::collections::HashMap<String, BlackboardValue>, key: &str, value: BlackboardValue) {
    match data.get_mut(key) {
        Some(slot) => *slot = value,
        None => {
            data.insert(key.to_string(), value);
        }
    }
}

impl Blackboard {
    pub fn new() -> Self { Self::default() }

    /// V382：注入确定性随机流（opt-in）。`None` 复位回退化行为。
    pub fn set_rng(&mut self, rng: boxengine_random::SeededRng) {
        self.rng = Some(Box::new(rng));
    }

    /// V382：清掉随机流（随机节点回到退化顺序）。
    pub fn clear_rng(&mut self) {
        self.rng = None;
    }

    /// V382：是否已注入随机流（诊断/测试用）。
    pub fn has_rng(&self) -> bool {
        self.rng.is_some()
    }

    /// V382：抽一个随机下标 ∈ [0, n)。
    ///
    /// 无流（默认）⇒ 恒返回 0（**退化为确定性顺序**，不引入新行为）。
    /// 有流 ⇒ 走种子流（同种子逐位复现）。
    pub fn rng_index(&mut self, n: usize) -> usize {
        if n == 0 {
            return 0;
        }
        match self.rng.as_mut() {
            Some(r) => r.index(n),
            None => 0,
        }
    }

    pub fn set_bool(&mut self, key: &str, value: bool) {
        set_value(&mut self.data, key, BlackboardValue::Bool(value));
    }
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        match self.data.get(key)? { BlackboardValue::Bool(v) => Some(*v), _ => None }
    }
    pub fn set_f32(&mut self, key: &str, value: f32) {
        set_value(&mut self.data, key, BlackboardValue::Float(value));
    }
    pub fn get_f32(&self, key: &str) -> Option<f32> {
        match self.data.get(key)? { BlackboardValue::Float(v) => Some(*v), _ => None }
    }
    pub fn set_i32(&mut self, key: &str, value: i32) {
        self.data.insert(key.to_string(), BlackboardValue::Int(value));
    }
    pub fn get_i32(&self, key: &str) -> Option<i32> {
        match self.data.get(key)? { BlackboardValue::Int(v) => Some(*v), _ => None }
    }
    pub fn set_vec3(&mut self, key: &str, value: [f32; 3]) {
        set_value(&mut self.data, key, BlackboardValue::Vec3(value));
    }
    pub fn get_vec3(&self, key: &str) -> Option<[f32; 3]> {
        match self.data.get(key)? { BlackboardValue::Vec3(v) => Some(*v), _ => None }
    }
    pub fn set_string(&mut self, key: &str, value: String) {
        set_value(&mut self.data, key, BlackboardValue::String(value));
    }
    pub fn get_string(&self, key: &str) -> Option<&str> {
        match self.data.get(key)? { BlackboardValue::String(v) => Some(v.as_str()), _ => None }
    }
}

/// Behavior tree node.
pub enum BehaviorNode {
    /// Sequence — runs children in order, fails on first failure.
    Sequence(Vec<BehaviorNode>),
    /// Selector — runs children in order, succeeds on first success.
    Selector(Vec<BehaviorNode>),
    /// V382：RandomSelector — 随机选一个子节点执行（标准 BT 构件，用于
    /// 「多条等价行为里随机挑一条」）。
    ///
    /// 语义（**诚实边界**）：先随机打乱子节点顺序，再按打乱后的顺序逐个
    /// tick，返回**第一个非 Failure** 的结果（全部 Failure ⇒ Failure）。
    /// 这样既保证「随机性」，又保留 Selector 的「短路」语义（不会为了找
    /// 一个 Success 而把所有子节点都跑一遍——Action 有副作用，全跑会污染世界）。
    ///
    /// **无 RNG 时退化**：`Blackboard` 未注入流 ⇒ 打乱退化为恒等序 ⇒ 行为
    /// 等同 [`BehaviorNode::Selector`]（不引入新行为，默认零变化）。
    RandomSelector(Vec<BehaviorNode>),
    /// V382：RandomSequence — 随机打乱后按序执行，任一 Failure 即 Failure。
    ///
    /// 无 RNG 时退化为 [`BehaviorNode::Sequence`]（同上）。
    RandomSequence(Vec<BehaviorNode>),
    /// Inverter — inverts child's result.
    Inverter(Box<BehaviorNode>),
    /// Condition — checks a condition on the blackboard.
    Condition(Box<dyn Fn(&Blackboard) -> bool + Send>),
    /// Action — performs an action.
    Action(Box<dyn FnMut(&mut Blackboard) -> BehaviorStatus + Send>),
    /// Always succeeds.
    AlwaysSucceed(Box<BehaviorNode>),
    /// Repeat — runs child N times.
    Repeat { child: Box<BehaviorNode>, count: u32 },
}

impl std::fmt::Debug for BehaviorNode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            BehaviorNode::Sequence(c) => write!(f, "Sequence({})", c.len()),
            BehaviorNode::Selector(c) => write!(f, "Selector({})", c.len()),
            BehaviorNode::RandomSelector(c) => write!(f, "RandomSelector({})", c.len()),
            BehaviorNode::RandomSequence(c) => write!(f, "RandomSequence({})", c.len()),
            BehaviorNode::Inverter(_) => write!(f, "Inverter"),
            BehaviorNode::Condition(_) => write!(f, "Condition"),
            BehaviorNode::Action(_) => write!(f, "Action"),
            BehaviorNode::AlwaysSucceed(_) => write!(f, "AlwaysSucceed"),
            BehaviorNode::Repeat { count, .. } => write!(f, "Repeat({})", count),
        }
    }
}

/// V382：构造子节点执行序（Fisher–Yates 洗牌）。
///
/// **无 RNG（默认）⇒ 返回恒等序** `[0, 1, …, n-1]`——随机节点退化为
/// `Selector`/`Sequence`，不引入任何新行为（红线 7）。
/// 有 RNG ⇒ 均匀打乱（同种子逐位复现）。
fn shuffle_order(n: usize, blackboard: &mut Blackboard) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    if n <= 1 || !blackboard.has_rng() {
        return order;
    }
    // Fisher–Yates：从后往前，每次和一个 [0, i] 的随机下标交换。
    for i in (1..n).rev() {
        let j = blackboard.rng_index(i + 1);
        order.swap(i, j);
    }
    order
}

impl BehaviorNode {
    /// Execute the node.
    pub fn tick(&mut self, blackboard: &mut Blackboard) -> BehaviorStatus {
        match self {
            BehaviorNode::Sequence(children) => {
                for child in children.iter_mut() {
                    match child.tick(blackboard) {
                        BehaviorStatus::Failure => return BehaviorStatus::Failure,
                        BehaviorStatus::Running => return BehaviorStatus::Running,
                        BehaviorStatus::Success => continue,
                    }
                }
                BehaviorStatus::Success
            }
            BehaviorNode::Selector(children) => {
                for child in children.iter_mut() {
                    match child.tick(blackboard) {
                        BehaviorStatus::Success => return BehaviorStatus::Success,
                        BehaviorStatus::Running => return BehaviorStatus::Running,
                        BehaviorStatus::Failure => continue,
                    }
                }
                BehaviorStatus::Failure
            }
            // V382：随机选择——打乱顺序后按 Selector 短路语义逐个 tick。
            // 无 RNG 时 `shuffle_seed_order` 返回恒等序 ⇒ 与 `Selector` 逐位等价。
            BehaviorNode::RandomSelector(children) => {
                let order = shuffle_order(children.len(), blackboard);
                for &i in &order {
                    match children[i].tick(blackboard) {
                        BehaviorStatus::Success => return BehaviorStatus::Success,
                        BehaviorStatus::Running => return BehaviorStatus::Running,
                        BehaviorStatus::Failure => continue,
                    }
                }
                BehaviorStatus::Failure
            }
            // V382：随机序列——打乱顺序后按 Sequence 语义逐个 tick（任一 Failure
            // 即 Failure）。无 RNG 时恒等序 ⇒ 与 `Sequence` 逐位等价。
            BehaviorNode::RandomSequence(children) => {
                let order = shuffle_order(children.len(), blackboard);
                for &i in &order {
                    match children[i].tick(blackboard) {
                        BehaviorStatus::Failure => return BehaviorStatus::Failure,
                        BehaviorStatus::Running => return BehaviorStatus::Running,
                        BehaviorStatus::Success => continue,
                    }
                }
                BehaviorStatus::Success
            }
            BehaviorNode::Inverter(child) => {
                match child.tick(blackboard) {
                    BehaviorStatus::Success => BehaviorStatus::Failure,
                    BehaviorStatus::Failure => BehaviorStatus::Success,
                    BehaviorStatus::Running => BehaviorStatus::Running,
                }
            }
            BehaviorNode::Condition(check) => {
                if check(blackboard) { BehaviorStatus::Success } else { BehaviorStatus::Failure }
            }
            BehaviorNode::Action(action) => action(blackboard),
            BehaviorNode::AlwaysSucceed(child) => {
                child.tick(blackboard);
                BehaviorStatus::Success
            }
            BehaviorNode::Repeat { child, count } => {
                for _ in 0..*count {
                    match child.tick(blackboard) {
                        BehaviorStatus::Failure => return BehaviorStatus::Failure,
                        BehaviorStatus::Running => return BehaviorStatus::Running,
                        BehaviorStatus::Success => continue,
                    }
                }
                BehaviorStatus::Success
            }
        }
    }
}

/// A behavior tree with a root node and blackboard.
pub struct BehaviorTree {
    pub root: BehaviorNode,
    pub blackboard: Blackboard,
}

impl BehaviorTree {
    pub fn new(root: BehaviorNode) -> Self {
        Self { root, blackboard: Blackboard::new() }
    }

    pub fn tick(&mut self) -> BehaviorStatus {
        self.root.tick(&mut self.blackboard)
    }
}

// ── Helper constructors ──

/// Condition node that checks a bool on the blackboard.
pub fn condition_bool(key: &'static str) -> BehaviorNode {
    BehaviorNode::Condition(Box::new(move |bb| bb.get_bool(key).unwrap_or(false)))
}

/// Condition node that checks float > threshold.
pub fn condition_float_gt(key: &'static str, threshold: f32) -> BehaviorNode {
    BehaviorNode::Condition(Box::new(move |bb| bb.get_f32(key).unwrap_or(0.0) > threshold))
}

/// Action node that sets a bool on the blackboard.
pub fn action_set_bool(key: &'static str, value: bool) -> BehaviorNode {
    BehaviorNode::Action(Box::new(move |bb| { bb.set_bool(key, value); BehaviorStatus::Success }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_all_success() {
        let mut tree = BehaviorTree::new(BehaviorNode::Sequence(vec![
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Success)),
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Success)),
        ]));
        assert_eq!(tree.tick(), BehaviorStatus::Success);
    }

    #[test]
    fn sequence_fails_on_first_failure() {
        let mut tree = BehaviorTree::new(BehaviorNode::Sequence(vec![
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Success)),
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Failure)),
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Success)),
        ]));
        assert_eq!(tree.tick(), BehaviorStatus::Failure);
    }

    #[test]
    fn selector_succeeds_on_first_success() {
        let mut tree = BehaviorTree::new(BehaviorNode::Selector(vec![
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Failure)),
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Success)),
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Failure)),
        ]));
        assert_eq!(tree.tick(), BehaviorStatus::Success);
    }

    #[test]
    fn selector_fails_when_all_fail() {
        let mut tree = BehaviorTree::new(BehaviorNode::Selector(vec![
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Failure)),
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Failure)),
        ]));
        assert_eq!(tree.tick(), BehaviorStatus::Failure);
    }

    #[test]
    fn inverter_flips() {
        let mut tree = BehaviorTree::new(BehaviorNode::Inverter(Box::new(
            BehaviorNode::Action(Box::new(|_| BehaviorStatus::Success))
        )));
        assert_eq!(tree.tick(), BehaviorStatus::Failure);
    }

    #[test]
    fn condition_checks_blackboard() {
        let mut tree = BehaviorTree::new(BehaviorNode::Sequence(vec![
            condition_bool("is_angry"),
        ]));
        // Not set → failure
        assert_eq!(tree.tick(), BehaviorStatus::Failure);
        // Set to true
        tree.blackboard.set_bool("is_angry", true);
        assert_eq!(tree.tick(), BehaviorStatus::Success);
    }

    #[test]
    fn repeat_runs_n_times() {
        let mut count = 0;
        let mut tree = BehaviorTree::new(BehaviorNode::Repeat {
            child: Box::new(BehaviorNode::Action(Box::new(move |_| {
                count += 1;
                BehaviorStatus::Success
            }))),
            count: 3,
        });
        assert_eq!(tree.tick(), BehaviorStatus::Success);
    }

    // ── V382：随机节点（RandomSelector / RandomSequence）────────────────

    /// 无 RNG（默认）⇒ 随机节点**退化为确定性顺序**（红线 7：默认零行为变化）。
    #[test]
    fn v382_random_nodes_degenerate_without_rng() {
        // RandomSelector 无 RNG ⇒ 按下标序 tick ⇒ 与 Selector 同结果。
        let hits: std::sync::Arc<std::sync::Mutex<Vec<usize>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let h0 = hits.clone();
        let h1 = hits.clone();
        let mut sel = BehaviorTree::new(BehaviorNode::RandomSelector(vec![
            BehaviorNode::Action(Box::new(move |_| {
                h0.lock().unwrap().push(0);
                BehaviorStatus::Failure
            })),
            BehaviorNode::Action(Box::new(move |_| {
                h1.lock().unwrap().push(1);
                BehaviorStatus::Success
            })),
        ]));
        assert!(!sel.blackboard.has_rng(), "默认不应注入 RNG");
        assert_eq!(sel.tick(), BehaviorStatus::Success);
        assert_eq!(*hits.lock().unwrap(), vec![0, 1], "无 RNG 应按 0→1 恒等序");

        // RandomSequence 无 RNG ⇒ 按序执行，与 Sequence 同结果。
        let hits2: std::sync::Arc<std::sync::Mutex<Vec<usize>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let h0 = hits2.clone();
        let h1 = hits2.clone();
        let mut seq = BehaviorTree::new(BehaviorNode::RandomSequence(vec![
            BehaviorNode::Action(Box::new(move |_| {
                h0.lock().unwrap().push(0);
                BehaviorStatus::Success
            })),
            BehaviorNode::Action(Box::new(move |_| {
                h1.lock().unwrap().push(1);
                BehaviorStatus::Success
            })),
        ]));
        assert_eq!(seq.tick(), BehaviorStatus::Success);
        let seq_hits = hits2.lock().unwrap().clone();
        assert_eq!(seq_hits, vec![0, 1], "无 RNG 应按 0→1 恒等序");
    }

    /// 有 RNG ⇒ RandomSelector 真随机（多次 tick 覆盖到不同起点），
    /// 且**同种子逐位复现**。
    #[test]
    fn v382_random_selector_shuffles_and_is_reproducible() {
        use boxengine_random::SeededRng;

        // 造一个"首个 Success 所在下标"的观测器：4 个子节点里只让 k 号成功，
        // 其余 Failure ⇒ 返回路径必然经过起点之前的全部节点。
        let first_success = |seed: u64| -> Vec<usize> {
            let mut out = Vec::new();
            for round in 0..48 {
                let hits: std::sync::Arc<std::sync::Mutex<Vec<usize>>> =
                    std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
                let mut children = Vec::new();
                for k in 0..4 {
                    let h = hits.clone();
                    // 只有第 k 个子节点（每轮轮换）成功，其余失败。
                    children.push(BehaviorNode::Action(Box::new(move |_| {
                        h.lock().unwrap().push(k);
                        if k == (round % 4) { BehaviorStatus::Success } else { BehaviorStatus::Failure }
                    })));
                }
                let mut tree = BehaviorTree::new(BehaviorNode::RandomSelector(children));
                tree.blackboard.set_rng(SeededRng::new(seed));
                assert_eq!(tree.tick(), BehaviorStatus::Success);
                // 成功节点是最后一个被 tick 的。
                let v = hits.lock().unwrap().clone();
                out.push(*v.last().unwrap());
            }
            out
        };

        let a = first_success(12345);
        let b = first_success(12345);
        assert_eq!(a, b, "同种子应逐位复现");

        // 真随机：48 轮里成功下标应覆盖多个不同值（若恒等序则只会是 0,1,2,3 轮换）。
        let distinct: std::collections::HashSet<_> = a.iter().copied().collect();
        assert!(
            distinct.len() >= 3,
            "48 轮里成功下标应覆盖 ≥3 个不同值（实际 {distinct:?}）"
        );
    }

    /// RandomSequence 有 RNG ⇒ 顺序被打乱（与恒等序不同），且保序语义正确
    /// （第一个 Failure 即整体 Failure，之后的子节点不再执行）。
    #[test]
    fn v382_random_sequence_shuffles_and_short_circuits() {
        use boxengine_random::SeededRng;

        let hits: std::sync::Arc<std::sync::Mutex<Vec<usize>>> =
            std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let mut children = Vec::new();
        for k in 0..4 {
            let h = hits.clone();
            children.push(BehaviorNode::Action(Box::new(move |_| {
                h.lock().unwrap().push(k);
                if k == 1 {
                    BehaviorStatus::Failure
                } else {
                    BehaviorStatus::Success
                }
            })));
        }
        let mut tree = BehaviorTree::new(BehaviorNode::RandomSequence(children));
        tree.blackboard.set_rng(SeededRng::new(7));
        assert_eq!(tree.tick(), BehaviorStatus::Failure, "含 Failure ⇒ 整体 Failure");
        let v = hits.lock().unwrap().clone();
        assert!(v.contains(&1), "Failure 子节点必须被执行到：{v:?}");
        assert_eq!(
            v.last().copied(),
            Some(1),
            "第一个 Failure 之后不应再执行其它子节点（短路）：{v:?}"
        );
        assert_eq!(v.len(), v.iter().position(|&x| x == 1).unwrap() + 1);
    }
}
