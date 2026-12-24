//! > **Ported from BoxUniverse** (`boxuniverse-ai-game`, Apache-2.0, same authors), 2026-12-13.
//! > Source logic is copied verbatim. Changes: crate paths rewritten (`boxuniverse_ai_game` → `boxengine_ai`, `boxuniverse_random` → `boxengine_random`), math types pointed at `glam` (upstream re-exports the same glam 0.29 types).
//! > Porting rules: `docs/plan/2026-12-WEB-PORT-AND-MCP.md` §3.2.

//! # BoxUniverse AI Game
//!
//! Game-specific AI for FPS games:
//! - Behavior tree with composable nodes
//! - Perception system (sight, hearing, memory)
//! - Tactical AI (patrol, chase, combat, cover, flee)
//! - Squad coordination

#![allow(missing_docs)]
#![forbid(unsafe_code)]

pub mod behavior_tree;
pub mod bt_data;
pub mod eqs;
pub mod perception;
pub mod tactical;
pub mod squad;

pub use behavior_tree::{BehaviorNode, BehaviorStatus, BehaviorTree, Blackboard};
pub use eqs::{CircleObstacle, EqMode, EqQuery, ScoredPoint};
pub use perception::{PerceptionConfig, PerceptionState, ThreatInfo};
pub use tactical::{EnemyAI, EnemyState, TacticalAction};
pub use squad::{Squad, SquadCommand, SquadManager};
