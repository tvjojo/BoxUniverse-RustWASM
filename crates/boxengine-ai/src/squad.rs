//! Squad coordination — group AI behavior for enemies.

use serde::{Deserialize, Serialize};

/// Squad command.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SquadCommand {
    /// Attack the target.
    Attack { target_id: u32 },
    /// Move to position.
    MoveTo { position: [f32; 3] },
    /// Defend position.
    Defend { position: [f32; 3] },
    /// Retreat.
    Retreat { position: [f32; 3] },
    /// Flank (go around).
    Flank { target_id: u32 },
}

/// Squad member info.
#[derive(Debug, Clone)]
pub struct SquadMember {
    pub id: u32,
    pub position: [f32; 3],
    pub health: i32,
    pub role: SquadRole,
}

/// Squad role.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SquadRole {
    /// Front-line fighter.
    Assault,
    /// Ranged support.
    Support,
    /// Healer.
    Medic,
    /// Flanker.
    Flanker,
}

/// A squad of AI agents.
#[derive(Debug)]
pub struct Squad {
    pub id: u32,
    pub members: Vec<SquadMember>,
    pub current_command: Option<SquadCommand>,
    pub formation: Formation,
}

/// Formation type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formation {
    /// All members clustered together.
    Tight,
    /// Spread out.
    Spread,
    /// V formation.
    VShape,
    /// Line abreast.
    Line,
}

impl Squad {
    pub fn new(id: u32) -> Self {
        Self {
            id,
            members: Vec::new(),
            current_command: None,
            formation: Formation::Spread,
        }
    }

    pub fn add_member(&mut self, member: SquadMember) {
        self.members.push(member);
    }

    pub fn remove_member(&mut self, id: u32) {
        self.members.retain(|m| m.id != id);
    }

    pub fn member_count(&self) -> usize {
        self.members.len()
    }

    pub fn alive_count(&self) -> usize {
        self.members.iter().filter(|m| m.health > 0).count()
    }

    /// Get the squad's center position.
    pub fn center(&self) -> [f32; 3] {
        if self.members.is_empty() { return [0.0; 3]; }
        let mut cx = 0.0; let mut cy = 0.0; let mut cz = 0.0;
        for m in &self.members {
            cx += m.position[0]; cy += m.position[1]; cz += m.position[2];
        }
        let n = self.members.len() as f32;
        [cx/n, cy/n, cz/n]
    }

    /// Issue a command to the squad.
    pub fn issue_command(&mut self, command: SquadCommand) {
        self.current_command = Some(command);
    }
}

/// Squad manager — manages multiple squads.
#[derive(Debug, Default)]
pub struct SquadManager {
    squads: Vec<Squad>,
    next_id: u32,
}

impl SquadManager {
    pub fn new() -> Self { Self::default() }

    pub fn create_squad(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.squads.push(Squad::new(id));
        id
    }

    pub fn squad(&self, id: u32) -> Option<&Squad> {
        self.squads.iter().find(|s| s.id == id)
    }

    pub fn squad_mut(&mut self, id: u32) -> Option<&mut Squad> {
        self.squads.iter_mut().find(|s| s.id == id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn squad_center() {
        let mut squad = Squad::new(1);
        squad.add_member(SquadMember { id: 1, position: [0.0, 0.0, 0.0], health: 100, role: SquadRole::Assault });
        squad.add_member(SquadMember { id: 2, position: [10.0, 0.0, 0.0], health: 100, role: SquadRole::Support });
        let c = squad.center();
        assert!((c[0] - 5.0).abs() < 0.01);
    }

    #[test]
    fn squad_alive_count() {
        let mut squad = Squad::new(1);
        squad.add_member(SquadMember { id: 1, position: [0.0; 3], health: 100, role: SquadRole::Assault });
        squad.add_member(SquadMember { id: 2, position: [0.0; 3], health: 0, role: SquadRole::Support });
        assert_eq!(squad.alive_count(), 1);
    }
}
