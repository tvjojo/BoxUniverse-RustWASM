//! Animation clips, keyframe sampling and a small mixer (P2-A4 / P2-B1).
//!
//! The module is deliberately renderer-agnostic: a clip targets integer ids,
//! and the consumer (the WASM engine) maps those ids onto scene-graph nodes.
//! This keeps interpolation and blending testable on the host.
//!
//! Supported:
//! * glTF interpolation modes: `STEP`, `LINEAR`, `CUBICSPLINE`
//! * translation / rotation / scale / weights tracks
//! * consumer-defined property channels (P2-B2)
//! * `Once`, `Repeat` and `PingPong` looping, speed, pause and seek
//! * weighted blending of several actions (rotations use shortest-arc nlerp)
//! * fade-in/fade-out/cross-fade ramps and clip event markers (P2-B3)
//!
//! glTF `LINEAR` rotations are sampled with a quaternion slerp, as the spec
//! requires (component-wise lerp would change angular speed).

use std::collections::HashMap;

/// Interpolation between two adjacent keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Interpolation {
    Step,
    Linear,
    CubicSpline,
}

impl Interpolation {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "STEP" | "step" => Some(Self::Step),
            "LINEAR" | "linear" => Some(Self::Linear),
            "CUBICSPLINE" | "cubicspline" | "cubic" => Some(Self::CubicSpline),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Step => "STEP",
            Self::Linear => "LINEAR",
            Self::CubicSpline => "CUBICSPLINE",
        }
    }

    /// How many values one key stores (`CUBICSPLINE` has in/value/out).
    fn keys_per_key(self) -> usize {
        match self {
            Self::CubicSpline => 3,
            _ => 1,
        }
    }
}

/// Which part of a node a track drives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TrackPath {
    Translation,
    Rotation,
    Scale,
    Weights,
    /// Consumer-defined property channel (P2-B2).
    ///
    /// The id is interned by the engine and maps to a concrete object property
    /// (colour, light intensity, roughness, …). The mixer only treats it as a
    /// distinct blend bucket, so the core stays renderer-agnostic.
    Property(u16),
}

impl TrackPath {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "translation" => Some(Self::Translation),
            "rotation" => Some(Self::Rotation),
            "scale" => Some(Self::Scale),
            "weights" => Some(Self::Weights),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Translation => "translation",
            Self::Rotation => "rotation",
            Self::Scale => "scale",
            Self::Weights => "weights",
            Self::Property(_) => "property",
        }
    }

    /// Expected components for the three transform paths. `Weights` and
    /// consumer-defined properties are inferred from the data.
    fn fixed_components(self) -> Option<usize> {
        match self {
            Self::Translation | Self::Scale => Some(3),
            Self::Rotation => Some(4),
            Self::Weights | Self::Property(_) => None,
        }
    }
}

/// What happens when an action reaches its clip duration.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LoopMode {
    /// Hold the final pose and mark the action finished.
    Once,
    /// Wrap around to the start.
    #[default]
    Repeat,
    /// Play forward, then backward.
    PingPong,
}

impl LoopMode {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "once" | "Once" | "clamp" => Some(Self::Once),
            "repeat" | "Repeat" | "loop" => Some(Self::Repeat),
            "pingpong" | "PingPong" | "ping-pong" | "ping_pong" => Some(Self::PingPong),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Once => "once",
            Self::Repeat => "repeat",
            Self::PingPong => "pingpong",
        }
    }

    /// Map an unbounded action time into `0..=duration`.
    pub fn wrap_time(self, time: f32, duration: f32) -> f32 {
        if duration <= 0.0 || !time.is_finite() {
            return 0.0;
        }
        match self {
            Self::Once => time.clamp(0.0, duration),
            Self::Repeat => time.rem_euclid(duration),
            Self::PingPong => {
                let cycle = duration * 2.0;
                let t = time.rem_euclid(cycle);
                if t > duration {
                    cycle - t
                } else {
                    t
                }
            }
        }
    }
}

/// One keyed channel. `values` is flat and `components` floats per key
/// (`CUBICSPLINE` stores three keys per key time: in-tangent, value, tangent).
#[derive(Debug, Clone)]
pub struct KeyframeTrack {
    pub path: TrackPath,
    pub times: Vec<f32>,
    pub values: Vec<f32>,
    pub components: usize,
    pub interpolation: Interpolation,
}

/// Maximum components a single track can drive.
///
/// Quaternions use 4; morph-target weight tracks use one component per target
/// (glTF sample models go up to 8, so 16 leaves headroom).
pub const MAX_COMPONENTS: usize = 16;

impl KeyframeTrack {
    /// Build a track, validating key/value counts against the path.
    pub fn new(
        path: TrackPath,
        times: Vec<f32>,
        values: Vec<f32>,
        interpolation: Interpolation,
    ) -> Result<Self, String> {
        if times.is_empty() {
            return Err("animation track has no keys".into());
        }
        if !times.windows(2).all(|window| window[0] <= window[1]) {
            return Err("animation key times must be sorted".into());
        }

        let multiplier = interpolation.keys_per_key();
        let per_key = values.len() / times.len();
        if per_key == 0 || values.len() % times.len() != 0 {
            return Err(format!(
                "animation track has {} values for {} keys",
                values.len(),
                times.len()
            ));
        }
        if per_key % multiplier != 0 {
            return Err(format!(
                "animation track has {} values per key for {} interpolation",
                per_key,
                interpolation.as_str()
            ));
        }
        let components = per_key / multiplier;
        if components == 0 || components > MAX_COMPONENTS {
            return Err(format!(
                "animation track drives {components} components (max {MAX_COMPONENTS})"
            ));
        }
        if let Some(expected) = path.fixed_components() {
            if components != expected {
                return Err(format!(
                    "{} track has {components} components, expected {expected}",
                    path.as_str()
                ));
            }
        }

        Ok(Self {
            path,
            times,
            values,
            components,
            interpolation,
        })
    }

    /// Last key time in seconds.
    pub fn duration(&self) -> f32 {
        self.times.last().copied().unwrap_or(0.0)
    }

