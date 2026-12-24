//! > **Ported from BoxUniverse** (`boxuniverse-random`, Apache-2.0, same authors), 2026-12-13.
//! > Source logic is copied verbatim. Changes: crate paths rewritten (`boxuniverse_random` → `boxengine_random`).
//! > Porting rules: `docs/plan/2026-12-WEB-PORT-AND-MCP.md` §3.2.

//! 确定性种子流 RNG（批AWK #U-17，2026-10-24）。
//!
//! D2 式随机地牢/词缀生成、联机 StateSync 确定性的公共地基：**同种子逐位
//! 复现**的整数流 + [`SeededRng::fork`] 子流（互不污染——掉落/AI/波次各拿
//! 各的流，消费顺序不影响彼此）+ serde 序列化（存档/网络快照可携）。
//!
//! 算法选型：**SplitMix64**（Steele–Lea–Douce）——4 行状态转移、无表、
//! 全 64 位输出，作为种子流/子流发生器的标准选择（其自身就是 PCG 系的
//! 推荐种子器）。分布层：均匀整数（Lemire 无偏拒绝法）、f32/区间/加权
//! 选取/洗牌。**非密码学安全**（文档明示）。
//!
//! # Example
//! ```
//! use boxengine_random::SeededRng;
//!
//! let mut a = SeededRng::new(42);
//! let mut b = SeededRng::new(42);
//! assert_eq!(a.next_u64(), b.next_u64(), "同种子逐位复现");
//!
//! let (mut drops, mut waves) = (SeededRng::new(7).fork(1), SeededRng::new(7).fork(2));
//! let _ = drops.next_u32();
//! // waves 的流不受 drops 消费影响（fork 已分离）。
//! let w1 = waves.next_u32();
//! let mut waves2 = SeededRng::new(7).fork(2);
//! assert_eq!(waves2.next_u32(), w1);
//! ```

use serde::{Deserialize, Serialize};

/// SplitMix64 状态（64 位，全状态可序列化）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SeededRng {
    state: u64,
}

impl SeededRng {
    /// 由任意 64 位种子构建（种子先经一轮 splitmix 白化，防弱种子）。
    pub fn new(seed: u64) -> Self {
        Self { state: split_mix64_mix(seed) }
    }

    /// 派生子流：`state' = splitmix(state ^ splitmix(stream_id))`。
    ///
    /// 同一父种子的不同 `stream_id` 产生互不污染的独立流——掉落/AI/波次
    /// 各持一条，任何一条的消费节奏不影响其余各条（同存档重放的前提）。
    pub fn fork(&self, stream_id: u64) -> Self {
        Self { state: split_mix64_mix(self.state ^ split_mix64_mix(stream_id)) }
    }

