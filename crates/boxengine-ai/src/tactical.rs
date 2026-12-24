//! Tactical AI — enemy decision-making for FPS games.

use serde::{Deserialize, Serialize};

/// Enemy AI state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EnemyState {
    /// Idle / patrolling.
    Patrol,
    /// Investigating a noise or last known position.
    Investigate,
    /// Chasing a visible target.
    Chase,
    /// In combat (shooting/melee).
    Combat,
    /// Looking for cover.
    FindCover,
    /// Hiding behind cover, reloading/waiting.
    InCover,
    /// Fleeing (low health).
    Flee,
    /// Healing (Healer type).
    Healing,
    /// Dead.
    Dead,
}

/// Tactical action — what the AI decides to do.
#[derive(Debug, Clone)]
pub enum TacticalAction {
    /// Move toward a position.
    MoveTo { target: [f32; 3], speed: f32 },
    /// Shoot at a position.
    ShootAt { target: [f32; 3] },
    /// Find and move to cover.
    SeekCover,
    /// Stay in cover for a duration.
    StayInCover { duration: f32 },
    /// Flee from a position.
    FleeFrom { threat: [f32; 3] },
    /// Heal nearby ally.
    Heal { ally_id: u32 },
    /// Patrol between waypoints.
    Patrol { waypoints: Vec<[f32; 3]> },
    /// Investigate a position.
    Investigate { position: [f32; 3] },
    /// Do nothing.
    Idle,
}

/// Enemy AI controller.
#[derive(Debug)]
pub struct EnemyAI {
    /// Current state.
    pub state: EnemyState,
    /// Current action.
    pub action: TacticalAction,
    /// Health (0-100).
    pub health: i32,
    /// Max health.
    pub max_health: i32,
    /// Whether target is visible.
    pub target_visible: bool,
    /// Last known target position.
    pub target_position: Option<[f32; 3]>,
    /// Time in current state.
    pub state_time: f32,
    /// Distance to target.
    pub target_distance: f32,
    /// Whether we have cover nearby.
    pub has_cover: bool,
    /// Cover position.
    pub cover_position: Option<[f32; 3]>,
    /// Current weapon ammo.
    pub ammo: i32,
    /// Patrol waypoints.
    pub waypoints: Vec<[f32; 3]>,
    /// Current patrol index.
    pub patrol_index: usize,
}

impl EnemyAI {
    pub fn new(health: i32) -> Self {
        Self {
            state: EnemyState::Patrol,
            action: TacticalAction::Idle,
            health,
            max_health: health,
            target_visible: false,
            target_position: None,
            state_time: 0.0,
            target_distance: f32::MAX,
            has_cover: false,
            cover_position: None,
            ammo: 30,
            waypoints: Vec::new(),
            patrol_index: 0,
        }
    }