    /// Sample at `time` (already loop-wrapped by the caller).
    ///
    /// Returns the number of components written, or `0` when the track has
    /// no keys. Values outside the key range clamp to the first/last key.
    pub fn sample(&self, time: f32, out: &mut [f32; MAX_COMPONENTS]) -> usize {
        let key_count = self.times.len();
        if key_count == 0 {
            return 0;
        }
        if key_count == 1 {
            let component = self.components;
            for i in 0..component {
                out[i] = self.values[self.key_slot(0, 1, i)];
            }
            return component;
        }

        // `partition_point` returns the first key strictly after `time`.
        let upper = self.times.partition_point(|&key| key <= time);
        if upper == 0 {
            for i in 0..self.components {
                out[i] = self.values[self.key_slot(0, 1, i)];
            }
            return self.components;
        }
        if upper >= key_count {
            let last = key_count - 1;
            for i in 0..self.components {
                out[i] = self.values[self.key_slot(last, 1, i)];
            }
            return self.components;
        }

        let lower = upper - 1;
        let t0 = self.times[lower];
        let t1 = self.times[upper];
        let span = (t1 - t0).max(f32::EPSILON);
        let t = ((time - t0) / span).clamp(0.0, 1.0);

        match self.interpolation {
            Interpolation::Step => {
                for i in 0..self.components {
                    out[i] = self.values[self.key_slot(lower, 1, i)];
                }
            }
            Interpolation::Linear if self.path == TrackPath::Rotation => {
                let a = self.key_quaternion(lower);
                let b = self.key_quaternion(upper);
                let value = a.slerp(b, t);
                write_quaternion(out, value);
            }
            Interpolation::Linear => {
                for i in 0..self.components {
                    let a = self.values[self.key_slot(lower, 1, i)];
                    let b = self.values[self.key_slot(upper, 1, i)];
                    out[i] = a + (b - a) * t;
                }
            }
            Interpolation::CubicSpline => {
                let t2 = t * t;
                let t3 = t2 * t;
                let h00 = 2.0 * t3 - 3.0 * t2 + 1.0;
                let h10 = t3 - 2.0 * t2 + t;
                let h01 = -2.0 * t3 + 3.0 * t2;
                let h11 = t3 - t2;
                for i in 0..self.components {
                    let p0 = self.values[self.key_slot(lower, 1, i)];
                    let p1 = self.values[self.key_slot(upper, 1, i)];
                    // glTF tangent scaling: tangents are per second.
                    let m0 = self.values[self.key_slot(lower, 2, i)] * span;
                    let m1 = self.values[self.key_slot(upper, 0, i)] * span;
                    out[i] = h00 * p0 + h10 * m0 + h01 * p1 + h11 * m1;
                }
                if self.path == TrackPath::Rotation {
                    *out = normalized_quaternion(*out);
                }
            }
        }
        self.components
    }

    /// Flat index for `key`'s `part` (0 = in-tangent, 1 = value, 2 = out).
    ///
    /// Only `CUBICSPLINE` stores three slots per key; the other modes have a
    /// single slot, which occupies the `part = 0` position.
    fn key_slot(&self, key: usize, part: usize, component: usize) -> usize {
        let slots = self.interpolation.keys_per_key();
        let stride = self.components * slots;
        let part = if slots == 1 { 0 } else { part };
        key * stride + part * self.components + component
    }

    fn key_quaternion(&self, key: usize) -> glam::Quat {
        let base = self.key_slot(key, 1, 0);
        glam::Quat::from_array([
            self.values[base],
            self.values[base + 1],
            self.values[base + 2],
            self.values[base + 3],
        ])
    }
}

/// A sampled value the mixer wants applied to `target`'s `path`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub target: usize,
    pub path: TrackPath,
    pub value: [f32; MAX_COMPONENTS],
    /// Number of meaningful floats in `value`.
    pub components: usize,
}

/// A track bound to a consumer-defined target id.
#[derive(Debug, Clone)]
pub struct TrackBinding {
    pub target: usize,
    pub track: KeyframeTrack,
}

/// A marker on a clip timeline (P2-B3).
///
/// The mixer reports the marker whenever playback crosses `time` in the
/// forward direction. Instructions (footsteps, weapon hits, UI cues) can poll
/// [`AnimationMixer::take_events`] after each update.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipEvent {
    /// Clip-local seconds.
    pub time: f32,
    pub name: String,
}

/// A named set of tracks with a shared duration.
#[derive(Debug, Clone)]
pub struct Clip {
    pub name: String,
    pub tracks: Vec<TrackBinding>,
    pub duration: f32,
    pub events: Vec<ClipEvent>,
}

impl Clip {
    pub fn new(name: impl Into<String>, tracks: Vec<TrackBinding>) -> Self {
        let duration = tracks
            .iter()
            .map(|binding| binding.track.duration())
            .fold(0.0f32, f32::max);
        Self {
            name: name.into(),
            tracks,
            duration,
            events: Vec::new(),
        }
    }

    /// Create a clip with an explicit duration, to be filled by
    /// [`AnimationMixer::add_track`] (P2-B2 runtime clips).
    pub fn empty(name: impl Into<String>, duration: f32) -> Self {
        Self {
            name: name.into(),
            tracks: Vec::new(),
            duration: if duration.is_finite() {
                duration.max(0.0)
            } else {
                0.0
            },
            events: Vec::new(),
        }
    }

    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    /// Add a timeline marker. Empty names and invalid times are rejected.
    pub fn add_event(&mut self, time: f32, name: impl Into<String>) -> bool {
        let name = name.into();
        if name.trim().is_empty() || !time.is_finite() || time < 0.0 {
            return false;
        }
        self.events.push(ClipEvent { time, name });
        // Stable sort keeps the insertion order of markers at equal times.
        self.events.sort_by(|a, b| a.time.total_cmp(&b.time));
        true
    }
}

/// Stable id returned by [`AnimationMixer::play`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ActionId(pub u32);

/// One playing instance of a clip.
#[derive(Debug, Clone)]
pub struct Action {
    pub clip: usize,
    /// Unbounded local time; the loop mode maps it into the clip.
    pub time: f32,
    pub speed: f32,
    pub weight: f32,
    pub loop_mode: LoopMode,
    pub paused: bool,
    pub finished: bool,
    alive: bool,
    fade: Option<Fade>,
}

/// Linear weight ramp applied on mixer time (P2-B3).
#[derive(Debug, Clone, Copy)]
struct Fade {
    from: f32,
    to: f32,
    duration: f32,
    elapsed: f32,
}

impl Action {
    /// Clip-local time after loop wrapping.
    pub fn local_time(&self, duration: f32) -> f32 {
        self.loop_mode.wrap_time(self.time, duration)
    }
}