    /// 下一个 64 位均匀随机数。
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        split_mix64_mix(self.state)
    }

    /// 下一个 32 位均匀随机数（取 64 位输出高半）。
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// 下一个 f32 ∈ [0, 1)：24 位尾数均匀采样。
    pub fn next_f32(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 * (1.0 / (1u64 << 24) as f32)
    }

    /// f32 ∈ [0, 1) 概率的布尔事件。
    pub fn bool_chance(&mut self, p: f32) -> bool {
        self.next_f32() < p.clamp(0.0, 1.0)
    }

    /// 均匀整数 ∈ [low, high]（含两端）。`low > high` 时返回 `low`
    /// （契约：调用方保证区间，防御性不 panic——地牢生成是长跑链路）。
    pub fn i64_in(&mut self, low: i64, high: i64) -> i64 {
        if low >= high {
            return low;
        }
        let span = (high - low + 1) as u64;
        low + self.below_u64(span) as i64
    }

    /// f32 ∈ [low, high)。
    pub fn f32_in(&mut self, low: f32, high: f32) -> f32 {
        if !(high > low) {
            return low;
        }
        low + self.next_f32() * (high - low)
    }

    /// 均匀 `u64 ∈ [0, n)`（Lemire 无偏拒绝法——无模偏差）。
    fn below_u64(&mut self, n: u64) -> u64 {
        debug_assert!(n > 0);
        if n == 0 {
            return 0;
        }
        let mut x = self.next_u64();
        let mut m = (x as u128) * (n as u128);
        let mut l = m as u64;
        if l < n {
            let t = n.wrapping_neg() % n;
            while l < t {
                x = self.next_u64();
                m = (x as u128) * (n as u128);
                l = m as u64;
            }
        }
        (m >> 64) as u64
    }

    /// 均匀 `usize ∈ [0, len)`；`len == 0` 返回 0（防御性）。
    pub fn index(&mut self, len: usize) -> usize {
        if len == 0 {
            return 0;
        }
        self.below_u64(len as u64) as usize
    }

    /// 按权重选取 `items` 的下标（权重 ≤0 的项永不中；全零权重返回 None）。
    /// 洞洞枪法：前缀和 + 总权重单次采样，O(n)。
    pub fn weighted_pick(&mut self, weights: &[f32]) -> Option<usize> {
        let total: f32 = weights.iter().filter(|w| **w > 0.0).sum();
        if total <= 0.0 {
            return None;
        }
        let mut roll = self.next_f32() * total;
        for (i, w) in weights.iter().enumerate() {
            if *w <= 0.0 {
                continue;
            }
            roll -= *w;
            if roll < 0.0 {
                return Some(i);
            }
        }
        // 浮点边缘兜底：最后一个正权重项。
        weights.iter().rposition(|w| *w > 0.0)
    }

    /// Fisher–Yates 就地洗牌（O(n)，均匀分布）。
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.index(i + 1);
            items.swap(i, j);
        }
    }

    // ── 需求单签名别名（#U-17 单 §3 API 形状逐名对齐，2026-10-24）──────

    /// 需求单签名：`range(min, max)` —— [`Self::i64_in`] 的别名（含两端）。
    pub fn range(&mut self, min: i64, max: i64) -> i64 {
        self.i64_in(min, max)
    }

    /// 需求单签名：`weighted(&[f32]) -> usize` —— [`Self::weighted_pick`] 的
    /// 掉落表形态（权重和 ≤ 0 返 0；需判定"无有效项"用 `weighted_pick`）。
    pub fn weighted(&mut self, weights: &[f32]) -> usize {
        self.weighted_pick(weights).unwrap_or(0)
    }

    /// 需求单签名：`state()` —— 本类型自身即 serde 可携状态（Clone + 双向
    /// serde），返快照副本；续播用 `SeededRng::from_state(&s)` 或直接 Clone。
    pub fn state(&self) -> Self {
        *self
    }

    /// 需求单签名：`from_state(s)` —— 从 [`Self::state`] 快照恢复（续播
    /// 逐位一致；serde 反序列化路径等价）。
    pub fn from_state(s: &Self) -> Self {
        *s
    }

    /// V381：原始状态 u64（外部只读暴露，供 Lua/存档字符串化）。
    ///
    /// 与 [`Self::state`] 的区别：`state()` 返回类型化快照（可直接
    /// `from_state` 还原）；本方法给**跨语言/字符串**场景（Lua `random.state()`）
    /// 一个可格式化的 u64。
    pub fn raw_state(&self) -> u64 {
        self.state
    }

    /// V381：从 [`Self::raw_state`] 的 u64 直接还原（**不再白化**——与
    /// [`Self::new`] 不同，这里是快照恢复，必须逐位还原）。
    pub fn from_raw_state(state: u64) -> Self {
        Self { state }
    }
}

impl Default for SeededRng {
    fn default() -> Self {
        Self::new(0)
    }
}

