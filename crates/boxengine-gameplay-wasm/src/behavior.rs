//! 游戏 AI → JS：数据驱动行为树 / 战术状态机 / 环境查询（EQS）/ 感知。
//!
//! 行为树用 JSON 定义（`boxengine_ai::bt_data::DataNode` 的 serde 形态，外部标签枚举）：
//!
//! ```json
//! { "Selector": [
//!     { "Sequence": [
//!         { "Condition": "CanSeeTarget" },
//!         { "Action": "MoveToTarget" } ] },
//!     { "Action": { "MoveToPoint": { "point": [0, 0, 0] } } } ] }
//! ```
//!
//! 复合节点：`Sequence`（依次，首个失败即失败）/ `Selector`（依次，首个成功即成功）/
//! `Inverter`。条件：`CanSeeTarget`、`BoolTrue{key}`、`F32Gt{key,value}`、`F32Lt{key,value}`。
//! 动作：`MoveToTarget`、`FleeFromTarget{distance}`、`MoveToPoint{point}`、`Halt`、
//! `SetBool{key,value}`、`Wait{secs}`、`RequestAnimation{clip}`、`FaceTarget`。
//!
//! 黑板约定 —— 输入（每拍由 JS 写入）：`can_see_target`、`target_pos`、`self_pos`；
//! 输出（树写、JS 读后施加到引擎对象）：`move_target`、`move_arrived`、`anim_request`、`face_request`。
//!
//! `Wait` 按每拍 1/60 秒折算，且分支被重新进入时**不**重置计时（上游已知行为）。

use boxengine_ai::behavior_tree::{BehaviorStatus, BehaviorTree as CoreTree};
use boxengine_ai::bt_data::DataNode;
use boxengine_ai::eqs::{CircleObstacle, EqMode, EqQuery};
use boxengine_ai::perception::{PerceptionConfig, PerceptionState};
use boxengine_ai::tactical::{EnemyAI, EnemyState, TacticalAction};
use serde_json::json;
use wasm_bindgen::prelude::*;

/// 行为树一拍的状态码：0 = Running，1 = Success，2 = Failure。
const STATUS_RUNNING: u8 = 0;
const STATUS_SUCCESS: u8 = 1;
const STATUS_FAILURE: u8 = 2;

/// 数据驱动行为树：JSON 定义 + 黑板。
#[wasm_bindgen]
pub struct BehaviorTree {
    tree: CoreTree,
    last: BehaviorStatus,
}

fn compile_tree(json: &str) -> Result<CoreTree, String> {
    let node: DataNode =
        serde_json::from_str(json).map_err(|e| format!("行为树 JSON 解析失败: {e}"))?;
    Ok(CoreTree::new(node.compile()))
}

#[wasm_bindgen]
impl BehaviorTree {
    /// 由 JSON 定义编译一棵树（格式见模块文档）；JSON 不合法时抛错。
    #[wasm_bindgen(constructor)]
    pub fn new(json: &str) -> Result<BehaviorTree, JsValue> {
        Ok(BehaviorTree {
            tree: compile_tree(json).map_err(|e| JsValue::from_str(&e))?,
            last: BehaviorStatus::Running,
        })
    }

    /// 写入黑板布尔值。
    pub fn set_bool(&mut self, key: &str, value: bool) {
        self.tree.blackboard.set_bool(key, value);
    }

    /// 写入黑板 `f32`。
    pub fn set_f32(&mut self, key: &str, value: f32) {
        self.tree.blackboard.set_f32(key, value);
    }

    /// 写入黑板 `i32`。
    pub fn set_i32(&mut self, key: &str, value: i32) {
        self.tree.blackboard.set_i32(key, value);
    }

    /// 写入黑板三维向量。
    pub fn set_vec3(&mut self, key: &str, x: f32, y: f32, z: f32) {
        self.tree.blackboard.set_vec3(key, [x, y, z]);
    }

    /// 写入黑板字符串。
    pub fn set_string(&mut self, key: &str, value: &str) {
        self.tree.blackboard.set_string(key, value.to_string());
    }