/// A clip marker crossed during [`AnimationMixer::update`] (P2-B3).
#[derive(Debug, Clone, PartialEq)]
pub struct MixerEvent {
    /// Action that crossed the marker.
    pub action: ActionId,
    /// Clip index the marker belongs to.
    pub clip: usize,
    /// Marker name.
    pub name: String,
    /// Clip-local marker time in seconds.
    pub time: f32,
}

/// Read the quaternion stored in the first four components of a track sample.
fn quaternion_from(value: &[f32; MAX_COMPONENTS]) -> glam::Quat {
    glam::Quat::from_array([value[0], value[1], value[2], value[3]])
}

/// Store a quaternion back into the first four components of a track sample.
fn write_quaternion(target: &mut [f32; MAX_COMPONENTS], value: glam::Quat) {
    target[..4].copy_from_slice(&value.to_array());
}

/// Normalise a quaternion, falling back to identity for a zero-length input
/// (glam's `normalize` divides by the length, so the guard is required).
fn normalized_quaternion(value: [f32; MAX_COMPONENTS]) -> [f32; MAX_COMPONENTS] {
    let quaternion = quaternion_from(&value);
    if quaternion.length_squared() > f32::EPSILON {
        let mut out = value;
        write_quaternion(&mut out, quaternion.normalize());
        out
    } else {
        let mut out = [0.0; MAX_COMPONENTS];
        write_quaternion(&mut out, glam::Quat::IDENTITY);
        out
    }
}

/// Mixer output accumulator for one `(target, path)` pair.
#[derive(Debug, Clone, Copy)]
struct Accumulator {
    value: [f32; MAX_COMPONENTS],
    weight: f32,
    components: usize,
}

/// Owns clips and actions and produces blended samples each update.
#[derive(Debug, Default)]
pub struct AnimationMixer {
    clips: Vec<Clip>,
    actions: Vec<Action>,
    events: Vec<MixerEvent>,
}

impl AnimationMixer {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_clip(&mut self, clip: Clip) -> usize {
        self.clips.push(clip);
        self.clips.len() - 1
    }

    /// Add a clip with an explicit duration (P2-B2 runtime clips).
    pub fn add_empty_clip(&mut self, name: impl Into<String>, duration: f32) -> usize {
        self.clips.push(Clip::empty(name, duration));
        self.clips.len() - 1
    }

    pub fn clips(&self) -> &[Clip] {
        &self.clips
    }

    pub fn clip(&self, index: usize) -> Option<&Clip> {
        self.clips.get(index)
    }

    pub fn clip_mut(&mut self, index: usize) -> Option<&mut Clip> {
        self.clips.get_mut(index)
    }