/// SplitMix64 终函数（state → 输出，不推进状态）。
fn split_mix64_mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 同种子逐位复现（D2 重玩性地基的第一判据）。
    #[test]
    fn awk17_same_seed_bitwise_reproducible() {
        let mut a = SeededRng::new(42);
        let mut b = SeededRng::new(42);
        for _ in 0..1000 {
            assert_eq!(a.next_u64(), b.next_u64());
        }
        // 混合分布也复现。
        let mut c = SeededRng::new(42);
        let mut d = SeededRng::new(42);
        for _ in 0..200 {
            assert_eq!(c.next_f32(), d.next_f32());
            assert_eq!(c.i64_in(1, 6), d.i64_in(1, 6));
            assert_eq!(c.next_u32(), d.next_u32());
        }
        // 不同种子必须发散（弱种子检测：0/1 也应不同流）。
        assert_ne!(SeededRng::new(0).next_u64(), SeededRng::new(1).next_u64());
    }

    /// fork 子流互不污染：一条流的消费不影响其余流。
    #[test]
    fn awk17_fork_streams_independent() {
        let parent = SeededRng::new(7);
        let mut drops = parent.fork(1);
        let mut waves = parent.fork(2);
        let mut waves_golden = parent.fork(2);

        let w_golden: Vec<u32> = (0..10).map(|_| waves_golden.next_u32()).collect();

        // drops 大量消费后，waves 仍逐位等于其金标。
        for _ in 0..100 {
            let _ = drops.next_u32();
        }
        for expected in w_golden {
            assert_eq!(waves.next_u32(), expected, "waves 流不应受 drops 消费影响");
        }
        // fork 与父流也不同。
        assert_ne!(parent.fork(1).next_u64(), SeededRng::new(7).next_u64());
    }

    /// 需求单签名别名：range/weighted/state/from_state 与主 API 等价。
    #[test]
    fn awk17_requirement_signatures_alias() {
        let mut a = SeededRng::new(99);
        let mut b = SeededRng::new(99);
        for _ in 0..100 {
            assert_eq!(a.range(1, 6), b.i64_in(1, 6), "range ≡ i64_in");
        }
        assert_eq!(a.weighted(&[1.0, 1.0]), b.weighted_pick(&[1.0, 1.0]).unwrap());
        assert_eq!(a.weighted(&[0.0]), 0, "无有效权重契约：返 0");
        // state/from_state：快照恢复续播一致。
        for _ in 0..10 {
            let _ = a.next_u64();
        }
        let snap = a.state();
        let mut restored = SeededRng::from_state(&snap);
        for _ in 0..50 {
            assert_eq!(a.next_u64(), restored.next_u64(), "from_state 续播逐位一致");
        }
    }

    /// serde round-trip：序列化状态恢复后继续逐位一致（存档/快照可携）。
    #[test]
    fn awk17_serde_roundtrip_resumes_stream() {
        let mut rng = SeededRng::new(12345);
        for _ in 0..10 {
            let _ = rng.next_u64();
        }
        let json = serde_json::to_string(&rng).unwrap();
        let mut restored: SeededRng = serde_json::from_str(&json).unwrap();
        for _ in 0..100 {
            assert_eq!(rng.next_u64(), restored.next_u64(), "恢复后须逐位一致");
        }
    }

    /// 分布层契约：区间/概率/加权/洗牌。
    #[test]
    fn awk17_distributions_contract() {
        let mut rng = SeededRng::new(9);
        // 区间含两端且不越界。
        for _ in 0..5000 {
            let v = rng.i64_in(1, 6);
            assert!((1..=6).contains(&v), "骰子面越界：{v}");
        }
        // f32_in 边界。
        for _ in 0..1000 {
            let v = rng.f32_in(2.5, 3.5);
            assert!((2.5..3.5).contains(&v));
        }
        // 概率：p=1 恒真、p=0 恒假。
        assert!(rng.bool_chance(1.0));
        assert!(!rng.bool_chance(0.0));
        // 加权：零权重项永不中，单权重项恒中。
        assert_eq!(rng.weighted_pick(&[0.0, 1.0, 0.0]), Some(1));
        assert_eq!(rng.weighted_pick(&[0.0, 0.0]), None);
        assert_eq!(rng.weighted_pick(&[]), None);
        // 统计烟测（宽松）：1000 次 [1,3] 权重 (1,1,1) 三项都应出现。
        let mut seen = [false; 3];
        for _ in 0..1000 {
            let i = rng.weighted_pick(&[1.0, 1.0, 1.0]).unwrap();
            seen[i] = true;
        }
        assert!(seen.iter().all(|&s| s), "均匀加权 1000 次三项应全覆盖");
        // 洗牌：保持元素集合不变。
        let mut v: Vec<u32> = (0..64).collect();
        rng.shuffle(&mut v);
        let mut sorted = v.clone();
        sorted.sort_unstable();
        assert_eq!(sorted, (0..64).collect::<Vec<u32>>());
        assert_ne!(v, sorted, "64 元素洗牌后原序概率 ~1/64!，判发散");
        // 防御性：空区间/空切片不 panic。
        assert_eq!(rng.i64_in(5, 5), 5);
        assert_eq!(rng.index(0), 0);
    }
}
