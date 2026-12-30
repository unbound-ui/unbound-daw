use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::id::TrackId;
use crate::timebase::TimeSignature;

use super::error::SessionLauncherModelError;

pub const MAX_FOLLOW_ACTION_JUMP_DEPTH: usize = 16;
pub const MAX_FOLLOW_ACTION_SCENE_INDEX: u16 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FollowActionTarget {
    None,
    Stop,
    PlayAgain,
    Prev,
    Next,
    First,
    Last,
    Any,
    Other,
    JumpScene(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowActionSpec {
    pub enabled: bool,
    pub after_bars: u16,
    pub after_beats: u8,
    pub action_a: FollowActionTarget,
    pub action_b: FollowActionTarget,
    pub chance_a_pct: u8,
    pub chance_b_pct: u8,
}

impl Default for FollowActionSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            after_bars: 1,
            after_beats: 0,
            action_a: FollowActionTarget::None,
            action_b: FollowActionTarget::None,
            chance_a_pct: 100,
            chance_b_pct: 0,
        }
    }
}

impl FollowActionSpec {
    pub fn validate(&self) -> Result<(), SessionLauncherModelError> {
        if self.chance_a_pct > 100 {
            return Err(SessionLauncherModelError::InvalidFollowActionChance {
                chance: self.chance_a_pct,
            });
        }
        if self.chance_b_pct > 100 {
            return Err(SessionLauncherModelError::InvalidFollowActionChance {
                chance: self.chance_b_pct,
            });
        }
        if self.enabled && self.after_bars == 0 && self.after_beats == 0 {
            return Err(SessionLauncherModelError::ZeroFollowActionDuration);
        }
        if let FollowActionTarget::JumpScene(scene_index) = self.action_a
            && scene_index > MAX_FOLLOW_ACTION_SCENE_INDEX
        {
            return Err(SessionLauncherModelError::FollowActionJumpOutOfRange {
                scene_index,
                max_index: MAX_FOLLOW_ACTION_SCENE_INDEX,
            });
        }
        if let FollowActionTarget::JumpScene(scene_index) = self.action_b
            && scene_index > MAX_FOLLOW_ACTION_SCENE_INDEX
        {
            return Err(SessionLauncherModelError::FollowActionJumpOutOfRange {
                scene_index,
                max_index: MAX_FOLLOW_ACTION_SCENE_INDEX,
            });
        }
        Ok(())
    }