    /// 读黑板布尔值；键不存在返回 `None`。
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.tree.blackboard.get_bool(key)
    }

    /// 读黑板 `f32`；键不存在返回 `None`。
    pub fn get_f32(&self, key: &str) -> Option<f32> {
        self.tree.blackboard.get_f32(key)
    }

    /// 读黑板 `i32`；键不存在返回 `None`。
    pub fn get_i32(&self, key: &str) -> Option<i32> {
        self.tree.blackboard.get_i32(key)
    }

    /// 读黑板三维向量 `[x, y, z]`；键不存在返回 `None`。
    pub fn get_vec3(&self, key: &str) -> Option<Vec<f32>> {
        self.tree.blackboard.get_vec3(key).map(|v| v.to_vec())
    }

    /// 读黑板字符串；键不存在返回 `None`。
    pub fn get_string(&self, key: &str) -> Option<String> {
        self.tree.blackboard.get_string(key).map(str::to_string)
    }

    /// 推进一拍；返回 0 = Running / 1 = Success / 2 = Failure。
    pub fn tick(&mut self) -> u8 {
        self.last = self.tree.tick();
        status_code(self.last)
    }

    /// 最近一拍的状态名：`"Running"` / `"Success"` / `"Failure"`。
    pub fn status_name(&self) -> String {
        format!("{:?}", self.last)
    }
}

fn status_code(status: BehaviorStatus) -> u8 {
    match status {
        BehaviorStatus::Running => STATUS_RUNNING,
        BehaviorStatus::Success => STATUS_SUCCESS,
        BehaviorStatus::Failure => STATUS_FAILURE,
    }
}

/// 战术状态机敌人（巡逻 → 追逐 / 交战 / 找掩护 / 逃跑）。每帧：写感知 → `update` 读动作。
#[wasm_bindgen]
pub struct EnemyAi {
    ai: EnemyAI,
}

#[wasm_bindgen]
impl EnemyAi {
    /// 以初始 / 最大生命值创建。
    #[wasm_bindgen(constructor)]
    pub fn new(health: i32) -> EnemyAi {
        EnemyAi { ai: EnemyAI::new(health.max(1)) }
    }

    /// 写入目标感知：位置、距离、当前是否可见。
    pub fn set_target(&mut self, x: f32, y: f32, z: f32, distance: f32, visible: bool) {
        self.ai.target_position = Some([x, y, z]);
        self.ai.target_distance = distance;
        self.ai.target_visible = visible;
    }

    /// 丢失目标（不再调查任何位置）。
    pub fn clear_target(&mut self) {
        self.ai.target_position = None;
        self.ai.target_visible = false;
        self.ai.target_distance = f32::MAX;
    }

    /// 写入掩体信息。
    pub fn set_cover(&mut self, has_cover: bool, x: f32, y: f32, z: f32) {
        self.ai.has_cover = has_cover;
        self.ai.cover_position = has_cover.then_some([x, y, z]);
    }

    /// 写入弹药数；为 0 时状态机会转入找掩护。
    pub fn set_ammo(&mut self, ammo: i32) {
        self.ai.ammo = ammo.max(0);
    }

    /// 设置巡逻路点（`[x, y, z, …]`；空数组 = 原地待命）。
    pub fn set_waypoints(&mut self, points: &[f32]) {
        self.ai.waypoints = points
            .chunks_exact(3)
            .map(|c| [c[0], c[1], c[2]])
            .collect();
        self.ai.patrol_index = 0;
    }

    /// 扣血（不低于 0）；生命归零时进入 `Dead`。
    pub fn apply_damage(&mut self, amount: i32) {
        self.ai.health = (self.ai.health - amount).max(0);
        if self.ai.health == 0 {
            self.ai.state = EnemyState::Dead;
        }
    }

    /// 推进 `dt` 秒并返回本帧动作的 JSON，形如
    /// `{"type":"MoveTo","target":[x,y,z],"speed":4.0}`。`type` 取值：
    /// `MoveTo` / `ShootAt` / `SeekCover` / `StayInCover` / `FleeFrom` / `Heal` /
    /// `Patrol` / `Investigate` / `Idle`。
    pub fn update(&mut self, dt: f32) -> String {
        action_json(&self.ai.update(dt)).to_string()
    }

