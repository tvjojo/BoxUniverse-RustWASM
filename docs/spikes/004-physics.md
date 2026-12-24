# Spike 4 — 自研物理（v1 实施结果）

- 日期：2026-12-02（P0 原型 → v1 实施同一天完成）；**P2-C 扩展 2026-12-09**
- 关联：[ADR-004](../adr/0004-in-house-physics.md)、[计划 §7](../plan/2027-ENGINE-PRODUCT-PLAN.md)
- 代码：
  - `crates/boxengine-physics/src/broadphase.rs`（SAP 宽相）
  - `crates/boxengine-physics/src/contact.rs`（AABB/球/胶囊/平面窄相）
  - `crates/boxengine-physics/src/capsule.rs`（胶囊几何 + 形状查询）
  - `crates/boxengine-physics/src/character.rs`（胶囊角色控制器）
  - `crates/boxengine-physics/src/joint.rs`（平动关节）
  - `crates/boxengine-physics/src/physics_world.rs`（顺序冲量 + split impulse + 关节/事件）
  - `crates/boxengine-physics/tests/test_box_stack.rs`（12 项验收）
  - `crates/boxengine-physics/tests/test_physics_extensions.rs`（P2-C 9 项验收）
- 门（G2-P，W10）：**100 盒堆叠 60s 稳定；1k 盒 ≥30fps；角色控制器上下楼梯；关节/触发器稳定**

## 结论

| 门槛 | 状态 | 数据 |
|---|---|---|
| 100 盒堆叠 60s | ✅ **通过** | 100/100 睡眠，最大速度 0.0000 m/s，最低盒 y=0.4936（穿透 6.4mm ≈ slop） |
| 1k 盒 30fps（物理预算） | ✅ **通过** | release **3.9ms/步**（2623 流形 / 2623 接触点，强制全清醒）；预算 16ms，裕量 4.1× |
| 角色控制器上下楼梯 | ✅ **通过（P2-C6）** | 6×0.25m 楼梯走到 x=2.75 / y=2.21、贴地；20° 平面斜坡爬到 y=3.73；跳跃峰值 1.70m |
| 摆锤/门/滑块关节 | ✅ **通过（P2-C8）** | distance 摆锤全程保持 2m 半径；slider 门到达 +1.33m（限位 1.4）；fixed_at 断裂事件 1 次 |
| 触发器/射线 | ✅ **通过（P2-C7）** | 滑门触发 Enter（body id → `door`）；射线命中门 5.94m、返回 body id |

**判定**：按用户选择执行方案 A（自研补齐）。堆叠、性能、角色、关节四项已达标，
**不触发 Rapier 切换**；剩余风险是 OBB 旋转/角动力学与 WASM 端 1k 盒复测。

## v1 实测

测试命令：

```powershell
cargo test -p boxengine-physics --test test_box_stack
cargo test --release -p boxengine-physics --test test_box_stack thousand_boxes -- --nocapture
```

| 场景 | 结果 | 测试 |
|---|---|---|
| 单球 vs 静态盒地面 | ✅ 稳定在 y≈0.5，并进入睡眠 | `single_sphere_rests_on_ground` |
| 单球 vs 平面碰撞体 | ✅ 稳定在 y≈0.5 | `sphere_rests_on_plane_collider` |
| 单盒 vs 地面 | ✅ 稳定在 y≈0.5 | `box_rests_on_ground` |
| 重叠双球分离 | ✅ 距离增大 >0.1 | `sphere_sphere_contact_separates_overlapping_pair` |
| **12 球堆叠** | ✅ 全部在地面之上且停止运动（P0 时穿到 y=-12.25） | `sphere_pile_stability` |
| **100 盒堆叠 60s** | ✅ 100/100 睡眠，无穿地/弹飞 | `box_stack_100_settles_and_sleeps` |
| 摩擦 | ✅ 5 m/s 滑动的盒子 2s 内停下（<0.2 m/s） | `friction_stops_a_sliding_box` |
| 恢复系数 | ✅ e=0.8 的球反弹峰值 >1.2m | `restitution_makes_sphere_bounce` |
| 射线检测 | ✅ 命中距离/法线正确 | `raycast_hits_ground_and_reports_normal` |
| 句柄失效 | ✅ 删除后查询/重复删除均安全 | `removing_a_body_invalidates_its_handles` |
| 确定性 | ✅ 同输入逐位相同 | `solver_is_deterministic_for_identical_input` |
| 1k 盒预算 | ✅ release 3.9ms；debug 23.3ms | `thousand_boxes_step_budget` |
| **浏览器内 100 盒 demo** | ✅ 101 刚体、100/100 睡眠、底盒 y=0.495、184 色、绘制 <0.1ms | `js/e2e/rust-demos.spec.ts` + `examples/rust/physics-stack.html` |