    pub fn trigger_after_ticks(
        &self,
        time_signature: TimeSignature,
    ) -> Result<u64, SessionLauncherModelError> {
        let bar_ticks = u64::from(self.after_bars)
            .checked_mul(time_signature.ticks_per_bar())
            .ok_or(SessionLauncherModelError::TickOverflow)?;
        let beat_ticks = u64::from(self.after_beats)
            .checked_mul(time_signature.ticks_per_beat())
            .ok_or(SessionLauncherModelError::TickOverflow)?;
        bar_ticks
            .checked_add(beat_ticks)
            .ok_or(SessionLauncherModelError::TickOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DeterministicFollowRng {
    state: u64,
}

impl DeterministicFollowRng {
    pub const fn from_context(
        project_seed: u64,
        track_id: TrackId,
        scene_id: u16,
        trigger_seq: u64,
    ) -> Self {
        let mut s = project_seed ^ 0x9E37_79B9_7F4A_7C15;
        s = splitmix64(s.wrapping_add(track_id.get().wrapping_mul(0xBF58_476D_1CE4_E5B9)));
        s = splitmix64(s.wrapping_add((scene_id as u64).wrapping_mul(0x94D0_49BB_1331_11EB)));
        s = splitmix64(s.wrapping_add(trigger_seq.wrapping_mul(0xD6E8_FEB8_6659_FD93)));
        Self { state: s }
    }

    pub const fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        splitmix64(self.state)
    }

    pub const fn next_bounded(&mut self, upper_exclusive: u64) -> u64 {
        if upper_exclusive <= 1 {
            return 0;
        }
        self.next_u64() % upper_exclusive
    }
}

const fn splitmix64(mut x: u64) -> u64 {
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x ^ (x >> 31)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FollowActionResolution {
    NoOp,
    StopTrack,
    LaunchScene(u16),
}

pub fn select_follow_action_branch(
    spec: &FollowActionSpec,
    rng: &mut DeterministicFollowRng,
) -> FollowActionTarget {
    if !spec.enabled {
        return FollowActionTarget::None;
    }
    let weight_a = u64::from(spec.chance_a_pct);
    let weight_b = u64::from(spec.chance_b_pct);
    let total = weight_a + weight_b;
    if total == 0 {
        return FollowActionTarget::None;
    }
    let roll = rng.next_bounded(total);
    if roll < weight_a {
        spec.action_a
    } else {
        spec.action_b
    }
}

pub fn resolve_follow_action_target(
    target: FollowActionTarget,
    current_scene: u16,
    populated_scenes: &BTreeSet<u16>,
    rng: &mut DeterministicFollowRng,
) -> FollowActionResolution {
    match target {
        FollowActionTarget::None => FollowActionResolution::NoOp,
        FollowActionTarget::Stop => FollowActionResolution::StopTrack,
        FollowActionTarget::PlayAgain => {
            if populated_scenes.contains(&current_scene) {
                FollowActionResolution::LaunchScene(current_scene)
            } else {
                FollowActionResolution::StopTrack
            }
        }
        FollowActionTarget::First => match populated_scenes.first().copied() {
            Some(scene) => FollowActionResolution::LaunchScene(scene),
            None => FollowActionResolution::StopTrack,
        },
        FollowActionTarget::Last => match populated_scenes.last().copied() {
            Some(scene) => FollowActionResolution::LaunchScene(scene),
            None => FollowActionResolution::StopTrack,
        },
        FollowActionTarget::Next => {
            if populated_scenes.is_empty() {
                return FollowActionResolution::StopTrack;
            }
            let next_after = populated_scenes
                .range((
                    std::ops::Bound::Excluded(current_scene),
                    std::ops::Bound::Unbounded,
                ))
                .next()
                .copied();
            match next_after.or_else(|| populated_scenes.first().copied()) {
                Some(scene) => FollowActionResolution::LaunchScene(scene),
                None => FollowActionResolution::StopTrack,
            }
        }
        FollowActionTarget::Prev => {
            if populated_scenes.is_empty() {
                return FollowActionResolution::StopTrack;
            }
            let prev_before = populated_scenes
                .range((
                    std::ops::Bound::Unbounded,
                    std::ops::Bound::Excluded(current_scene),
                ))
                .next_back()
                .copied();
            match prev_before.or_else(|| populated_scenes.last().copied()) {
                Some(scene) => FollowActionResolution::LaunchScene(scene),
                None => FollowActionResolution::StopTrack,
            }
        }
        FollowActionTarget::Any => {
            let count = populated_scenes.len() as u64;
            if count == 0 {
                return FollowActionResolution::StopTrack;
            }
            let idx = rng.next_bounded(count) as usize;
            match populated_scenes.iter().nth(idx).copied() {
                Some(scene) => FollowActionResolution::LaunchScene(scene),
                None => FollowActionResolution::StopTrack,
            }
        }
        FollowActionTarget::Other => {
            let others: Vec<u16> = populated_scenes
                .iter()
                .copied()
                .filter(|&scene| scene != current_scene)
                .collect();
            if others.is_empty() {
                return FollowActionResolution::StopTrack;
            }
            let idx = rng.next_bounded(others.len() as u64) as usize;
            match others.get(idx).copied() {
                Some(scene) => FollowActionResolution::LaunchScene(scene),
                None => FollowActionResolution::StopTrack,
            }
        }
        FollowActionTarget::JumpScene(scene_index) => {
            if populated_scenes.contains(&scene_index) {
                FollowActionResolution::LaunchScene(scene_index)
            } else {
                FollowActionResolution::StopTrack
            }
        }
    }
}

pub fn resolve_follow_action_chain<F>(
    start_scene: u16,
    populated_scenes: &BTreeSet<u16>,
    rng: &mut DeterministicFollowRng,
    max_depth: usize,
    mut spec_for_scene: F,
) -> (FollowActionResolution, usize)
where
    F: FnMut(u16) -> Option<FollowActionSpec>,
{
    let effective_limit = max_depth.min(MAX_FOLLOW_ACTION_JUMP_DEPTH);
    if effective_limit == 0 {
        return (FollowActionResolution::StopTrack, 0);
    }
    let mut current = start_scene;
    let mut hops = 0usize;
    let mut visited = BTreeSet::new();
    while hops < effective_limit {
        let Some(spec) = spec_for_scene(current) else {
            return (FollowActionResolution::StopTrack, hops);
        };
        if !spec.enabled {
            return (FollowActionResolution::NoOp, hops);
        }
        let target = select_follow_action_branch(&spec, rng);
        let outcome = resolve_follow_action_target(target, current, populated_scenes, rng);
        hops += 1;
        match outcome {
            FollowActionResolution::NoOp | FollowActionResolution::StopTrack => {
                return (outcome, hops);
            }
            FollowActionResolution::LaunchScene(next_scene) => {
                if !populated_scenes.contains(&next_scene) {
                    return (FollowActionResolution::StopTrack, hops);
                }
                let next_is_zero_wait = spec_for_scene(next_scene)
                    .map(|s| s.enabled && s.after_bars == 0 && s.after_beats == 0)
                    .unwrap_or(false);
                if !next_is_zero_wait {
                    return (FollowActionResolution::LaunchScene(next_scene), hops);
                }
                if !visited.insert(next_scene) {
                    return (FollowActionResolution::StopTrack, hops);
                }
                current = next_scene;
            }
        }
    }
    (FollowActionResolution::StopTrack, hops)
}