    /// 当前状态名：`Patrol` / `Investigate` / `Chase` / `Combat` / `FindCover` /
    /// `InCover` / `Flee` / `Healing` / `Dead`。
    pub fn state(&self) -> String {
        format!("{:?}", self.ai.state)
    }

    /// 当前生命值。
    pub fn health(&self) -> i32 {
        self.ai.health
    }

    /// 生命值比例 0..1。
    pub fn health_percent(&self) -> f32 {
        self.ai.health_percent()
    }
}

fn action_json(action: &TacticalAction) -> serde_json::Value {
    match action {
        TacticalAction::MoveTo { target, speed } => json!({ "type": "MoveTo", "target": target, "speed": speed }),
        TacticalAction::ShootAt { target } => json!({ "type": "ShootAt", "target": target }),
        TacticalAction::SeekCover => json!({ "type": "SeekCover" }),
        TacticalAction::StayInCover { duration } => json!({ "type": "StayInCover", "duration": duration }),
        TacticalAction::FleeFrom { threat } => json!({ "type": "FleeFrom", "threat": threat }),
        TacticalAction::Heal { ally_id } => json!({ "type": "Heal", "ally_id": ally_id }),
        TacticalAction::Patrol { waypoints } => json!({ "type": "Patrol", "waypoints": waypoints }),
        TacticalAction::Investigate { position } => json!({ "type": "Investigate", "position": position }),
        TacticalAction::Idle => json!({ "type": "Idle" }),
    }
}

/// 环境查询（EQS）：给一组候选点打分，选出掩护位或交战位。
#[wasm_bindgen]
pub struct Eqs {
    query: EqQuery,
}

#[wasm_bindgen]
impl Eqs {
    /// `mode`：`"cover"`（偏好视线被遮挡 + 贴近障碍）或 `"engage"`（偏好视线通畅 +
    /// 距目标在理想距离带内）。
    #[wasm_bindgen(constructor)]
    pub fn new(mode: &str, target_x: f32, target_y: f32, target_z: f32) -> Result<Eqs, JsValue> {
        let mode = parse_mode(mode).map_err(|e| JsValue::from_str(&e))?;
        let mut query = EqQuery::default();
        query.mode = mode;
        query.target = [target_x, target_y, target_z];
        Ok(Eqs { query })
    }

    /// 交战模式的理想距离带 `[min, max]`（米，缺省 8–20）。
    pub fn set_ranges(&mut self, min: f32, max: f32) {
        self.query.engage_min_range = min;
        self.query.engage_max_range = max;
    }

    /// 掩护模式的贴近半径（离障碍面此距离内加分，缺省 1.5）。
    pub fn set_cover_hug(&mut self, radius: f32) {
        self.query.cover_hug_radius = radius;
    }

    /// 加入一个全高圆柱障碍（XZ 圆心 + 半径），用于视线遮挡判定。
    pub fn add_obstacle(&mut self, x: f32, z: f32, radius: f32) {
        self.query.obstacles.push(CircleObstacle { center: [x, z], radius });
    }

    /// 已登记的障碍数。
    pub fn obstacle_count(&self) -> usize {
        self.query.obstacles.len()
    }

    /// 点 → 目标的视线是否被任一障碍遮挡（XZ 平面判定）。
    pub fn los_blocked(&self, x: f32, y: f32, z: f32) -> bool {
        self.query.los_blocked([x, y, z])
    }

    /// 单点评分：`[x, y, z, score, los_blocked(0|1), distance]`，score 0..100 越大越好。
    pub fn score_point(&self, x: f32, y: f32, z: f32) -> Vec<f32> {
        scored_flat(&[self.query.score_point([x, y, z])])
    }

    /// 批量评分：`points = [x, y, z, …]`，每点输出 6 个数（布局同 `score_point`）。
    /// 长度不是 3 的倍数时抛错。
    pub fn score_points(&self, points: &[f32]) -> Result<Vec<f32>, JsValue> {
        score_points(&self.query, points).map_err(|e| JsValue::from_str(&e))
    }

    /// 得分最高的候选点（布局同 `score_point`）；没有候选点返回 `None`。
    pub fn best(&self, points: &[f32]) -> Result<Option<Vec<f32>>, JsValue> {
        let scored = score_points(&self.query, points).map_err(|e| JsValue::from_str(&e))?;
        Ok(best_of(&scored))
    }
}

