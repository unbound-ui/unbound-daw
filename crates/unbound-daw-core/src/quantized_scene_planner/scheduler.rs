use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::beat_follow::{
    BeatFollowSnapshot, advance_beat_follow_state, compute_quantized_sample_at,
    validate_sample_rate, validate_tempo,
};
use super::choke_solver::{
    ChokeResolutionPlan, FollowLinkNode, resolve_choke_group_state, validate_follow_chain_nodes,
};
use super::error::ScenePlannerError;

pub const PLANNER_EXTRA_FIELD_KEY: &str = "quantized_scene_planner_v1";
pub const MAX_PENDING_TRIGGERS: usize = 128;
pub const MAX_FOLLOW_CHAIN_DEPTH: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum QuantizeDivision {
    Immediate,
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    Bar1,
    Bar2,
    Bar4,
    Bar8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerTargetKind {
    ClipSlot,
    FullScene,
    StopTrack,
    StopAll,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingLaunchEvent {
    pub event_id: u64,
    pub target_kind: TriggerTargetKind,
    pub track_id: Option<String>,
    pub scene_id: Option<String>,
    pub scheduled_sample: u64,
    pub quantize: QuantizeDivision,
    pub choke_group: Option<String>,
}

pub struct QuantizedScenePlanner {
    sample_rate_hz: u32,
    bpm: f64,
    target_bpm: f64,
    time_sig_num: u8,
    time_sig_den: u8,
    next_event_id: u64,
    pending: Vec<PendingLaunchEvent>,
    active_choke_owners: BTreeMap<String, String>,
}

impl QuantizedScenePlanner {
    pub fn new(
        sample_rate_hz: u32,
        bpm: f64,
        time_sig_num: u8,
        time_sig_den: u8,
    ) -> Result<Self, ScenePlannerError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_tempo(bpm)?;
        Ok(Self {
            sample_rate_hz,
            bpm,
            target_bpm: bpm,
            time_sig_num: time_sig_num.max(1),
            time_sig_den: time_sig_den.max(1),
            next_event_id: 1,
            pending: Vec::new(),
            active_choke_owners: BTreeMap::new(),
        })
    }

    pub fn set_target_bpm(&mut self, bpm: f64) -> Result<(), ScenePlannerError> {
        validate_tempo(bpm)?;
        self.target_bpm = bpm;
        Ok(())
    }

    pub fn advance_beat_follow(
        &mut self,
        current_sample: u64,
        slew_alpha: f64,
    ) -> BeatFollowSnapshot {
        advance_beat_follow_state(
            self.sample_rate_hz,
            &mut self.bpm,
            self.target_bpm,
            self.time_sig_num,
            self.time_sig_den,
            current_sample,
            slew_alpha,
        )
    }

    pub fn compute_quantized_sample(&self, now_sample: u64, quantize: QuantizeDivision) -> u64 {
        compute_quantized_sample_at(
            self.sample_rate_hz,
            self.bpm,
            self.time_sig_num,
            self.time_sig_den,
            now_sample,
            quantize,
        )
    }

    pub fn schedule_trigger(
        &mut self,
        now_sample: u64,
        target_kind: TriggerTargetKind,
        track_id: Option<String>,
        scene_id: Option<String>,
        quantize: QuantizeDivision,
        choke_group: Option<String>,
    ) -> Result<PendingLaunchEvent, ScenePlannerError> {
        if self.pending.len() >= MAX_PENDING_TRIGGERS {
            return Err(ScenePlannerError::QueueFull {
                count: self.pending.len(),
                max: MAX_PENDING_TRIGGERS,
            });
        }

        let scheduled_sample = self.compute_quantized_sample(now_sample, quantize);
        let event = PendingLaunchEvent {
            event_id: self.next_event_id,
            target_kind,
            track_id,
            scene_id,
            scheduled_sample,
            quantize,
            choke_group,
        };
        self.next_event_id = self.next_event_id.saturating_add(1);
        self.pending.push(event.clone());
        self.pending
            .sort_by_key(|item| (item.scheduled_sample, item.event_id));
        Ok(event)
    }

    pub fn pop_due_events(&mut self, up_to_sample: u64) -> Vec<PendingLaunchEvent> {
        let split_index = self
            .pending
            .partition_point(|item| item.scheduled_sample <= up_to_sample);
        self.pending.drain(..split_index).collect()
    }

    pub fn resolve_choke_group(
        &mut self,
        group_id: &str,
        winner_track_id: &str,
    ) -> ChokeResolutionPlan {
        resolve_choke_group_state(&mut self.active_choke_owners, group_id, winner_track_id)
    }

    pub fn validate_follow_chain(
        nodes: &[FollowLinkNode],
        start_scene_id: &str,
    ) -> Result<Vec<String>, ScenePlannerError> {
        validate_follow_chain_nodes(nodes, start_scene_id, MAX_FOLLOW_CHAIN_DEPTH)
    }

    pub fn pending_count(&self) -> usize {
        self.pending.len()
    }

    pub fn clear_pending(&mut self) {
        self.pending.clear();
    }
}
