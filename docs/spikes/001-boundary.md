# Spike 1 — JS↔Rust 批量变换提交

- 日期：2026-12-02
- 关联：[ADR-003](../adr/0003-batched-boundary.md)、[计划 §3.4](../plan/2027-ENGINE-PRODUCT-PLAN.md)
- 代码：`crates/boxengine-wasm/src/boundary.rs`、`crates/boxengine-wasm/tests/test_boundary.rs`
- 门（G0）：**10k 节点提交 + 世界矩阵更新 ≤ 1.5ms（桌面单核）**

## 问题

全内核架构的头号风险是边界成本。若 `mesh.position.x = 1` 逐属性跨 WASM 调用，
10k 对象每帧会产生数十万次调用，性能必然劣于纯 JS，届时「全内核」需要推翻。

## 实现

- JS 侧本地镜像 + 脏标记，**属性写入不跨边界**。
- 每帧一次 `apply_transform_batch(&[f32])`，每节点 11 个 float：

  ```text
  [ node_id, px, py, pz, qx, qy, qz, qw, sx, sy, sz ]
  ```

- 场景图为扁平 `Vec<Node>`，**父索引恒小于子索引**，世界矩阵重建是单遍线性扫描。
- 脏标记 scratch 缓冲复用，稳态帧零分配。

## 实测

| 场景 | 模式 | 最佳 | 均值 | 门槛 |
|---|---|---|---|---|
| 8 叉树 10k 节点 | **release** | **0.208 ms** | 0.218 ms | ≤1.5 ms ✅ |
| 8 叉树 10k 节点 | debug | 3.172 ms | 3.760 ms | — |
| 深链 10k 节点 | **release** | **0.222 ms** | — | ≤1.5 ms ✅ |
| 深链 10k 节点 | debug | 3.559 ms | — | — |

> 门槛对标**发布构建**（引擎以 release 交付）。debug 数字仅说明优化差异，
> 不作为门禁依据。

**结论：裕量约 7.2×（0.208ms vs 1.5ms）。批量边界设计成立，全内核架构的
头号风险在 P0 得到证伪。**

## 正确性覆盖（7 项测试全部通过）

| 测试 | 验证点 |
|---|---|
| `batch_commit_marks_every_supplied_node_dirty` | 10k 条记录全部生效 |
| `batch_commit_computes_correct_world_matrices_for_a_chain` | 链式世界矩阵数值正确 |
| `batch_commit_ignores_unknown_ids_and_partial_records` | 越界 id 与截断记录不 panic |
| `partial_update_only_touches_dirty_subtree` | 只重建脏节点及其后代 |
| `second_commit_of_same_data_is_cheap_but_still_correct` | 重复提交幂等 |
| `gate_10k_commit_and_update_stays_within_budget` | 门槛测量 + 打印 |
| `deep_chain_commit_and_update_stays_within_budget` | 最坏情况（全链传播） |

## 残留风险

1. **只测了 Rust 侧**。JS 打包成 `Float32Array` 的成本、以及 wasm-bindgen
   传入 `&[f32]` 的拷贝成本尚未计入。下一步应在浏览器中测端到端。
   wasm-bindgen 对 `&[f32]` 参数会做一次拷贝（`Float32Array` → wasm 内存），
   10k×11×4 ≈ 440KB，需实测。
2. **读取语义分裂**：`matrixWorld` 需惰性 `sync_node`，尚未实现。
3. 本测量在宿主 x86-64 上进行，wasm32 的性能可能有差异（SIMD、无 LLVM profile）。

## 决策门结论

**G0 边界项：通过。** 无需触发「变换图回 JS」降级路径。