/// EQS 模式名 → 枚举：`"cover"` 或 `"engage"`。
fn parse_mode(mode: &str) -> Result<EqMode, String> {
    match mode {
        "cover" => Ok(EqMode::Cover),
        "engage" => Ok(EqMode::Engage),
        other => Err(format!("未知 EQS 模式 {other:?}（可用 cover / engage）")),
    }
}

fn score_points(query: &EqQuery, points: &[f32]) -> Result<Vec<f32>, String> {
    if points.len() % 3 != 0 {
        return Err(format!("points 长度必须是 3 的倍数，实际 {}", points.len()));
    }
    let points: Vec<[f32; 3]> = points.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
    Ok(scored_flat(&query.score_points(&points)))
}

fn scored_flat(points: &[boxengine_ai::eqs::ScoredPoint]) -> Vec<f32> {
    points
        .iter()
        .flat_map(|p| {
            [
                p.point[0],
                p.point[1],
                p.point[2],
                p.score,
                if p.los_blocked { 1.0 } else { 0.0 },
                p.distance_to_target,
            ]
        })
        .collect()
}

/// 取扁平评分结果里得分最高的一条。
fn best_of(scored: &[f32]) -> Option<Vec<f32>> {
    scored
        .chunks_exact(6)
        .max_by(|a, b| a[3].total_cmp(&b[3]))
        .map(<[f32]>::to_vec)
}

/// 感知：视锥 + 视距判定可见威胁，并保留"最后已知位置"记忆。
#[wasm_bindgen]
pub struct Perception {
    state: PerceptionState,
    config: PerceptionConfig,
}

#[wasm_bindgen]
impl Perception {
    /// 以缺省配置创建（约 120° 视场、30 m 视距、5 s 记忆）。
    #[wasm_bindgen(constructor)]
    pub fn new() -> Perception {
        Perception { state: PerceptionState::new(), config: PerceptionConfig::default() }
    }

    /// 配置：视场角（度）、视距、记忆时长（秒）。
    ///
    /// `hearing_range` 当前只是随配置保存 —— 上游的 `update` 只做视觉判定，不使用听觉范围。
    pub fn configure(&mut self, fov_degrees: f32, sight_range: f32, hearing_range: f32, memory_seconds: f32) {
        self.config.fov_rad = fov_degrees.max(0.0).to_radians();
        self.config.sight_range = sight_range.max(0.0);
        self.config.hearing_range = hearing_range.max(0.0);
        self.config.memory_duration = memory_seconds.max(0.0);
    }

    /// 写入本体的位置与朝向（朝向不必归一化，只取 XZ 分量）。
    pub fn set_pose(&mut self, x: f32, y: f32, z: f32, forward_x: f32, forward_y: f32, forward_z: f32) {
        self.state.position = [x, y, z];
        self.state.forward = [forward_x, forward_y, forward_z];
    }

    /// 推进 `dt` 秒。`threats = [x, y, z, …]`，下标即威胁 id；返回当前可见威胁数。
    pub fn update(&mut self, threats: &[f32], dt: f32) -> usize {
        let threats: Vec<[f32; 3]> = threats.chunks_exact(3).map(|c| [c[0], c[1], c[2]]).collect();
        self.state.update(&self.config, &threats, dt);
        self.state.visible_threats.len()
    }

    /// 当前可见威胁数。
    pub fn visible_count(&self) -> usize {
        self.state.visible_threats.len()
    }

    /// 仍在记忆中的威胁数（超过记忆时长自动遗忘）。
    pub fn memory_count(&self) -> usize {
        self.state.memory.len()
    }

    /// 最近的可见威胁：`[entity_id, x, y, z, distance]`；没有返回 `None`。
    pub fn closest_visible(&self) -> Option<Vec<f32>> {
        self.state.closest_visible().map(threat_flat)
    }

    /// 记忆中最近的威胁（最后已知位置）；没有返回 `None`。
    pub fn closest_memory(&self) -> Option<Vec<f32>> {
        self.state.closest_memory().map(threat_flat)
    }

    /// 当前是否有可见威胁。
    pub fn has_visible_threat(&self) -> bool {
        self.state.has_visible_threat()
    }
}

