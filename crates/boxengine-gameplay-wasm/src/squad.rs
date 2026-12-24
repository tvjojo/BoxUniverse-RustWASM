//! 小队 → JS：`SquadManager` 的多小队簿记、成员、指令与队形。
//!
//! 一个 `Squads` 实例可以管理多支小队（`create_squad` 返回自增 id）。成员按下标 id 引用，
//! 位置是引擎坐标（右手系、Y 向上）。指令用 JSON 表达（与 `SquadCommand` 的 serde 形态一致）：
//!
//! ```json
//! { "Attack": { "target_id": 3 } }
//! { "MoveTo": { "position": [1, 0, 2] } }
//! { "Defend": { "position": [0, 0, 0] } }
//! { "Retreat": { "position": [0, 0, 10] } }
//! { "Flank": { "target_id": 7 } }
//! ```
//!
//! 队形：`"tight"` / `"spread"` / `"v"` / `"line"`。
//! 角色：`"assault"` / `"support"` / `"medic"` / `"flanker"`（`members()` 里以 0..3 返回）。

use boxengine_ai::squad::{Formation, SquadCommand, SquadManager, SquadMember, SquadRole};
use wasm_bindgen::prelude::*;

fn role_from_name(name: &str) -> Option<SquadRole> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "assault" => SquadRole::Assault,
        "support" => SquadRole::Support,
        "medic" => SquadRole::Medic,
        "flanker" => SquadRole::Flanker,
        _ => return None,
    })
}

fn role_code(role: SquadRole) -> f32 {
    match role {
        SquadRole::Assault => 0.0,
        SquadRole::Support => 1.0,
        SquadRole::Medic => 2.0,
        SquadRole::Flanker => 3.0,
    }
}

fn formation_from_name(name: &str) -> Option<Formation> {
    Some(match name.trim().to_ascii_lowercase().as_str() {
        "tight" => Formation::Tight,
        "spread" => Formation::Spread,
        "v" => Formation::VShape,
        "line" => Formation::Line,
        _ => return None,
    })
}

fn formation_name(formation: Formation) -> &'static str {
    match formation {
        Formation::Tight => "tight",
        Formation::Spread => "spread",
        Formation::VShape => "v",
        Formation::Line => "line",
    }
}

fn parse_role(name: &str) -> Result<SquadRole, String> {
    role_from_name(name).ok_or_else(|| format!("未知角色 {name:?}；可用 assault / support / medic / flanker"))
}

fn parse_formation(name: &str) -> Result<Formation, String> {
    formation_from_name(name).ok_or_else(|| format!("未知队形 {name:?}；可用 tight / spread / v / line"))
}

fn parse_command(json: &str) -> Result<SquadCommand, String> {
    serde_json::from_str(json).map_err(|e| format!("指令 JSON 不合法: {e}"))
}

/// 多小队管理。
#[wasm_bindgen]
pub struct Squads {
    manager: SquadManager,
}

#[wasm_bindgen]
impl Squads {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Squads {
        Squads { manager: SquadManager::new() }
    }

    /// 新建一支小队，返回它的 id（从 0 自增）。
    pub fn create_squad(&mut self) -> u32 {
        self.manager.create_squad()
    }

    /// 已有小队数。
    pub fn squad_count(&self) -> usize {
        // SquadManager 不暴露计数；用 id 连续性扫一遍（id 从 0 自增）。
        (0..).take_while(|id| self.manager.squad(*id).is_some()).count()
    }

    /// 加入成员：`role` 见模块文档；小队不存在或角色未知返回 `false`。
    #[allow(clippy::too_many_arguments)]
    pub fn add_member(
        &mut self,
        squad_id: u32,
        member_id: u32,
        x: f32,
        y: f32,
        z: f32,
        health: i32,
        role: &str,
    ) -> bool {
        let Some(role) = role_from_name(role) else { return false };
        let Some(squad) = self.manager.squad_mut(squad_id) else { return false };
        squad.add_member(SquadMember { id: member_id, position: [x, y, z], health, role });
        true
    }

    /// 移除成员；小队不存在返回 `false`（成员本来就不在也算成功）。
    pub fn remove_member(&mut self, squad_id: u32, member_id: u32) -> bool {
        self.manager.squad_mut(squad_id).map(|squad| squad.remove_member(member_id)).is_some()
    }

    /// 成员数；小队不存在返回 0。
    pub fn member_count(&self, squad_id: u32) -> usize {
        self.manager.squad(squad_id).map_or(0, |squad| squad.member_count())
    }

    /// 存活成员数（health > 0）；小队不存在返回 0。
    pub fn alive_count(&self, squad_id: u32) -> usize {
        self.manager.squad(squad_id).map_or(0, |squad| squad.alive_count())
    }

    /// 队伍中心 `[x, y, z]`；小队不存在或没有成员返回 `undefined`。
    pub fn center(&self, squad_id: u32) -> Option<Vec<f32>> {
        let squad = self.manager.squad(squad_id)?;
        (squad.member_count() > 0).then(|| squad.center().to_vec())
    }

    /// 下达指令（JSON，见模块文档）；返回是否被接受（小队存在且 JSON 合法）。
    pub fn issue_command(&mut self, squad_id: u32, command_json: &str) -> Result<bool, JsValue> {
        // 校验与状态变更放在纯函数里：host 测试不能碰 JsValue（非 wasm 目标上一构造就 abort）。
        self.issue(squad_id, command_json).map_err(|e| JsValue::from_str(&e))
    }

    /// 当前指令的 JSON（与 `issue_command` 同形）；没有指令或小队不存在返回 `undefined`。
    pub fn command(&self, squad_id: u32) -> Option<String> {
        let command = self.manager.squad(squad_id)?.current_command.as_ref()?;
        serde_json::to_string(command).ok()
    }

