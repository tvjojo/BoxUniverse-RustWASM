//! V112-406：数据驱动行为树定义（`DataNode`）+ 编译器（→ 闭包树 `BehaviorNode`）。
//!
//! **为什么存在**：`BehaviorNode` 的 Condition/Action 是闭包——不可序列化、
//! 不可从 UI 创作。旧编辑器模块（apps/editor behavior_tree_editor，V73 判
//! SUPERSEDED）正是死于此：树没有数据层，UI 编辑没有落点。本模块补上数据层：
//! 有限动作/条件词汇表（与 runtime AiSystem 的黑板约定词对齐）+ serde 往返
//! + 编译到闭包树。**这是未来行为树编辑器的地基**（UI 面板直接编辑
//! `DataNode` 树 → JSON 随场景保存 → 编译执行），评估详见
//! `BEHAVIOR_TREE_EVALUATION.md`。
//!
//! 词汇表（V1）：动作只覆盖移动意图（AiSystem 约定：树写 `move_target`，
//! 系统消费），条件只读黑板标量。扩展词汇=加枚举变体（尾追加）。
//!
//! **配方：等待动画播完**（Sequence 内）：
//! `[RequestAnimation{clip}, Inverter(Condition(BoolTrue{key:"anim_busy"}))]`
//! —— RequestAnimation 置请求，宿主切剪辑并按时长写 `anim_busy=true`，
//! 播完由 `update_anim_busy` 清除，Inverter 在忙碌期阻塞分支。

use crate::behavior_tree::{BehaviorNode, BehaviorStatus, Blackboard};
use serde::{Deserialize, Serialize};

/// 数据驱动节点（可序列化、可 UI 编辑）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DataNode {
    /// 顺序：依次执行，首个失败即失败。
    Sequence(Vec<DataNode>),
    /// 选择：依次执行，首个成功即成功。
    Selector(Vec<DataNode>),
    /// 反转子节点结果。
    Inverter(Box<DataNode>),
    /// 条件：黑板查询。
    Condition(DataCond),
    /// 动作：移动意图词汇表。
    Action(DataAction),
}

/// 条件词汇（黑板标量查询）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DataCond {
    /// `can_see_target` 为真。
    CanSeeTarget,
    /// `key` 存在且 > value。
    F32Gt { key: String, value: f32 },
    /// `key` 存在且 < value。
    F32Lt { key: String, value: f32 },
    /// `key` 为真。
    BoolTrue { key: String },
}

/// 动作词汇（移动意图；与 AiSystem 黑板约定对齐）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum DataAction {
    /// move_target = target_pos（追击）。
    MoveToTarget,
    /// move_target = self_pos + normalize(self-target)×distance（逃跑）。
    FleeFromTarget { distance: f32 },
    /// move_target = 固定点（巡逻锚点；guard 由系统级 waypoints 接管）。
    MoveToPoint { point: [f32; 3] },
    /// 清除移动意图（原地；move_arrived=true）。
    Halt,
    /// V113-409：置黑板布尔旗标（自定义状态机词汇；尾追加保 serde 兼容）。
    SetBool { key: String, value: bool },
    /// V114-411：等待 N 秒（Running 阻塞分支；闭包持剩余时间——
    /// v1 无复位语义：分支被重新进入时**不**重置计时，作者须知）。
    /// V116-422 勘误：runner 模拟为固定 60Hz timestep（FIXED_SIMULATION_HZ），
    /// 此处 60Hz 折算在 runner **精确**；仅编辑器 Play（可变帧）有偏差。
    Wait { secs: f32 },
    /// V115-415：请求播放剪辑（置黑板 anim_request；系统级消费）。
    RequestAnimation { clip: String },
    /// V117-423：转身面向目标（置黑板 face_request；AiSystem 收集时
    /// 就地计算方向，宿主施加绕 Y 旋转）。
    FaceTarget,
}

