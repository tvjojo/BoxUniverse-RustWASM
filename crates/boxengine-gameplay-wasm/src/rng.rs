//! 确定性随机流 → JS。逐项对应 `boxengine_random::SeededRng`，只加边界便利。

use boxengine_random::SeededRng as Core;
use wasm_bindgen::prelude::*;

/// 确定性随机流（SplitMix64）。同种子在任何平台逐位复现 —— 回放 / 锁步联机的地基。
///
/// 种子按 JS number 传入，取其 IEEE-754 位模式后再做一轮 SplitMix 白化 ——
/// 同一个数在任何引擎里位模式相同，所以 0、1 这类弱种子也没有问题。
/// 走位模式而不是 `as u64`，是为了不让模块带上 `i64.trunc_sat` 指令：
/// wasm-pack 自带的旧 `wasm-opt` 不认它，会拒绝整个模块。
#[wasm_bindgen]
pub struct SeededRng {
    rng: Core,
}

#[wasm_bindgen]
impl SeededRng {
    /// 由种子创建随机流（负数 / NaN / 无穷一律按 0 处理）。
    #[wasm_bindgen(constructor)]
    pub fn new(seed: f64) -> SeededRng {
        SeededRng { rng: Core::new(seed_bits(seed)) }
    }

    /// 派生一条独立子流：各子流互不污染，消费顺序不影响彼此
    /// （掉落 / AI / 波次各拿各的流）。
    pub fn fork(&self, stream_id: f64) -> SeededRng {
        SeededRng { rng: self.rng.fork(seed_bits(stream_id)) }
    }

    /// 均匀 `u32`（取 64 位输出的高半）。
    pub fn next_u32(&mut self) -> u32 {
        self.rng.next_u32()
    }

    /// 均匀 `f32` ∈ [0, 1)（24 位尾数）。
    pub fn next_f32(&mut self) -> f32 {
        self.rng.next_f32()
    }