    /// Update AI state and return the action to take.
    pub fn update(&mut self, dt: f32) -> TacticalAction {
        self.state_time += dt;

        // State transitions
        let new_state = match self.state {
            EnemyState::Patrol => {
                if self.target_visible {
                    EnemyState::Chase
                } else if self.target_position.is_some() {
                    EnemyState::Investigate
                } else {
                    EnemyState::Patrol
                }
            }
            EnemyState::Investigate => {
                if self.target_visible {
                    EnemyState::Chase
                } else if self.state_time > 5.0 {
                    EnemyState::Patrol
                } else {
                    EnemyState::Investigate
                }
            }
            EnemyState::Chase => {
                if self.health < self.max_health / 4 {
                    EnemyState::Flee
                } else if self.target_distance < 10.0 && self.target_visible {
                    EnemyState::Combat
                } else if !self.target_visible {
                    EnemyState::Investigate
                } else {
                    EnemyState::Chase
                }
            }
            EnemyState::Combat => {
                if self.health < self.max_health / 4 {
                    EnemyState::Flee
                } else if self.ammo <= 0 {
                    EnemyState::FindCover
                } else if !self.target_visible {
                    EnemyState::Investigate
                } else {
                    EnemyState::Combat
                }
            }
            EnemyState::FindCover => {
                if self.has_cover {
                    EnemyState::InCover
                } else if self.target_visible && self.health > self.max_health / 2 {
                    EnemyState::Combat
                } else {
                    EnemyState::FindCover
                }
            }
            EnemyState::InCover => {
                if self.state_time > 3.0 || self.ammo > 0 {
                    if self.target_visible {
                        EnemyState::Combat
                    } else {
                        EnemyState::Investigate
                    }
                } else {
                    EnemyState::InCover
                }
            }
            EnemyState::Flee => {
                if self.health > self.max_health / 2 {
                    EnemyState::Patrol
                } else if !self.target_visible {
                    EnemyState::Patrol
                } else {
                    EnemyState::Flee
                }
            }
            EnemyState::Healing => EnemyState::Patrol,
            EnemyState::Dead => EnemyState::Dead,
        };

        if new_state != self.state {
            self.state = new_state;
            self.state_time = 0.0;
        }

        // Generate action based on state
        self.action = match self.state {
            EnemyState::Patrol => {
                if !self.waypoints.is_empty() {
                    let wp = self.waypoints[self.patrol_index % self.waypoints.len()];
                    self.patrol_index += 1;
                    TacticalAction::MoveTo { target: wp, speed: 2.0 }
                } else {
                    TacticalAction::Idle
                }
            }
            EnemyState::Investigate => {
                if let Some(pos) = self.target_position {
                    TacticalAction::Investigate { position: pos }
                } else {
                    TacticalAction::Idle
                }
            }
            EnemyState::Chase => {
                if let Some(pos) = self.target_position {
                    TacticalAction::MoveTo { target: pos, speed: 4.0 }
                } else {
                    TacticalAction::Idle
                }
            }
            EnemyState::Combat => {
                if let Some(pos) = self.target_position {
                    TacticalAction::ShootAt { target: pos }
                } else {
                    TacticalAction::Idle
                }
            }
            EnemyState::FindCover => TacticalAction::SeekCover,
            EnemyState::InCover => TacticalAction::StayInCover { duration: 3.0 },
            EnemyState::Flee => {
                if let Some(pos) = self.target_position {
                    TacticalAction::FleeFrom { threat: pos }
                } else {
                    TacticalAction::Idle
                }
            }
            EnemyState::Healing => TacticalAction::Idle,
            EnemyState::Dead => TacticalAction::Idle,
        };

        self.action.clone()
    }

    pub fn health_percent(&self) -> f32 {
        self.health as f32 / self.max_health as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patrol_to_chase_on_target_visible() {
        let mut ai = EnemyAI::new(100);
        ai.target_visible = true;
        ai.target_position = Some([5.0, 0.0, -10.0]);
        ai.target_distance = 10.0;
        ai.update(0.016);
        assert_eq!(ai.state, EnemyState::Chase);
    }

    #[test]
    fn combat_to_flee_on_low_health() {
        let mut ai = EnemyAI::new(100);
        ai.state = EnemyState::Combat;
        ai.health = 20; // Below 25%
        ai.target_visible = true;
        ai.target_position = Some([5.0, 0.0, -10.0]);
        ai.target_distance = 8.0;
        ai.update(0.016);
        assert_eq!(ai.state, EnemyState::Flee);
    }

    #[test]
    fn combat_to_find_cover_on_no_ammo() {
        let mut ai = EnemyAI::new(100);
        ai.state = EnemyState::Combat;
        ai.ammo = 0;
        ai.target_visible = true;
        ai.target_distance = 8.0;
        ai.update(0.016);
        assert_eq!(ai.state, EnemyState::FindCover);
    }

    #[test]
    fn health_percent() {
        let mut ai = EnemyAI::new(100);
        assert!((ai.health_percent() - 1.0).abs() < 0.01);
        ai.health = 50;
        assert!((ai.health_percent() - 0.5).abs() < 0.01);
    }
}