impl DataNode {
    /// 编译为运行时闭包树。未知黑板键按"不满足/不动"处理（与手写树同语义）。
    pub fn compile(&self) -> BehaviorNode {
        match self {
            DataNode::Sequence(children) => {
                BehaviorNode::Sequence(children.iter().map(|c| c.compile()).collect())
            }
            DataNode::Selector(children) => {
                BehaviorNode::Selector(children.iter().map(|c| c.compile()).collect())
            }
            DataNode::Inverter(child) => BehaviorNode::Inverter(Box::new(child.compile())),
            DataNode::Condition(cond) => BehaviorNode::Condition(match cond {
                DataCond::CanSeeTarget => {
                    let key = "can_see_target".to_string();
                    Box::new(move |bb: &Blackboard| bb.get_bool(&key).unwrap_or(false))
                        as Box<dyn Fn(&Blackboard) -> bool + Send>
                }
                DataCond::F32Gt { key, value } => {
                    let key = key.clone();
                    let value = *value;
                    Box::new(move |bb: &Blackboard| {
                        bb.get_f32(&key).map(|v| v > value).unwrap_or(false)
                    }) as Box<dyn Fn(&Blackboard) -> bool + Send>
                }
                DataCond::F32Lt { key, value } => {
                    let key = key.clone();
                    let value = *value;
                    Box::new(move |bb: &Blackboard| {
                        bb.get_f32(&key).map(|v| v < value).unwrap_or(false)
                    }) as Box<dyn Fn(&Blackboard) -> bool + Send>
                }
                DataCond::BoolTrue { key } => {
                    let key = key.clone();
                    Box::new(move |bb: &Blackboard| bb.get_bool(&key).unwrap_or(false))
                        as Box<dyn Fn(&Blackboard) -> bool + Send>
                }
            }),
            DataNode::Action(action) => BehaviorNode::Action(match action {
                DataAction::MoveToTarget => Box::new(|bb: &mut Blackboard| {
                    if let Some(tp) = bb.get_vec3("target_pos") {
                        bb.set_vec3("move_target", tp);
                    }
                    BehaviorStatus::Success
                }) as Box<dyn FnMut(&mut Blackboard) -> BehaviorStatus + Send>,
                DataAction::FleeFromTarget { distance } => {
                    let distance = *distance;
                    Box::new(move |bb: &mut Blackboard| {
                        if let (Some(sp), Some(tp)) =
                            (bb.get_vec3("self_pos"), bb.get_vec3("target_pos"))
                        {
                            let dx = sp[0] - tp[0];
                            let dz = sp[2] - tp[2];
                            let len = (dx * dx + dz * dz).sqrt().max(1e-4);
                            bb.set_vec3(
                                "move_target",
                                [sp[0] + dx / len * distance, sp[1], sp[2] + dz / len * distance],
                            );
                        }
                        BehaviorStatus::Success
                    }) as Box<dyn FnMut(&mut Blackboard) -> BehaviorStatus + Send>
                }
                DataAction::MoveToPoint { point } => {
                    let point = *point;
                    Box::new(move |bb: &mut Blackboard| {
                        bb.set_vec3("move_target", point);
                        BehaviorStatus::Success
                    }) as Box<dyn FnMut(&mut Blackboard) -> BehaviorStatus + Send>
                }
                DataAction::Halt => Box::new(|bb: &mut Blackboard| {
                    if let Some(sp) = bb.get_vec3("self_pos") {
                        bb.set_vec3("move_target", sp);
                    }
                    bb.set_bool("move_arrived", true);
                    BehaviorStatus::Success
                }) as Box<dyn FnMut(&mut Blackboard) -> BehaviorStatus + Send>,
                // V113-409：置旗标（闭包持 String，无 Copy 问题）。
                DataAction::SetBool { key, value } => {
                    let key = key.clone();
                    let value = *value;
                    Box::new(move |bb: &mut Blackboard| {
                        bb.set_bool(&key, value);
                        BehaviorStatus::Success
                    }) as Box<dyn FnMut(&mut Blackboard) -> BehaviorStatus + Send>
                }
                // V114-411：等待（动作无 dt 入口——按 60Hz tick 近似折算，
                // 帧率波动会等比例偏长/偏短；精确计时归系统级词汇，注释明示）。
                DataAction::Wait { secs } => {
                    let mut remaining = (secs.max(0.0) * 60.0).round() as u32;
                    Box::new(move |_bb: &mut Blackboard| {
                        if remaining == 0 {
                            BehaviorStatus::Success
                        } else {
                            remaining -= 1;
                            BehaviorStatus::Running
                        }
                    })
                }
                // V115-415：动画请求（黑板 String 通道；宿主排空消费）。
                DataAction::RequestAnimation { clip } => {
                    let clip = clip.clone();
                    Box::new(move |bb: &mut Blackboard| {
                        bb.set_string("anim_request", clip.clone());
                        BehaviorStatus::Success
                    }) as Box<dyn FnMut(&mut Blackboard) -> BehaviorStatus + Send>
                }
                // V117-423：面向目标（黑板标志；AiSystem 就地算方向）。
                DataAction::FaceTarget => Box::new(|bb: &mut Blackboard| {
                    bb.set_bool("face_request", true);
                    BehaviorStatus::Success
                }) as Box<dyn FnMut(&mut Blackboard) -> BehaviorStatus + Send>,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// V112-406：chaser 等价树（数据定义）——编译后行为与手写树对拍。
    #[test]
    fn compiles_chaser_equivalent_tree() {
        // 手写 chaser：Selector[Sequence[CanSee, MoveToTarget], MoveToPoint(patrol)]
        let data = DataNode::Selector(vec![
            DataNode::Sequence(vec![
                DataNode::Condition(DataCond::CanSeeTarget),
                DataNode::Action(DataAction::MoveToTarget),
            ]),
            DataNode::Action(DataAction::MoveToPoint { point: [8.0, 0.0, 0.0] }),
        ]);
        let mut tree = crate::behavior_tree::BehaviorTree::new(data.compile());
        // 无目标 → 巡逻点。
        tree.tick();
        assert_eq!(tree.blackboard.get_vec3("move_target"), Some([8.0, 0.0, 0.0]));
        // 有目标 → 追击位置。
        tree.blackboard.set_bool("can_see_target", true);
        tree.blackboard.set_vec3("target_pos", [1.0, 0.0, 2.0]);
        tree.tick();
        assert_eq!(tree.blackboard.get_vec3("move_target"), Some([1.0, 0.0, 2.0]));
    }

    /// V112-406：flee 动作几何 + serde 往返。
    #[test]
    fn flee_action_and_serde_roundtrip() {
        let data = DataNode::Action(DataAction::FleeFromTarget { distance: 6.0 });
        let mut tree = crate::behavior_tree::BehaviorTree::new(data.compile());
        tree.blackboard.set_vec3("self_pos", [1.0, 0.0, 5.0]);
        tree.blackboard.set_vec3("target_pos", [1.0, 0.0, 7.0]);
        tree.tick();
        let mt = tree.blackboard.get_vec3("move_target").unwrap();
        assert!(mt[2] < 5.0, "应向 -z 逃离，实际 {mt:?}");
        // serde 往返。
        let json = serde_json::to_string(&data).unwrap();
        let back: DataNode = serde_json::from_str(&json).unwrap();
        assert_eq!(back, data);
    }

    /// V113-409：SetBool 动作——置旗标后 BoolTrue 条件命中。
    #[test]
    fn set_bool_action_feeds_condition() {
        let data = DataNode::Sequence(vec![
            DataNode::Action(DataAction::SetBool { key: "alerted".into(), value: true }),
            DataNode::Condition(DataCond::BoolTrue { key: "alerted".into() }),
        ]);
        let mut tree = crate::behavior_tree::BehaviorTree::new(data.compile());
        let st = tree.tick();
        assert_eq!(st, crate::behavior_tree::BehaviorStatus::Success);
        assert_eq!(tree.blackboard.get_bool("alerted"), Some(true));
    }

    /// V114-411：Wait——Running 阻塞后 Success。
    #[test]
    fn wait_blocks_then_succeeds() {
        let data = DataNode::Action(DataAction::Wait { secs: 0.05 }); // ≈3 ticks
        let mut tree = crate::behavior_tree::BehaviorTree::new(data.compile());
        assert_eq!(tree.tick(), crate::behavior_tree::BehaviorStatus::Running);
        assert_eq!(tree.tick(), crate::behavior_tree::BehaviorStatus::Running);
        assert_eq!(tree.tick(), crate::behavior_tree::BehaviorStatus::Running);
        assert_eq!(tree.tick(), crate::behavior_tree::BehaviorStatus::Success);
        assert_eq!(tree.tick(), crate::behavior_tree::BehaviorStatus::Success);
    }

    /// V117-423：FaceTarget——置黑板 face_request。
    #[test]
    fn face_target_sets_blackboard() {
        let data = DataNode::Action(DataAction::FaceTarget);
        let mut tree = crate::behavior_tree::BehaviorTree::new(data.compile());
        tree.tick();
        assert_eq!(tree.blackboard.get_bool("face_request"), Some(true));
    }

    /// V115-415：RequestAnimation——置黑板 anim_request。
    #[test]
    fn request_animation_sets_blackboard() {
        let data = DataNode::Action(DataAction::RequestAnimation { clip: "builtin_attack".into() });
        let mut tree = crate::behavior_tree::BehaviorTree::new(data.compile());
        tree.tick();
        assert_eq!(tree.blackboard.get_string("anim_request"), Some("builtin_attack"));
    }

    /// V112-406：Halt + Inverter + 数值条件。
    #[test]
    fn halt_inverter_and_numeric_conditions() {
        let data = DataNode::Selector(vec![
            DataNode::Sequence(vec![
                DataNode::Inverter(Box::new(DataNode::Condition(DataCond::BoolTrue {
                    key: "can_see_target".into(),
                }))),
                DataNode::Action(DataAction::Halt),
            ]),
            DataNode::Action(DataAction::MoveToTarget),
        ]);
        let mut tree = crate::behavior_tree::BehaviorTree::new(data.compile());
        tree.blackboard.set_bool("can_see_target", false);
        tree.blackboard.set_vec3("self_pos", [2.0, 0.0, 3.0]);
        tree.tick();
        assert_eq!(tree.blackboard.get_bool("move_arrived"), Some(true));
        // F32 条件。
        let gt = DataNode::Condition(DataCond::F32Gt { key: "target_dist".into(), value: 10.0 });
        let mut t2 = crate::behavior_tree::BehaviorTree::new(gt.compile());
        t2.blackboard.set_f32("target_dist", 12.0);
        let st = t2.tick();
        assert_eq!(st, crate::behavior_tree::BehaviorStatus::Success);
    }
}