    /// 均匀 `f64` ∈ [0, 1)（53 位尾数；由一次 64 位输出构造）。
    pub fn next_f64(&mut self) -> f64 {
        (self.rng.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// 以概率 `p` 返回 `true`（`p` 钳制到 0..1）。
    pub fn chance(&mut self, p: f32) -> bool {
        self.rng.bool_chance(p)
    }

    /// 均匀整数 ∈ [low, high]，**含两端**；`low >= high` 时返回 `low`。
    /// 参数与返回值都是 32 位整数（对 JS number 自动取整 / 回绕）。
    pub fn int_in(&mut self, low: i32, high: i32) -> i32 {
        self.rng.i64_in(low as i64, high as i64) as i32
    }

    /// 均匀 `f32` ∈ [low, high)。
    pub fn float_in(&mut self, low: f32, high: f32) -> f32 {
        self.rng.f32_in(low, high)
    }

    /// 均匀下标 ∈ [0, len)；`len == 0` 返回 0。
    pub fn index(&mut self, len: usize) -> usize {
        self.rng.index(len)
    }

    /// 按权重选取下标。权重 ≤ 0 的项永不中；没有正权重时返回 `None`。
    pub fn weighted_pick(&mut self, weights: &[f32]) -> Option<usize> {
        self.rng.weighted_pick(weights)
    }

    /// `0..len` 的均匀随机排列（Fisher–Yates）。
    pub fn shuffle(&mut self, len: usize) -> Vec<u32> {
        let mut items: Vec<u32> = (0..len as u32).collect();
        self.rng.shuffle(&mut items);
        items
    }

    /// 精确的原始状态，返回 `BigInt`（存档用）；用 `from_raw_state` 还原。
    pub fn raw_state(&self) -> u64 {
        self.rng.raw_state()
    }

    /// 按原始状态**逐位**还原（与构造函数不同，这里不做白化）。
    pub fn from_raw_state(state: u64) -> SeededRng {
        SeededRng { rng: Core::from_raw_state(state) }
    }

    /// 随机流的 serde JSON 快照。
    pub fn to_json(&self) -> String {
        serde_json::to_string(&self.rng).unwrap_or_default()
    }

    /// 从 JSON 快照还原；解析失败返回 `None`。
    pub fn from_json(json: &str) -> Option<SeededRng> {
        serde_json::from_str::<Core>(json).ok().map(|rng| SeededRng { rng })
    }
}

/// 种子的 u64 位模式：非有限值（NaN / 无穷）按 0。
fn seed_bits(seed: f64) -> u64 {
    if seed.is_finite() {
        seed.to_bits()
    } else {
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_sequence_and_fork_is_isolated() {
        let mut a = SeededRng::new(42.0);
        let mut b = SeededRng::new(42.0);
        for _ in 0..16 {
            assert_eq!(a.next_u32(), b.next_u32());
            assert_eq!(a.next_f32(), b.next_f32());
        }
        let (mut drops, mut waves) = (SeededRng::new(7.0).fork(1.0), SeededRng::new(7.0).fork(2.0));
        let _ = drops.next_u32();
        let w1 = waves.next_u32();
        let mut waves_again = SeededRng::new(7.0).fork(2.0);
        assert_eq!(waves_again.next_u32(), w1);
    }

    #[test]
    fn weak_and_invalid_seeds_are_accepted() {
        for seed in [0.0, 1.0, -5.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut rng = SeededRng::new(seed);
            assert!((0.0..1.0).contains(&rng.next_f32()));
        }
        assert_eq!(seed_bits(f64::NAN), 0);
        assert_eq!(seed_bits(f64::INFINITY), 0);
        assert_eq!(seed_bits(42.0), 42.0f64.to_bits());
        // 同一个整数种子 ⇒ 同一条流；位模式不同 ⇒ 不同的流。
        assert_eq!(SeededRng::new(7.0).next_u32(), SeededRng::new(7.0).next_u32());
        assert_ne!(SeededRng::new(7.0).next_u32(), SeededRng::new(7.5).next_u32());
    }

    #[test]
    fn int_in_keeps_parity_with_the_rust_api() {
        let mut js = SeededRng::new(11.0);
        let mut core = Core::new(11.0f64.to_bits());
        for (low, high) in [(0, 9), (-5, 5), (i32::MAX - 3, i32::MAX)] {
            assert_eq!(js.int_in(low, high) as i64, core.i64_in(low as i64, high as i64));
        }
    }

    #[test]
    fn state_round_trip_is_bit_exact() {
        let mut rng = SeededRng::new(2026.0);
        let _ = rng.next_u32();
        let state = rng.raw_state();
        let mut restored = SeededRng::from_raw_state(state);
        assert_eq!(rng.next_u32(), restored.next_u32());
        let json = rng.to_json();
        let mut from_json = SeededRng::from_json(&json).unwrap();
        assert_eq!(rng.next_u32(), from_json.next_u32());
        assert!(SeededRng::from_json("{not json").is_none());
    }

    #[test]
    fn ranges_match_their_documented_bounds() {
        let mut rng = SeededRng::new(1.0);
        for _ in 0..1000 {
            let v = rng.int_in(2, 5);
            assert!((2..=5).contains(&v));
            let f = rng.float_in(1.0, 2.0);
            assert!((1.0..2.0).contains(&f));
            assert!((0.0..1.0).contains(&rng.next_f64()));
            assert!((0.0..1.0).contains(&rng.next_f32()));
        }
        assert_eq!(rng.int_in(5, 2), 5, "low >= high 返回 low");
        assert_eq!(rng.index(0), 0);
        assert!(rng.chance(-1.0) == false && rng.chance(2.0));
    }

    #[test]
    fn weighted_pick_ignores_non_positive_and_reports_empty() {
        let mut rng = SeededRng::new(3.0);
        assert_eq!(rng.weighted_pick(&[0.0, 0.0]), None);
        assert_eq!(rng.weighted_pick(&[]), None);
        for _ in 0..200 {
            assert_eq!(rng.weighted_pick(&[0.0, 5.0, -1.0]), Some(1));
        }
    }

    #[test]
    fn shuffle_returns_a_permutation() {
        let mut rng = SeededRng::new(9.0);
        let mut sorted = rng.shuffle(64);
        sorted.sort_unstable();
        assert_eq!(sorted, (0..64).collect::<Vec<u32>>());
        assert_eq!(rng.shuffle(0), Vec::<u32>::new());
    }
}