    pub fn clip_index(&self, name: &str) -> Option<usize> {
        self.clips.iter().position(|clip| clip.name == name)
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    /// Append a track to an existing clip (P2-B2).
    ///
    /// The clip grows to cover the track when the track is longer than the
    /// declared duration, so runtime-created clips can be filled in any order.
    pub fn add_track(&mut self, clip: usize, binding: TrackBinding) -> bool {
        let Some(clip) = self.clips.get_mut(clip) else {
            return false;
        };
        clip.duration = clip.duration.max(binding.track.duration());
        clip.tracks.push(binding);
        true
    }

    /// Start `clip`; returns `None` for an out-of-range clip index.
    pub fn play(&mut self, clip: usize, loop_mode: LoopMode, speed: f32) -> Option<ActionId> {
        if clip >= self.clips.len() {
            return None;
        }
        self.actions.push(Action {
            clip,
            time: 0.0,
            speed,
            weight: 1.0,
            loop_mode,
            paused: false,
            finished: false,
            alive: true,
            fade: None,
        });
        Some(ActionId((self.actions.len() - 1) as u32))
    }

    /// First live action of `clip` (the one fades and weights act on).
    pub fn first_action(&self, clip: usize) -> Option<ActionId> {
        self.actions
            .iter()
            .enumerate()
            .find(|(_, action)| action.alive && action.clip == clip)
            .map(|(index, _)| ActionId(index as u32))
    }

    /// Current weight of the first live action of `clip`.
    pub fn clip_weight(&self, clip: usize) -> Option<f32> {
        self.actions
            .iter()
            .find(|action| action.alive && action.clip == clip)
            .map(|action| action.weight)
    }

    /// Overwrite the weight of every live action of `clip`; returns the count.
    ///
    /// An explicit weight cancels any in-flight fade so a slider is not fought
    /// by a ramp.
    pub fn set_clip_weight(&mut self, clip: usize, weight: f32) -> usize {
        if !weight.is_finite() {
            return 0;
        }
        let weight = weight.clamp(0.0, 1.0);
        self.actions
            .iter_mut()
            .filter(|action| action.alive && action.clip == clip)
            .map(|action| {
                action.weight = weight;
                action.fade = None;
                action
            })
            .count()
    }

    /// Ramp `action` from its current weight to `1` over `duration` seconds.
    pub fn fade_in(&mut self, id: ActionId, duration: f32) -> bool {
        self.start_fade(id, 1.0, duration)
    }

    /// Ramp `action` from its current weight to `0`; it stops at the end.
    pub fn fade_out(&mut self, id: ActionId, duration: f32) -> bool {
        self.start_fade(id, 0.0, duration)
    }

    fn start_fade(&mut self, id: ActionId, to: f32, duration: f32) -> bool {
        if !duration.is_finite() || duration < 0.0 {
            return false;
        }
        let Some(action) = self.action_mut(id) else {
            return false;
        };
        if duration == 0.0 {
            action.weight = to;
            action.fade = None;
            if to <= 0.0 {
                action.alive = false;
            }
            return true;
        }
        action.fade = Some(Fade {
            from: action.weight,
            to,
            duration,
            elapsed: 0.0,
        });
        true
    }

    /// Fade `from` out while fading `to` in over the same `duration`.
    pub fn cross_fade(&mut self, from: ActionId, to: ActionId, duration: f32) -> bool {
        if from == to {
            return self.fade_in(to, duration);
        }
        if !self.fade_out(from, duration) {
            return false;
        }
        self.fade_in(to, duration)
    }

    /// Cross-fade the first live actions of two clips (P2-B3).
    pub fn cross_fade_clips(&mut self, from: usize, to: usize, duration: f32) -> bool {
        let Some(from_action) = self.first_action(from) else {
            return false;
        };
        let Some(to_action) = self.first_action(to) else {
            return false;
        };
        self.cross_fade(from_action, to_action, duration)
    }

    /// Drain markers crossed since the last call (P2-B3).
    pub fn take_events(&mut self) -> Vec<MixerEvent> {
        std::mem::take(&mut self.events)
    }

    pub fn pending_event_count(&self) -> usize {
        self.events.len()
    }

    pub fn action(&self, id: ActionId) -> Option<&Action> {
        self.actions.get(id.0 as usize).filter(|action| action.alive)
    }

    pub fn action_mut(&mut self, id: ActionId) -> Option<&mut Action> {
        self.actions
            .get_mut(id.0 as usize)
            .filter(|action| action.alive)
    }

    /// Stop every live action of `clip`; returns how many were stopped.
    pub fn stop_clip(&mut self, clip: usize) -> usize {
        let mut stopped = 0;
        for action in &mut self.actions {
            if action.alive && action.clip == clip {
                action.alive = false;
                stopped += 1;
            }
        }
        stopped
    }

    pub fn stop(&mut self, id: ActionId) -> bool {
        match self.action_mut(id) {
            Some(action) => {
                action.alive = false;
                true
            }
            None => false,
        }
    }

    pub fn is_playing_clip(&self, clip: usize) -> bool {
        self.actions.iter().any(|action| {
            action.alive && !action.finished && !action.paused && action.clip == clip
        })
    }

    pub fn active_action_count(&self) -> usize {
        self.actions.iter().filter(|action| action.alive).count()
    }

    /// Live actions currently playing `clip` (including paused ones).
    pub fn clip_action_count(&self, clip: usize) -> usize {
        self.actions
            .iter()
            .filter(|action| action.alive && action.clip == clip)
            .count()
    }

    /// Pause or resume every live action of `clip`; returns the count.
    pub fn pause_clip(&mut self, clip: usize, paused: bool) -> usize {
        self.actions
            .iter_mut()
            .filter(|action| action.alive && action.clip == clip)
            .map(|action| {
                action.paused = paused;
                action
            })
            .count()
    }

    /// Change playback speed of every live action of `clip`.
    pub fn set_clip_speed(&mut self, clip: usize, speed: f32) -> usize {
        if !speed.is_finite() {
            return 0;
        }
        self.actions
            .iter_mut()
            .filter(|action| action.alive && action.clip == clip)
            .map(|action| {
                action.speed = speed;
                action
            })
            .count()
    }

    /// Change loop mode of every live action of `clip`.
    pub fn set_clip_loop(&mut self, clip: usize, loop_mode: LoopMode) -> usize {
        self.actions
            .iter_mut()
            .filter(|action| action.alive && action.clip == clip)
            .map(|action| {
                action.loop_mode = loop_mode;
                action.finished = false;
                action
            })
            .count()
    }

    /// Seek every live action of `clip` to `time` (clip-local seconds).
    pub fn seek_clip(&mut self, clip: usize, time: f32) -> usize {
        if !time.is_finite() {
            return 0;
        }
        self.actions
            .iter_mut()
            .filter(|action| action.alive && action.clip == clip)
            .map(|action| {
                action.time = time.max(0.0);
                action.finished = false;
                action
            })
            .count()
    }

    /// Clip-local time of the first live action, or `None` when not playing.
    pub fn clip_time(&self, clip: usize) -> Option<f32> {
        let action = self
            .actions
            .iter()
            .find(|action| action.alive && action.clip == clip)?;
        let duration = self.clips.get(action.clip)?.duration;
        Some(action.local_time(duration))
    }

    /// Advance every live action by `dt` and return the blended pose.
    ///
    /// `dt = 0` re-samples without advancing, which is what a seek needs.
    /// Markers crossed by this step are queued for [`Self::take_events`].
    pub fn update(&mut self, dt: f32) -> Vec<Sample> {
        let dt = if dt.is_finite() { dt.max(0.0) } else { 0.0 };
        let mut accumulators: HashMap<(usize, TrackPath), Accumulator> = HashMap::new();

        for (index, action) in self.actions.iter_mut().enumerate() {
            if !action.alive {
                continue;
            }
            let Some(clip) = self.clips.get(action.clip) else {
                continue;
            };
            let duration = clip.duration;
            let action_id = ActionId(index as u32);

            // Fades run on mixer time (and therefore keep ramping while the
            // action itself is paused), matching three.js crossfades.
            if let Some(fade) = action.fade {
                let elapsed = fade.elapsed + dt;
                let t = if fade.duration <= 0.0 {
                    1.0
                } else {
                    (elapsed / fade.duration).clamp(0.0, 1.0)
                };
                action.weight = fade.from + (fade.to - fade.from) * t;
                if t >= 1.0 {
                    action.weight = fade.to;
                    action.fade = None;
                    if action.weight <= 0.0 {
                        action.alive = false;
                    }
                } else {
                    action.fade = Some(Fade { elapsed, ..fade });
                }
            }
            if !action.alive {
                continue;
            }

            let previous_time = action.time;
            if !action.paused {
                action.time += dt * action.speed;
                if action.time < 0.0 {
                    action.time = 0.0;
                }
                if action.loop_mode == LoopMode::Once && action.time >= duration {
                    action.time = duration;
                    action.finished = true;
                }
            }
            if !action.paused && action.time > previous_time {
                collect_action_events(
                    &mut self.events,
                    action_id,
                    action.clip,
                    clip,
                    previous_time,
                    action.time,
                    action.loop_mode,
                );
            }
            if action.weight <= 0.0 {
                continue;
            }

            let local_time = action.local_time(duration);
            for binding in &clip.tracks {
                let track = &binding.track;
                let mut value = [0.0f32; MAX_COMPONENTS];
                let components = track.sample(local_time, &mut value);
                if components == 0 {
                    continue;
                }

                let entry = accumulators
                    .entry((binding.target, track.path))
                    .or_insert(Accumulator {
                        value: [0.0; MAX_COMPONENTS],
                        weight: 0.0,
                        components,
                    });
                // Accumulators for the same path always agree on components
                // (validated at load), but guard anyway.
                entry.components = components;
                let weight = action.weight;

                if track.path == TrackPath::Rotation {
                    let current = quaternion_from(&entry.value);
                    let mut sample = quaternion_from(&value);
                    if entry.weight > 0.0 && current.dot(sample) < 0.0 {
                        sample = -sample;
                    }
                    let blended = current * (entry.weight / (entry.weight + weight))
                        + sample * (weight / (entry.weight + weight));
                    write_quaternion(&mut entry.value, blended);
                } else {
                    for i in 0..components {
                        entry.value[i] += value[i] * weight;
                    }
                }
                entry.weight += weight;
            }
        }

        let mut samples: Vec<Sample> = accumulators
            .into_iter()
            .filter_map(|((target, path), mut accumulator)| {
                if accumulator.weight <= 0.0 {
                    return None;
                }
                if path == TrackPath::Rotation {
                    accumulator.value = normalized_quaternion(accumulator.value);
                } else {
                    for value in accumulator
                        .value
                        .iter_mut()
                        .take(accumulator.components)
                    {
                        *value /= accumulator.weight;
                    }
                }
                Some(Sample {
                    target,
                    path,
                    value: accumulator.value,
                    components: accumulator.components,
                })
            })
            .collect();

        // HashMap order is not deterministic; a stable order makes tests and
        // frame-to-frame comparisons reproducible.
        samples.sort_by_key(|sample| (sample.target, sample.path));
        samples
    }
}

/// Defensive cap so a pathological `dt`/speed cannot allocate unbounded event
/// spam in one update.
const MAX_EVENTS_PER_UPDATE: usize = 1024;

/// Queue markers crossed between two unbounded action times.
///
/// Events only fire while playback moves forward; reversed speed and seeks
/// produce no markers. `Repeat` uses loop-count math so a large step still
/// reports every occurrence, while `PingPong` reports the forward half of each
/// cycle only.
fn collect_action_events(
    out: &mut Vec<MixerEvent>,
    action: ActionId,
    clip_index: usize,
    clip: &Clip,
    previous: f32,
    current: f32,
    loop_mode: LoopMode,
) {
    let duration = clip.duration;
    if clip.events.is_empty() || duration <= 0.0 || current <= previous {
        return;
    }

    let push = |out: &mut Vec<MixerEvent>, event: &ClipEvent| {
        if out.len() >= MAX_EVENTS_PER_UPDATE {
            return;
        }
        out.push(MixerEvent {
            action,
            clip: clip_index,
            name: event.name.clone(),
            time: event.time,
        });
    };
    let fire_range = |out: &mut Vec<MixerEvent>, from: f32, to: f32| {        if to <= from {
            return;
        }
        for event in &clip.events {
            if event.time > from && event.time <= to {
                push(out, event);
            }
        }
    };

    match loop_mode {
        LoopMode::Once => {
            fire_range(out, previous, current.min(duration));
        }
        LoopMode::Repeat => {
            let start_loop = (previous / duration).floor();
            let end_loop = (current / duration).floor();
            let previous_local = previous - start_loop * duration;
            let current_local = current - end_loop * duration;

            if end_loop <= start_loop {
                fire_range(out, previous_local, current_local);
            } else {
                // Tail of the first loop, every complete loop in between, then
                // the head of the final loop.
                fire_range(out, previous_local, duration);
                let full_loops = ((end_loop - start_loop - 1.0).max(0.0) as usize)
                    .min(MAX_EVENTS_PER_UPDATE);
                for _ in 0..full_loops {
                    for event in &clip.events {
                        push(out, event);
                    }
                }
                fire_range(out, 0.0, current_local);
            }
        }
        LoopMode::PingPong => {
            let cycle = duration * 2.0;
            let first = (previous / cycle).floor();
            let last = (current / cycle).floor();
            let mut index = first;
            let mut iterations = 0;
            while index <= last && iterations < MAX_EVENTS_PER_UPDATE {
                let cycle_start = index * cycle;
                let from = previous.max(cycle_start);
                let to = current.min(cycle_start + duration);
                if to > from {
                    fire_range(out, from - cycle_start, to - cycle_start);
                }
                index += 1.0;
                iterations += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn track(path: TrackPath, times: &[f32], values: &[f32], interpolation: Interpolation) -> KeyframeTrack {
        KeyframeTrack::new(path, times.to_vec(), values.to_vec(), interpolation).expect("track")
    }

    fn sample(track: &KeyframeTrack, time: f32) -> [f32; MAX_COMPONENTS] {
        let mut out = [0.0; MAX_COMPONENTS];
        track.sample(time, &mut out);
        out
    }

    #[test]
    fn interpolation_names_round_trip() {
        for name in ["STEP", "LINEAR", "CUBICSPLINE"] {
            let interpolation = Interpolation::parse(name).expect(name);
            assert_eq!(interpolation.as_str(), name);
        }
        assert!(Interpolation::parse("bogus").is_none());
    }

    #[test]
    fn linear_translation_interpolates_between_keys() {
        let track = track(
            TrackPath::Translation,
            &[0.0, 1.0],
            &[0.0, 0.0, 0.0, 10.0, 0.0, 0.0],
            Interpolation::Linear,
        );
        assert_eq!(track.duration(), 1.0);
        assert_eq!(sample(&track, 0.25)[0], 2.5);
        assert_eq!(sample(&track, 0.5)[0], 5.0);
        // Outside the range clamps to the end keys.
        assert_eq!(sample(&track, -1.0)[0], 0.0);
        assert_eq!(sample(&track, 2.0)[0], 10.0);
    }

    #[test]
    fn step_holds_the_previous_key() {
        let track = track(
            TrackPath::Scale,
            &[0.0, 1.0],
            &[1.0, 1.0, 1.0, 2.0, 2.0, 2.0],
            Interpolation::Step,
        );
        assert_eq!(&sample(&track, 0.999)[..3], &[1.0, 1.0, 1.0]);
        assert_eq!(&sample(&track, 1.0)[..3], &[2.0, 2.0, 2.0]);
    }

    #[test]
    fn linear_rotation_uses_slerp() {
        let quarter = std::f32::consts::FRAC_PI_2;
        let track = track(
            TrackPath::Rotation,
            &[0.0, 1.0],
            &[
                0.0, 0.0, 0.0, 1.0,
                0.0, 0.0, (quarter * 0.5).sin(), (quarter * 0.5).cos(),
            ],
            Interpolation::Linear,
        );
        let value = sample(&track, 0.5);
        // Halfway to 90° is 45°: z = sin(22.5°).
        assert!((value[2] - (std::f32::consts::FRAC_PI_8).sin()).abs() < 1.0e-5);
        assert!((value[3] - (std::f32::consts::FRAC_PI_8).cos()).abs() < 1.0e-5);
    }

    #[test]
    fn cubic_spline_hits_its_keys_and_uses_tangents() {
        // Keys: 0 at t=0, 10 at t=1; zero tangents.
        let linear = track(
            TrackPath::Translation,
            &[0.0, 1.0],
            &[
                0.0, 0.0, 0.0, // in-tangent at key 0
                0.0, 0.0, 0.0, // value at key 0
                0.0, 0.0, 0.0, // out-tangent at key 0
                0.0, 0.0, 0.0, // in-tangent at key 1
                10.0, 0.0, 0.0, // value at key 1
                0.0, 0.0, 0.0, // out-tangent at key 1
            ],
            Interpolation::CubicSpline,
        );
        assert!((sample(&linear, 0.0)[0] - 0.0).abs() < 1.0e-6);
        assert!((sample(&linear, 1.0)[0] - 10.0).abs() < 1.0e-6);
        assert!((sample(&linear, 0.5)[0] - 5.0).abs() < 1.0e-6);

        // A positive outgoing tangent lifts the midpoint above linear.
        let curved = track(
            TrackPath::Translation,
            &[0.0, 1.0],
            &[
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 10.0, 0.0, 0.0,
                0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 0.0, 0.0,
            ],
            Interpolation::CubicSpline,
        );
        assert!(sample(&curved, 0.5)[0] > 5.0);
    }

    #[test]
    fn invalid_track_shapes_are_rejected() {
        assert!(KeyframeTrack::new(
            TrackPath::Translation,
            vec![],
            vec![0.0, 0.0, 0.0],
            Interpolation::Linear
        )
        .is_err());
        assert!(KeyframeTrack::new(
            TrackPath::Rotation,
            vec![0.0, 1.0],
            vec![0.0, 0.0, 0.0],
            Interpolation::Linear
        )
        .is_err());
        assert!(KeyframeTrack::new(
            TrackPath::Translation,
            vec![0.0, 1.0],
            vec![0.0, 0.0],
            Interpolation::Linear
        )
        .is_err());
    }

    #[test]
    fn clip_duration_is_the_longest_track() {
        let clip = Clip::new(
            "walk",
            vec![
                TrackBinding {
                    target: 0,
                    track: track(
                        TrackPath::Translation,
                        &[0.0, 0.5],
                        &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                        Interpolation::Linear,
                    ),
                },
                TrackBinding {
                    target: 1,
                    track: track(
                        TrackPath::Rotation,
                        &[0.0, 2.0],
                        &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0],
                        Interpolation::Linear,
                    ),
                },
            ],
        );
        assert_eq!(clip.duration, 2.0);
        assert_eq!(clip.track_count(), 2);
    }

    fn translation_clip(name: &str, from: f32, to: f32) -> Clip {
        Clip::new(
            name,
            vec![TrackBinding {
                target: 7,
                track: track(
                    TrackPath::Translation,
                    &[0.0, 1.0],
                    &[from, 0.0, 0.0, to, 0.0, 0.0],
                    Interpolation::Linear,
                ),
            }],
        )
    }

    #[test]
    fn repeat_loops_and_pingpongs_loop_time() {
        assert_eq!(LoopMode::Repeat.wrap_time(1.25, 1.0), 0.25);
        assert_eq!(LoopMode::PingPong.wrap_time(1.25, 1.0), 0.75);
        assert_eq!(LoopMode::PingPong.wrap_time(1.75, 1.0), 0.25);
        assert_eq!(LoopMode::Repeat.wrap_time(-0.25, 1.0), 0.75);
        assert_eq!(LoopMode::Once.wrap_time(4.0, 1.0), 1.0);
    }

    #[test]
    fn action_playback_honours_speed_pause_and_seek() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(translation_clip("move", 0.0, 10.0));
        let action = mixer.play(clip, LoopMode::Repeat, 2.0).expect("play");

        mixer.update(0.25);
        assert!((mixer.action(action).unwrap().time - 0.5).abs() < 1.0e-6);
        let samples = mixer.update(0.0);
        assert!((samples[0].value[0] - 5.0).abs() < 1.0e-6);

        mixer.action_mut(action).unwrap().paused = true;
        mixer.update(1.0);
        assert!((mixer.action(action).unwrap().time - 0.5).abs() < 1.0e-6);

        mixer.action_mut(action).unwrap().time = 0.9;
        let samples = mixer.update(0.0);
        assert!((samples[0].value[0] - 9.0).abs() < 1.0e-6);

        assert!(mixer.stop(action));
        assert!(mixer.update(0.0).is_empty());
    }

    #[test]
    fn once_mode_clamps_and_reports_finished() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(translation_clip("once", 0.0, 10.0));
        let action = mixer.play(clip, LoopMode::Once, 1.0).expect("play");

        let samples = mixer.update(2.0);
        assert!((samples[0].value[0] - 10.0).abs() < 1.0e-6);
        let state = mixer.action(action).unwrap();
        assert!(state.finished);
        assert_eq!(state.time, 1.0);
        assert!(!mixer.is_playing_clip(clip), "finished Once action is idle");
    }

    #[test]
    fn two_actions_blend_by_weight() {
        let mut mixer = AnimationMixer::new();
        let a = mixer.add_clip(translation_clip("a", 0.0, 0.0));
        let b = mixer.add_clip(translation_clip("b", 2.0, 2.0));
        let action_a = mixer.play(a, LoopMode::Once, 1.0).expect("a");
        let action_b = mixer.play(b, LoopMode::Once, 1.0).expect("b");
        mixer.action_mut(action_a).unwrap().weight = 0.25;
        mixer.action_mut(action_b).unwrap().weight = 0.75;

        let samples = mixer.update(0.0);
        assert_eq!(samples.len(), 1);
        assert!((samples[0].value[0] - 1.5).abs() < 1.0e-6);

        // A zero-weight action contributes nothing.
        mixer.action_mut(action_b).unwrap().weight = 0.0;
        let samples = mixer.update(0.0);
        assert!((samples[0].value[0] - 0.0).abs() < 1.0e-6);
    }

    #[test]
    fn weights_track_supports_more_than_four_components() {
        // Six morph targets: glTF stores all weights in one track.
        let track = track(
            TrackPath::Weights,
            &[0.0, 1.0],
            &[
                0.0, 0.0, 0.0, 0.0, 0.0, 0.0, // key 0
                1.0, 0.5, 0.25, 0.0, 0.0, 0.75, // key 1
            ],
            Interpolation::Linear,
        );
        assert_eq!(track.components, 6);
        let midway = sample(&track, 0.5);
        assert!((midway[0] - 0.5).abs() < 1.0e-6);
        assert!((midway[1] - 0.25).abs() < 1.0e-6);
        assert!((midway[5] - 0.375).abs() < 1.0e-6);
    }

    #[test]
    fn blend_is_deterministically_ordered_by_target() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(Clip::new(
            "two",
            vec![
                TrackBinding {
                    target: 4,
                    track: track(
                        TrackPath::Scale,
                        &[0.0],
                        &[1.0, 1.0, 1.0],
                        Interpolation::Linear,
                    ),
                },
                TrackBinding {
                    target: 2,
                    track: track(
                        TrackPath::Translation,
                        &[0.0],
                        &[0.0, 0.0, 0.0],
                        Interpolation::Linear,
                    ),
                },
            ],
        ));
        mixer.play(clip, LoopMode::Repeat, 1.0);
        let samples = mixer.update(0.0);
        assert_eq!(
            samples.iter().map(|s| s.target).collect::<Vec<_>>(),
            vec![2, 4]
        );
    }