    /// 设置队形；返回是否成功（小队存在且队形名合法）。
    pub fn set_formation(&mut self, squad_id: u32, formation: &str) -> bool {
        let Ok(formation) = parse_formation(formation) else { return false };
        match self.manager.squad_mut(squad_id) {
            Some(squad) => {
                squad.formation = formation;
                true
            }
            None => false,
        }
    }

    /// 当前队形名；小队不存在返回 `undefined`。
    pub fn formation(&self, squad_id: u32) -> Option<String> {
        self.manager.squad(squad_id).map(|squad| formation_name(squad.formation).to_string())
    }

    /// 成员快照，按 id 升序：`[id, x, y, z, health, role_code, …]`。小队不存在返回空数组。
    pub fn members(&self, squad_id: u32) -> Vec<f32> {
        let Some(squad) = self.manager.squad(squad_id) else { return Vec::new() };
        let mut rows: Vec<(u32, [f32; 3], i32, SquadRole)> =
            squad.members.iter().map(|m| (m.id, m.position, m.health, m.role)).collect();
        rows.sort_unstable_by_key(|(id, ..)| *id);
        rows.into_iter()
            .flat_map(|(id, [x, y, z], health, role)| [id as f32, x, y, z, health as f32, role_code(role)])
            .collect()
    }
}

impl Squads {
    /// `issue_command` 的纯实现（host 可测）。
    fn issue(&mut self, squad_id: u32, command_json: &str) -> Result<bool, String> {
        let command = parse_command(command_json)?;
        Ok(self.manager.squad_mut(squad_id).map(|squad| squad.issue_command(command)).is_some())
    }
}

impl Default for Squads {
    fn default() -> Self {
        Squads::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_and_codes_round_trip() {
        for (name, role) in [("assault", SquadRole::Assault), ("support", SquadRole::Support), ("medic", SquadRole::Medic), ("flanker", SquadRole::Flanker)] {
            assert_eq!(role_from_name(name), Some(role));
            assert_eq!(role_code(role) as usize, match role { SquadRole::Assault => 0, SquadRole::Support => 1, SquadRole::Medic => 2, SquadRole::Flanker => 3 });
        }
        assert_eq!(role_from_name(" Medic "), Some(SquadRole::Medic));
        assert!(parse_role("tank").is_err());
        for name in ["tight", "spread", "v", "line"] {
            let formation = formation_from_name(name).unwrap();
            assert_eq!(formation_name(formation), name);
        }
        assert!(parse_formation("wedge").is_err());
    }

    #[test]
    fn commands_parse_with_actionable_errors() {
        let attack = parse_command(r#"{"Attack":{"target_id":3}}"#).unwrap();
        match attack {
            SquadCommand::Attack { target_id } => assert_eq!(target_id, 3),
            other => panic!("{other:?}"),
        }
        let move_to = parse_command(r#"{"MoveTo":{"position":[1,2,3]}}"#).unwrap();
        match move_to {
            SquadCommand::MoveTo { position } => assert_eq!(position, [1.0, 2.0, 3.0]),
            other => panic!("{other:?}"),
        }
        let error = parse_command("{oops").unwrap_err();
        assert!(error.contains("解析") || error.contains("JSON"), "{error}");
    }

    #[test]
    fn manager_bookkeeping_and_member_layout() {
        let mut squads = Squads::new();
        assert_eq!(squads.squad_count(), 0);
        let a = squads.create_squad();
        let b = squads.create_squad();
        assert_eq!((a, b), (0, 1));
        assert_eq!(squads.squad_count(), 2);

        assert!(squads.add_member(a, 7, 0.0, 0.0, 0.0, 100, "assault"));
        assert!(squads.add_member(a, 3, 10.0, 0.0, 0.0, 0, "support"));
        assert!(!squads.add_member(a, 9, 1.0, 1.0, 1.0, 100, "tank"), "未知角色");
        assert!(!squads.add_member(99, 1, 0.0, 0.0, 0.0, 100, "assault"), "小队不存在");
        assert_eq!(squads.member_count(a), 2);
        assert_eq!(squads.alive_count(a), 1);
        assert_eq!(squads.center(a), Some(vec![5.0, 0.0, 0.0]));
        // 空小队没有中心。
        assert_eq!(squads.center(b), None);

        assert!(squads.issue_command(a, r#"{"Defend":{"position":[0,0,4]}}"#).unwrap());
        let command = squads.command(a).unwrap();
        assert!(command.contains("Defend") && command.contains('4'), "{command}");
        assert_eq!(squads.command(b), None);
        assert!(squads.issue(a, "{bad").is_err(), "坏 JSON 报错而不 panic");
        assert!(!squads.issue(99, r#"{"Retreat":{"position":[0,0,0]}}"#).unwrap());

        assert_eq!(squads.formation(a), Some("spread".to_string()), "缺省队形");
        assert!(squads.set_formation(a, "V"));
        assert_eq!(squads.formation(a), Some("v".to_string()));
        assert!(!squads.set_formation(a, "wedge"));
        assert!(!squads.set_formation(99, "line"));

        let members = squads.members(a);
        assert_eq!(members, vec![3.0, 10.0, 0.0, 0.0, 0.0, 1.0, 7.0, 0.0, 0.0, 0.0, 100.0, 0.0], "按 id 升序");
        assert!(squads.remove_member(a, 3));
        assert_eq!(squads.member_count(a), 1);
        assert!(!squads.remove_member(99, 1));
        assert!(squads.members(99).is_empty());
    }
}