fn threat_flat(t: &boxengine_ai::perception::ThreatInfo) -> Vec<f32> {
    vec![
        t.entity_id as f32,
        t.position[0],
        t.position[1],
        t.position[2],
        t.distance,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHASE_OR_PATROL: &str = r#"{ "Selector": [
        { "Sequence": [
            { "Condition": "CanSeeTarget" },
            { "Action": "MoveToTarget" } ] },
        { "Action": { "MoveToPoint": { "point": [1, 0, 2] } } } ] }"#;

    #[test]
    fn behavior_tree_reads_blackboard_and_writes_move_target() {
        let mut tree = BehaviorTree::new(CHASE_OR_PATROL).unwrap();
        tree.set_bool("can_see_target", false);
        assert_eq!(tree.tick(), STATUS_SUCCESS);
        assert_eq!(tree.get_vec3("move_target").unwrap(), vec![1.0, 0.0, 2.0]);
        assert_eq!(tree.status_name(), "Success");

        tree.set_bool("can_see_target", true);
        tree.set_vec3("self_pos", 0.0, 0.0, 0.0);
        tree.set_vec3("target_pos", 5.0, 0.0, 5.0);
        assert_eq!(tree.tick(), STATUS_SUCCESS);
        assert_eq!(tree.get_vec3("move_target").unwrap(), vec![5.0, 0.0, 5.0]);
    }

    #[test]
    fn wait_counts_sixty_ticks_per_second_and_failing_condition_reports_failure() {
        let mut tree = BehaviorTree::new(r#"{ "Sequence": [
            { "Action": { "Wait": { "secs": 0.1 } } },
            { "Condition": { "F32Gt": { "key": "hp", "value": 50.0 } } } ] }"#)
            .unwrap();
        // 0.1 s × 60 = 6 拍 Running。
        for _ in 0..6 {
            assert_eq!(tree.tick(), STATUS_RUNNING);
        }
        assert_eq!(tree.tick(), STATUS_FAILURE, "hp 未设置 ⇒ 条件不满足");
        tree.set_f32("hp", 80.0);
        assert_eq!(tree.tick(), STATUS_SUCCESS);
        assert_eq!(tree.get_f32("hp"), Some(80.0));
        assert_eq!(tree.get_bool("can_see_target"), None);
        assert_eq!(tree.status_name(), "Success");
    }

    #[test]
    fn invalid_tree_json_is_rejected_with_a_message() {
        let err = compile_tree("{not json").err().expect("非法 JSON 应被拒绝");
        assert!(err.contains("解析失败"), "{err}");
        assert!(compile_tree(r#"{"Bogus":1}"#).is_err());
        assert!(compile_tree(r#"{"Action":"Halt"}"#).is_ok());
    }

    #[test]
    fn enemy_ai_transitions_patrol_chase_combat_flee_dead() {
        let mut enemy = EnemyAi::new(100);
        enemy.set_waypoints(&[0.0, 0.0, 0.0, 4.0, 0.0, 0.0]);
        let patrol: serde_json::Value = serde_json::from_str(&enemy.update(0.016)).unwrap();
        assert_eq!(patrol["type"], "MoveTo");
        assert_eq!(patrol["speed"], 2.0);
        assert_eq!(enemy.state(), "Patrol");

        enemy.set_target(3.0, 0.0, 0.0, 12.0, true);
        enemy.update(0.016);
        assert_eq!(enemy.state(), "Chase");

        enemy.set_target(3.0, 0.0, 0.0, 6.0, true);
        let shoot: serde_json::Value = serde_json::from_str(&enemy.update(0.016)).unwrap();
        assert_eq!(enemy.state(), "Combat");
        assert_eq!(shoot["type"], "ShootAt");
        assert_eq!(shoot["target"], json!([3.0, 0.0, 0.0]));

        // 弹药打空 ⇒ 找掩护；有掩体 ⇒ 躲入。
        enemy.set_ammo(0);
        let seek: serde_json::Value = serde_json::from_str(&enemy.update(0.016)).unwrap();
        assert_eq!(seek["type"], "SeekCover");
        enemy.set_cover(true, 9.0, 0.0, 9.0);
        enemy.update(0.016);
        assert_eq!(enemy.state(), "InCover");

        enemy.set_ammo(30);
        enemy.apply_damage(80);
        assert_eq!(enemy.health(), 20);
        assert!((enemy.health_percent() - 0.2).abs() < 1e-6);
        // 掩体中弹药恢复 ⇒ 先回到 Combat；下一拍 Combat 看到血量 < 25% ⇒ Flee
        // （状态机每拍只从当前状态出发转移一次）。
        assert_eq!(enemy.state(), "InCover");
        enemy.update(0.016);
        assert_eq!(enemy.state(), "Combat");
        enemy.update(0.016);
        assert_eq!(enemy.state(), "Flee");

        enemy.apply_damage(50);
        assert_eq!(enemy.health(), 0);
        assert_eq!(enemy.state(), "Dead");
        assert_eq!(enemy.update(0.016), r#"{"type":"Idle"}"#);
    }

    #[test]
    fn eqs_prefers_cover_behind_an_obstacle_and_engage_with_clear_los() {
        let mut eqs = Eqs::new("cover", 0.0, 0.0, 0.0).unwrap();
        eqs.add_obstacle(0.0, 5.0, 1.0);
        assert_eq!(eqs.obstacle_count(), 1);
        assert!(eqs.los_blocked(0.0, 0.0, 10.0), "目标 → 正后方点的视线穿过障碍");
        assert!(!eqs.los_blocked(10.0, 0.0, 0.0), "侧向点的视线不受遮挡");
        let covered = eqs.score_point(0.0, 0.0, 6.0);
        let exposed = eqs.score_point(6.0, 0.0, 0.0);
        assert_eq!(covered[4], 1.0);
        assert_eq!(exposed[4], 0.0);
        assert!(covered[3] > exposed[3], "掩护位得分应更高: {} vs {}", covered[3], exposed[3]);

        let mut engage = Eqs::new("engage", 0.0, 0.0, 0.0).unwrap();
        engage.add_obstacle(0.0, 5.0, 1.0);
        engage.set_ranges(8.0, 20.0);
        let mut candidates = Vec::new();
        candidates.extend_from_slice(&[0.0, 0.0, 6.0, 10.0, 0.0, 0.0]);
        let all = engage.score_points(&candidates).unwrap();
        assert_eq!(all.len(), 12);
        let best = engage.best(&candidates).unwrap().unwrap();
        assert_eq!(best[4], 0.0, "交战位不应被遮挡");
        assert_eq!(best[0], 10.0);
        // 错误路径只测纯函数：host 上一旦构造 JsValue 就会 panic。
        assert!(score_points(&engage.query, &[1.0, 2.0]).is_err());
        assert!(score_points(&engage.query, &[]).unwrap().is_empty());
        assert_eq!(parse_mode("cover").unwrap(), EqMode::Cover);
        assert_eq!(parse_mode("engage").unwrap(), EqMode::Engage);
        assert!(parse_mode("unknown").is_err());
        assert_eq!(best_of(&[]), None);
    }

    #[test]
    fn perception_sees_only_threats_inside_fov_and_remember_them() {
        let mut perception = Perception::new();
        perception.configure(120.0, 30.0, 20.0, 1.0);
        perception.set_pose(0.0, 0.0, 0.0, 0.0, 0.0, 1.0);
        // 正前方 5 m 可见；正后方 5 m 在视锥外；40 m 超出视距。
        let threats = [0.0, 0.0, 5.0, 0.0, 0.0, -5.0, 0.0, 0.0, 40.0];
        assert_eq!(perception.update(&threats, 0.1), 1);
        let closest = perception.closest_visible().unwrap();
        assert_eq!(closest, vec![0.0, 0.0, 0.0, 5.0, 5.0]);
        assert!(perception.has_visible_threat());

        // 威胁消失后仍在记忆里，直到超过 1 s 记忆时长。
        assert_eq!(perception.update(&[], 0.5), 0);
        assert_eq!(perception.memory_count(), 1);
        assert_eq!(perception.closest_memory().unwrap()[0], 0.0);
        perception.update(&[], 0.6);
        assert_eq!(perception.memory_count(), 0);
        assert_eq!(perception.closest_memory(), None);
        assert_eq!(perception.visible_count(), 0);
    }
}