    #[test]
    fn stop_clip_stops_all_its_actions() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(translation_clip("twice", 0.0, 10.0));
        mixer.play(clip, LoopMode::Repeat, 1.0);
        mixer.play(clip, LoopMode::Repeat, 1.0);
        assert_eq!(mixer.stop_clip(clip), 2);
        assert!(!mixer.is_playing_clip(clip));
        assert!(mixer.update(0.0).is_empty());
    }

    #[test]
    fn clip_level_controls_reach_every_action() {
        let mut mixer = AnimationMixer::new();
        let first = mixer.add_clip(translation_clip("first", 0.0, 10.0));
        let second = mixer.add_clip(translation_clip("second", 0.0, 20.0));
        mixer.play(first, LoopMode::Repeat, 1.0);
        mixer.play(first, LoopMode::Repeat, 1.0);
        mixer.play(second, LoopMode::Repeat, 1.0);

        assert_eq!(mixer.pause_clip(first, true), 2);
        assert!(!mixer.is_playing_clip(first), "paused is not playing");
        assert_eq!(mixer.set_clip_speed(first, 2.0), 2);
        assert_eq!(mixer.set_clip_loop(first, LoopMode::PingPong), 2);
        assert_eq!(mixer.seek_clip(first, 0.25), 2);
        assert_eq!(mixer.clip_time(first), Some(0.25));
        assert_eq!(mixer.clip_time(second), Some(0.0));

        // Stop the other clip so the sample is not a blend of both.
        mixer.stop_clip(second);
        let samples = mixer.update(0.0);
        let first_sample = samples.iter().find(|sample| sample.target == 7).expect("sample");
        assert!((first_sample.value[0] - 2.5).abs() < 1.0e-6);

        // Non-finite input is ignored rather than poisoning the clock.
        assert_eq!(mixer.set_clip_speed(first, f32::NAN), 0);
        assert_eq!(mixer.seek_clip(first, f32::INFINITY), 0);
        assert_eq!(mixer.clip_time(99), None);
    }

    // --- P2-B2: property channels ---------------------------------------

    #[test]
    fn property_path_is_an_opaque_blend_bucket() {
        let mut mixer = AnimationMixer::new();
        let mut clip = Clip::empty("runtime", 1.0);
        assert!(clip.add_event(0.5, "half"));
        let index = mixer.add_clip(clip);
        assert!(mixer.add_track(
            index,
            TrackBinding {
                target: 3,
                track: track(
                    TrackPath::Property(7),
                    &[0.0, 1.0],
                    &[0.0, 0.0, 0.0, 8.0, 0.0, 0.0],
                    Interpolation::Linear,
                ),
            },
        ));
        // Adding a shorter track must not shrink the declared duration; a
        // longer one extends it.
        assert_eq!(mixer.clip(index).unwrap().duration, 1.0);
        assert!(mixer.add_track(
            index,
            TrackBinding {
                target: 4,
                track: track(
                    TrackPath::Property(7),
                    &[0.0, 3.0],
                    &[0.0, 1.0],
                    Interpolation::Linear,
                ),
            },
        ));
        assert_eq!(mixer.clip(index).unwrap().duration, 3.0);
        assert_eq!(mixer.clip(index).unwrap().track_count(), 2);
        assert_eq!(mixer.clip(index).unwrap().events.len(), 1);
        assert_eq!(TrackPath::Property(1).as_str(), "property");

        mixer.play(index, LoopMode::Repeat, 1.0);
        let samples = mixer.update(0.5);
        let property = samples
            .iter()
            .find(|sample| sample.path == TrackPath::Property(7))
            .expect("property sample");
        assert_eq!(property.target, 3);
        assert_eq!(&property.value[..3], &[4.0, 0.0, 0.0]);
        assert_eq!(property.components, 3);
    }

    #[test]
    fn runtime_clips_allow_tracks_and_events_in_any_order() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_empty_clip("empty", 0.0);
        assert!(mixer.add_track(
            clip,
            TrackBinding {
                target: 0,
                track: track(
                    TrackPath::Translation,
                    &[0.0, 0.25],
                    &[0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
                    Interpolation::Linear,
                ),
            },
        ));
        assert_eq!(mixer.clip(clip).unwrap().duration, 0.25);
        assert!(mixer.clip_mut(clip).unwrap().add_event(0.1, "tick"));
        assert!(!mixer.clip_mut(clip).unwrap().add_event(-1.0, "bad"));
        assert!(!mixer.clip_mut(clip).unwrap().add_event(0.2, "  "));
        assert!(!mixer.add_track(99, TrackBinding {
            target: 0,
            track: track(
                TrackPath::Translation,
                &[0.0],
                &[0.0, 0.0, 0.0],
                Interpolation::Linear,
            ),
        }));
    }

    // --- P2-B3: fades and events ----------------------------------------

    #[test]
    fn fade_in_ramps_to_full_weight() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(translation_clip("fade", 0.0, 10.0));
        let action = mixer.play(clip, LoopMode::Repeat, 1.0).expect("play");
        mixer.action_mut(action).unwrap().weight = 0.0;
        assert!(mixer.fade_in(action, 1.0));

        mixer.update(0.25);
        assert!((mixer.action(action).unwrap().weight - 0.25).abs() < 1.0e-6);
        mixer.update(0.25);
        assert!((mixer.action(action).unwrap().weight - 0.5).abs() < 1.0e-6);
        mixer.update(0.5);
        let state = mixer.action(action).unwrap();
        assert!((state.weight - 1.0).abs() < 1.0e-6);
        assert!(state.fade.is_none(), "ramp finished");

        // Zero-duration fades apply immediately and reject negatives.
        assert!(mixer.fade_in(action, 0.0));
        assert!(!mixer.fade_in(action, -1.0));
    }

    #[test]
    fn fade_out_stops_the_action_at_zero() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(translation_clip("out", 0.0, 10.0));
        let action = mixer.play(clip, LoopMode::Repeat, 1.0).expect("play");
        assert!(mixer.fade_out(action, 1.0));

        mixer.update(0.5);
        assert!((mixer.action(action).unwrap().weight - 0.5).abs() < 1.0e-6);
        mixer.update(0.5);
        assert!(mixer.action(action).is_none(), "fade-out must stop the action");
        assert_eq!(mixer.active_action_count(), 0);
        assert!(mixer.update(0.0).is_empty());
    }

    #[test]
    fn cross_fade_moves_weight_between_actions() {
        let mut mixer = AnimationMixer::new();
        let a = mixer.add_clip(translation_clip("a", 0.0, 0.0));
        let b = mixer.add_clip(translation_clip("b", 2.0, 2.0));
        let action_a = mixer.play(a, LoopMode::Repeat, 1.0).expect("a");
        let action_b = mixer.play(b, LoopMode::Repeat, 1.0).expect("b");
        mixer.action_mut(action_b).unwrap().weight = 0.0;
        assert!(mixer.cross_fade(action_a, action_b, 1.0));

        mixer.update(0.5);
        assert!((mixer.action(action_a).unwrap().weight - 0.5).abs() < 1.0e-6);
        assert!((mixer.action(action_b).unwrap().weight - 0.5).abs() < 1.0e-6);
        let samples = mixer.update(0.0);
        assert!((samples[0].value[0] - 1.0).abs() < 1.0e-6, "50/50 blend");

        mixer.update(0.5);
        assert!(mixer.action(action_a).is_none(), "source faded out");
        let state_b = mixer.action(action_b).unwrap();
        assert!((state_b.weight - 1.0).abs() < 1.0e-6);
        assert_eq!(mixer.clip_weight(a), None);
        assert_eq!(mixer.clip_weight(b), Some(1.0));

        // The source clip has no live action left to cross-fade from.
        assert!(!mixer.cross_fade_clips(b, a, 0.0));
    }

    #[test]
    fn explicit_weights_cancel_an_in_flight_fade() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(translation_clip("weight", 0.0, 10.0));
        let action = mixer.play(clip, LoopMode::Repeat, 1.0).expect("play");
        mixer.fade_out(action, 4.0);
        assert_eq!(mixer.set_clip_weight(clip, 0.25), 1);
        assert_eq!(mixer.clip_weight(clip), Some(0.25));

        // The cancelled fade must not continue to reduce the weight.
        mixer.update(2.0);
        assert!((mixer.clip_weight(clip).unwrap() - 0.25).abs() < 1.0e-6);
        assert_eq!(mixer.set_clip_weight(clip, f32::NAN), 0);
    }

    fn event_clip(name: &str, duration: f32, events: &[(f32, &str)]) -> Clip {
        let mut clip = Clip::new(
            name,
            vec![TrackBinding {
                target: 5,
                track: track(
                    TrackPath::Translation,
                    &[0.0, duration],
                    &[0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
                    Interpolation::Linear,
                ),
            }],
        );
        for (time, event) in events {
            assert!(clip.add_event(*time, *event));
        }
        clip
    }

    #[test]
    fn repeat_events_fire_on_every_crossing() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(event_clip("repeat", 1.0, &[(0.5, "beat")]));
        mixer.play(clip, LoopMode::Repeat, 1.0);

        assert!(mixer.update(0.4).len() > 0);
        assert!(mixer.take_events().is_empty(), "not crossed yet");

        mixer.update(0.2);
        let events = mixer.take_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].name, "beat");
        assert_eq!(events[0].clip, clip);
        assert!((events[0].time - 0.5).abs() < 1.0e-6);

        // 3 more loops: 0.5 markers at 1.5, 2.5 and 3.5.
        mixer.update(3.0);
        let events = mixer.take_events();
        assert_eq!(events.len(), 3, "one marker per crossed loop");
        assert!(events.iter().all(|event| event.name == "beat"));
        assert!(mixer.take_events().is_empty(), "drained");
    }

    #[test]
    fn once_events_fire_inside_the_clamped_once() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(event_clip("once", 1.0, &[(0.25, "start"), (1.0, "end")]));
        mixer.play(clip, LoopMode::Once, 1.0);

        mixer.update(0.5);
        let events = mixer.take_events();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].name, "start");

        mixer.update(2.0);
        let events = mixer.take_events();
        assert_eq!(events.len(), 1, "clamped end marker fires once");
        assert_eq!(events[0].name, "end");

        mixer.update(1.0);
        assert!(mixer.take_events().is_empty(), "finished action is idle");
    }

    #[test]
    fn pingpong_events_fire_only_on_the_forward_swing() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(event_clip("pingpong", 1.0, &[(0.5, "swing")]));
        mixer.play(clip, LoopMode::PingPong, 1.0);

        mixer.update(0.75);
        assert_eq!(mixer.take_events().len(), 1, "0 → 0.75 crosses 0.5");

        mixer.update(0.5); // 1.25 → local 0.75, moving backwards
        assert!(mixer.take_events().is_empty());

        mixer.update(1.0); // 2.25 → local 0.25, forward again
        assert!(mixer.take_events().is_empty(), "0.5 not reached yet");

        mixer.update(0.5); // 2.75 → local 0.75
        assert_eq!(mixer.take_events().len(), 1, "next forward swing");
    }

    #[test]
    fn seek_and_backward_speed_do_not_fire_events() {
        let mut mixer = AnimationMixer::new();
        let clip = mixer.add_clip(event_clip("seek", 1.0, &[(0.5, "mark")]));
        let action = mixer.play(clip, LoopMode::Repeat, 1.0).expect("play");

        mixer.update(0.4);
        assert_eq!(mixer.take_events().len(), 0, "marker at 0.5 not crossed yet");

        mixer.seek_clip(clip, 0.9);
        mixer.update(0.0);
        assert!(mixer.take_events().is_empty(), "seek is not a crossing");

        mixer.action_mut(action).unwrap().speed = -1.0;
        mixer.update(1.0);
        assert!(mixer.take_events().is_empty(), "backward playback is silent");
    }
}