### P2-C 扩展实测（2026-12-09）

| 场景 | 结果 | 测试 |
|---|---|---|
| 胶囊 vs 球/盒/平面/胶囊 | ✅ 法线/深度/接触点正确 | `capsule.rs` 4 项 |
| 动态胶囊落地 | ✅ y=0.70、进入睡眠 | `dynamic_capsule_rests_on_ground` |
| 角色落地/楼梯/斜坡/墙体/跳跃 | ✅ 5 项全过 | `character.rs` 5 项 |
| 射线命中胶囊 | ✅ 距离 2.5、法线 +X、body id 正确 | `raycast_hits_capsule_and_reports_body` |
| fixed/hinge/ball 锚点 | ✅ 保持初始相对位置 | `fixed_joint_preserves_relative_offset`、`ball_socket_and_hinge_pin_translation` |
| slider 限位 | ✅ +X 行程限制 0.5、垂直漂移 <0.02 | `slider_moves_along_axis_and_respects_limits` |
| distance 摆锤 | ✅ 240 帧半径误差 <0.08、摆到最低点 | `distance_joint_pendulum_stays_on_radius` |
| 关节断裂 | ✅ 反力 > 阈值后禁用并上报 1 次 | `joint_breaking_force_disables_constraint` |
| 触发器 Enter/Stay/Exit | ✅ 帧级三态 + Exit | `trigger_events_enter_stay_exit` |
| 碰撞 `started` | ✅ 首次接触标记一次 | `collision_events_report_started_once` |
| 浏览器角色 demo | ✅ 楼梯 (2.75, 2.21)、跳跃峰值 1.70、斜坡 y=3.73、41.4% 前景 | `physics-character.html` e2e |
| 浏览器关节 demo | ✅ 门 x=5.33、射线 `door`@5.94、86 条触发事件、断裂 1 次、hinge 锚定 (8,5,0) | `physics-joints.html` e2e |

debug / release 差异（1k 盒、2623 流形）：

| 构建 | 平均步耗时 | 预算 |
|---|---|---|
| release | **3.888 ms** | 16 ms |
| debug | **23.253 ms** | 33 ms（CI 用） |

## 实现要点

1. **宽相**：sweep-and-prune（X 轴排序扫描，Y/Z 过滤），输出排序去重的候选对。
2. **窄相**：球-球、盒-盒（AABB）、球-盒、平面-球、平面-盒。
3. **求解器**：顺序冲量，10 次迭代，交替正/反扫描；堆叠按高度自上而下排序。
4. **热启动**：按 `(body_a, body_b)` 缓存法向/双切向累积冲量，跨帧复用。
5. **摩擦**：库仑锥，两个确定性切向；组合系数 `sqrt(fa·fb)`。
6. **恢复系数**：仅当接近速度 >1 m/s 时生效，避免静止堆叠抖动。
7. **位置修正**：**split impulse**（伪速度），不把修正能量注入真实速度。
   P0 的"下方球被压进地面"根因（单次 50% 位置修正）已消除。
