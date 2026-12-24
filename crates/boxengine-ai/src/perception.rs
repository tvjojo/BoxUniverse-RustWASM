//! Perception system — sight, hearing, and memory for AI agents.


/// Perception configuration.
#[derive(Debug, Clone)]
pub struct PerceptionConfig {
    /// Field of view angle in radians (e.g. 120° = 2.09 rad).
    pub fov_rad: f32,
    /// Maximum sight distance (metres).
    pub sight_range: f32,
    /// Hearing range (metres).
    pub hearing_range: f32,
    /// Memory duration — how long to remember last known positions (seconds).
    pub memory_duration: f32,
}

impl Default for PerceptionConfig {
    fn default() -> Self {
        Self {
            fov_rad: 2.09, // ~120°
            sight_range: 30.0,
            hearing_range: 20.0,
            memory_duration: 5.0,
        }
    }
}

/// Information about a detected threat.
#[derive(Debug, Clone)]
pub struct ThreatInfo {
    /// Threat entity ID.
    pub entity_id: u32,
    /// Last known position.
    pub position: [f32; 3],
    /// Whether currently visible.
    pub visible: bool,
    /// Distance to threat.
    pub distance: f32,
    /// Whether the threat is facing us (can see us).
    pub facing_us: bool,
    /// Time since last seen (seconds).
    pub time_since_seen: f32,
}

/// Perception state — what an AI agent currently perceives.
#[derive(Debug, Clone)]
pub struct PerceptionState {
    /// Currently visible threats.
    pub visible_threats: Vec<ThreatInfo>,
    /// Last known positions of threats (memory).
    pub memory: Vec<ThreatInfo>,
    /// Current position of this agent.
    pub position: [f32; 3],
    /// Current forward direction.
    pub forward: [f32; 3],
}

impl PerceptionState {
    pub fn new() -> Self {
        Self {
            visible_threats: Vec::new(),
            memory: Vec::new(),
            position: [0.0; 3],
            forward: [0.0, 0.0, 1.0],
        }
    }

    /// Update perception — check which threats are visible.
    pub fn update(&mut self, config: &PerceptionConfig, threats: &[[f32; 3]], dt: f32) {
        self.visible_threats.clear();
        for (i, &threat_pos) in threats.iter().enumerate() {
            let dx = threat_pos[0] - self.position[0];
            let dy = threat_pos[1] - self.position[1];
            let dz = threat_pos[2] - self.position[2];
            let dist = (dx*dx + dy*dy + dz*dz).sqrt();

            // Range check
            if dist > config.sight_range { continue; }

            // FOV check (dot product)
            let dist_h = (dx*dx + dz*dz).sqrt();
            if dist_h < 0.001 { continue; }
            let nd = [dx/dist_h, 0.0, dz/dist_h];
            let dot = nd[0]*self.forward[0] + nd[2]*self.forward[2];
            let half_fov = config.fov_rad * 0.5;
            let in_fov = dot > half_fov.cos();

            let visible = in_fov && dist < config.sight_range;

            let threat = ThreatInfo {
                entity_id: i as u32,
                position: threat_pos,
                visible,
                distance: dist,
                facing_us: false, // Would need threat's forward to compute
                time_since_seen: 0.0,
            };

            if visible {
                self.visible_threats.push(threat.clone());
                // Update memory
                self.update_memory(threat);
            }
        }

        // Age memory
        for m in &mut self.memory {
            m.time_since_seen += dt;
        }
        self.memory.retain(|m| m.time_since_seen < config.memory_duration);
    }

    fn update_memory(&mut self, threat: ThreatInfo) {
        if let Some(existing) = self.memory.iter_mut().find(|m| m.entity_id == threat.entity_id) {
            *existing = threat;
        } else {
            self.memory.push(threat);
        }
    }

    /// Get the closest visible threat.
    pub fn closest_visible(&self) -> Option<&ThreatInfo> {
        self.visible_threats.iter().min_by(|a, b| {
            a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    /// Get the closest remembered threat.
    pub fn closest_memory(&self) -> Option<&ThreatInfo> {
        self.memory.iter().min_by(|a, b| {
            a.distance.partial_cmp(&b.distance).unwrap_or(std::cmp::Ordering::Equal)
        })
    }

    /// Whether we can see any threat.
    pub fn has_visible_threat(&self) -> bool {
        !self.visible_threats.is_empty()
    }

    /// Whether we have any memory of threats.
    pub fn has_memory(&self) -> bool {
        !self.memory.is_empty()
    }
}

impl Default for PerceptionState {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_threat_in_fov() {
        let config = PerceptionConfig::default();
        let mut state = PerceptionState::new();
        state.position = [0.0, 0.0, 0.0];
        state.forward = [0.0, 0.0, 1.0]; // Looking +Z
        let threats = vec![[0.0, 0.0, 10.0]]; // Directly ahead
        state.update(&config, &threats, 0.016);
        assert!(state.has_visible_threat());
        assert_eq!(state.closest_visible().unwrap().entity_id, 0);
    }

    #[test]
    fn ignore_threat_behind() {
        let config = PerceptionConfig::default();
        let mut state = PerceptionState::new();
        state.position = [0.0, 0.0, 0.0];
        state.forward = [0.0, 0.0, 1.0]; // Looking +Z
        let threats = vec![[0.0, 0.0, -10.0]]; // Behind
        state.update(&config, &threats, 0.016);
        assert!(!state.has_visible_threat());
    }

    #[test]
    fn memory_persists_after_losing_sight() {
        let config = PerceptionConfig::default();
        let mut state = PerceptionState::new();
        state.position = [0.0, 0.0, 0.0];
        state.forward = [0.0, 0.0, 1.0];
        // See threat
        let threats = vec![[0.0, 0.0, 10.0]];
        state.update(&config, &threats, 0.016);
        assert!(state.has_visible_threat());
        // Threat moves behind
        let threats = vec![[0.0, 0.0, -10.0]];
        state.update(&config, &threats, 0.016);
        assert!(!state.has_visible_threat());
        // But memory should have it
        assert!(state.has_memory());
    }

    #[test]
    fn memory_ages_and_expires() {
        let mut config = PerceptionConfig::default();
        config.memory_duration = 1.0; // 1 second memory
        let mut state = PerceptionState::new();
        state.position = [0.0, 0.0, 0.0];
        state.forward = [0.0, 0.0, 1.0];
        // See threat briefly
        let threats = vec![[0.0, 0.0, 10.0]];
        state.update(&config, &threats, 0.016);
        assert!(state.has_memory());
        // Time passes, threat gone
        for _ in 0..100 {
            state.update(&config, &[], 0.016);
        }
        // Memory should expire
        assert!(!state.has_memory());
    }
}
