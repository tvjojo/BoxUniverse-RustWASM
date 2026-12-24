//! # BoxEngine Gameplay（WASM）
//!
//! 把从 BoxUniverse 移植来的玩法 crate（见 `docs/plan/2026-12-WEB-PORT-AND-MCP.md`）
//! 暴露给 JavaScript：
//!
//! | JS 类 | Rust crate | 用途 |
//! |---|---|---|
//! | `SeededRng` | `boxengine-random` | 确定性随机流（同种子逐位复现）+ fork 子流 |
//! | `Localization` | `boxengine-localization` | 多语言字符串表 + `{var}` 插值 |
//! | `BehaviorTree` / `EnemyAi` / `Eqs` / `Perception` | `boxengine-ai` | 数据驱动行为树 / 战术状态机 / 环境查询 / 感知 |
//! | `Tilemap` / `ChunkedTilemap` | `boxengine-tilemap` | 瓦片地图、规则瓦片、blob 过渡、分块流式加载 |
//! | `Physics2d` | `boxengine-physics2d` | 2D 刚体 / 碰撞体 / 关节 / 触发器 |
//! | `NavGrid` / `FlowField` / `NavMesh` / `TiledNav` / `Crowd` | `boxengine-nav` | 网格 A* / 流场 / 三角面导航网格 / 分瓦片大地图 / 群体 |
//! | `Squads` | `boxengine-ai` | 多小队：成员 / 指令 / 队形 |
//! | `TileBatch` | `boxengine-tilemap` | 脏矩形 + 视口合批（输出渲染输入，不绘制） |
//! | `Bvh` | `boxengine-bvh` | SAH BVH：AABB 查询 / 最近射线 / 重叠对 |
//!
//! 本 crate 构建成**独立**的 `gameplay-pkg/`，不进入有体积预算的核心 `pkg/`；
//! 两个 wasm 模块之间不共享 Rust 类型，数值一律经 JS 以 TypedArray 往来。
//! 约定：数组参数 / 返回值都是扁平 TypedArray（文档逐项标明布局）；
//! 找不到 / 不适用时返回 `None`（JS 侧为 `undefined`）而不是 panic。

use wasm_bindgen::prelude::*;

pub mod batch;
pub mod behavior;
pub mod i18n;
pub mod nav;
pub mod physics2d;
pub mod rng;
pub mod spatial;
pub mod squad;
pub mod tilemap;

pub use batch::TileBatch;
pub use behavior::{BehaviorTree, EnemyAi, Eqs, Perception};
pub use i18n::Localization;
pub use nav::{Crowd, FlowField, NavGrid, NavMesh, TiledNav};
pub use physics2d::Physics2d;
pub use squad::Squads;
pub use rng::SeededRng;
pub use spatial::Bvh;
pub use tilemap::{ChunkedTilemap, Tilemap};

/// 安装 panic hook：Rust panic 以可读形式出现在浏览器控制台。
#[wasm_bindgen(start)]
pub fn init_panic_hook() {
    console_error_panic_hook::set_once();
}