8. **睡眠**：线速度 <0.08 m/s 持续 0.5s 后休眠；被快速运动体接触时唤醒。
9. **性能**：求解阶段按槽位索引访问，迭代内零 HashMap 查找；1k 盒 3.9ms。
10. **胶囊（P2-C1）**：Y 轴胶囊 vs 球/盒（Minkowski 扩展 AABB）/平面/胶囊，
    统一在 `capsule.rs`；窄相与角色扫掠共用。
11. **角色控制器（P2-C6）**：水平扫掠 + 6 次滑动迭代；台阶先抬升再扫掠，
    抬升点做重叠检测；垂直方向重力 + 地面吸附；20° 斜坡按 `max_slope_cos`
    分类，沿斜面滑动。盒体用扩展 AABB 精确求 TOI，球/胶囊保守推进。
12. **关节（P2-C8）**：平动自由度顺序冲量 + Baumgarte 偏置 + warm start；
    每个子步后再做 3 次位置投影。slider 的轴向限位使用单边累积冲量，
    超限时钳制。反力 = 累积冲量长度 / dt，超过 `breaking_force` 时禁用关节
    并写入 `JointBreakEvent`。
13. **事件（P2-C7）**：触发器对保留流形但跳过求解；每帧汇总 Enter/Stay/Exit
    并按 body id 排序，保证确定性。碰撞事件携带 `started` 与 `is_trigger`。
    射线新增胶囊解析求交，命中结果携带 body id。

## 浏览器集成（P1）

- Rust 场景渲染器直接消费物理体位置：`examples/rust/physics-stack.html` 生成
  10×10 盒塔 + 静态地面，`BoxEngineWasm::add_physics_body` 按缩放推导 AABB。
- Playwright 实测（Edge / WebKit WebGL）：101 刚体、**100/100 睡眠**、
  底盒 **y = 0.495**、顶盒 y = 9.445、184 种颜色、前景 50.6%、绘制 **<0.1ms**。
- 该测试同时验证：JS 不触碰 `gl.*`、相机矩阵、场景实例重建、物理→渲染同步。

## 仍然存在的边界（**不要**当成已实现）

- ❌ **盒体不旋转**：v1 是轴对齐 AABB 受控子集，没有 OBB/力矩/翻滚。
  因此"斜塔""倾倒"不会正确表现；多点流形在引入旋转后需要恢复。
- ❌ **无角动力学**：关节只求解平动自由度。hinge/ball 表现为锚点平动锁定
  （不会摆转）；slider 只允许单轴平移 + 限位。distance 用于摆锤/链条。
- ❌ **圆柱无窄相**：`Collider::cylinder` 仍被宽相找到但窄相跳过，引擎绑定
  用 AABB 近似。
- ❌ **无连续碰撞检测（CCD）**：高速小物体仍可能隧穿。
- ⚠️ **斜坡物理**：角色控制器支持任意解析平面；普通刚体仍只有水平面
  `Collider::plane` 与 AABB，斜面上的箱体不会自然下滑/翻滚。
- ⚠️ **1000 盒 3.9ms 是宿主机 release 数据**，浏览器/WASM 需在后续基准页复测。

## P0 根因（保留作历史）

- 窄相只匹配 `(Sphere, Sphere)`，盒体完全无碰撞。
- 单次顺序求解、动态体只获 50% 位置修正 → 上方体把下方体压进地面。
- 无摩擦、无接触缓存、无迭代、无睡眠、无宽相（O(n²)）。

以上五项均已在 v1 中替换；P0 的两个 `#[ignore]` 门槛测试已改为正式验收并通过。

## 决策

1. **继续自研**（方案 A），不切 Rapier。
2. P2-C 已完成角色控制器、触发器/射线、平动关节；后续（W10 前）：
   - OBB 旋转 + 惯性张量 + 多点流形 + 角自由度关节；
   - 浏览器端 1k 盒基准页，验证 WASM 性能。
3. **W10 复评**：若 OBB 稳定性未达标，仍按 ADR-004 切 Rapier，
   `PhysicsWorld` 对外 API 不变。
