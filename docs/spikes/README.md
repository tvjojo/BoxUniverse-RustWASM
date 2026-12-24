# Spike 报告

P0（W1–W2）要求用**可运行的证据**回答四个架构问题，而不是用文档回答。
每份报告都必须给出：问题、实测数据、根因、决策、残留风险。

| # | 报告 | 问题 | 结论 |
|---|---|---|---|
| 1 | [批量边界](001-boundary.md) | JS↔Rust 逐属性调用会不会拖垮性能？ | ✅ **通过**：release 0.208ms / 10k（门槛 1.5ms，裕量 7.2×） |
| 2 | [wgpu WebGPU](002-wgpu-webgpu.md) | Rust/wgpu 能否驱动 WebGPU？ | ✅ **编译层通过**：宿主 + wasm32 均可编译，6 项测试通过 |
| 3 | [wgpu WebGL2](003-wgpu-webgl2.md) | wgpu 的 `webgl` 后端可用吗？ | ⚠️ **编译通过、运行未验证**；P0 交付走 `web-sys` 后备（已在浏览器验证） |
| 4 | [物理 v1](004-physics.md) | 自研物理能做稳定堆叠吗？ | ✅ **堆叠/性能达标**：100 盒全部睡眠；1k 盒 release 3.9ms/步；角色控制器与 OBB 未实现 |
| 5 | [WebGPU XR](005-webgpu-xr.md) | WebGPU 能否用于 v1.0 XR？ | 🧪 **预研完成、不承诺生产**：官方 `XRGPUBinding` 流程可行，但 JS `GPUTexture` ↔ Rust `wgpu::Texture` 无稳定零拷贝导入；v1.0 继续 WebGL2 XR |

## 对计划决策门的影响

| 门 | 时间 | 结论 |
|---|---|---|
| **G0 边界项** | W2 | **通过**，不触发「变换图回 JS」降级 |
| **G0 wgpu 项** | W2 | 路径 B（web-sys）已验证并用于交付；路径 A（wgpu GL）编译通过，运行验证留到 P1 |
| **G2-P 物理项** | W10 | **堆叠/性能已通过**（方案 A）；剩余风险为角色控制器与 OBB 旋转，未达标仍按 ADR-004 切 Rapier |

## 证据如何被 CI 强制

- 报告中的结论对应**具体的测试文件**，测试跑不过 CI 就红。
- `capability-matrix.json` 引用这些报告与测试，文件消失即校验失败。
- 未达标的门槛用 `#[ignore = "..."]` 保留在代码里，`cargo test -- --ignored` 可随时复跑，
  且 CI 输出中始终显示为 `ignored` 而不是被删除。
