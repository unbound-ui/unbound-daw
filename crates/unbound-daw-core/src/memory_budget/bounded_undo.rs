use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::mem::size_of;
use std::sync::Arc;

use crate::audio_clip::{AudioAssetRef, AudioClip};
use crate::automation::{
    AutomationLane, AutomationPoint, AutomationTarget, ModulationRoute, Modulator,
};
use crate::bus::{Actor, HistoryEntrySummary};
use crate::freeze::TrackFreezeState;
use crate::group_bus::GroupBusMetadata;
use crate::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, AutomationPointId, BusId, ClipId,
    ModulationRouteId, ModulatorId, NoteId, ProjectRevision, SendId, TrackId, TransactionId,
};
use crate::midi_record::TrackRecordArm;
use crate::model::{BusSend, BusTarget, GainDb, MidiClip, MidiNote, MixerBus, Pan, Project, Track};
use crate::patch::{NonEmptyString, PatchGraph};
use crate::timebase::{Tick, TickDuration};

use super::budget::{MemoryBudgetError, MemoryBudgetPolicy};
use super::estimator::{
    ARC_CONTROL_BLOCK_BYTES, BTREE_ENTRY_OVERHEAD_BYTES, estimate_audio_asset_ref_bytes,
    estimate_audio_clip_bytes, estimate_automation_lane_bytes, estimate_automation_point_bytes,
    estimate_bus_send_bytes, estimate_extra_fields_bytes, estimate_freeze_state_bytes,
    estimate_group_bus_meta_bytes, estimate_midi_clip_bytes, estimate_midi_note_bytes,
    estimate_mixer_bus_bytes, estimate_modulation_route_bytes, estimate_modulator_bytes,
    estimate_patch_graph_bytes, estimate_track_bytes, usize_to_u64,
};
use super::shared_project::{ProjectMetadata, StructuralProjectSnapshot};

pub const DEFAULT_HOT_SNAPSHOT_COUNT: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldSwap<T> {
    pub before: T,
    pub after: T,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EntitySwap<T> {
    Inserted(T),
    Removed(T),
    Replaced { before: T, after: T },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MidiClipDelta {
    pub name: Option<FieldSwap<NonEmptyString>>,
    pub start: Option<FieldSwap<Tick>>,
    pub duration: Option<FieldSwap<TickDuration>>,
    pub notes: BTreeMap<NoteId, EntitySwap<MidiNote>>,
    pub extra_fields: Option<FieldSwap<BTreeMap<String, serde_json::Value>>>,
}

impl MidiClipDelta {
    fn between(before: &MidiClip, after: &MidiClip) -> Self {
        Self {
            name: diff_field(&before.name, &after.name),
            start: diff_field(&before.start, &after.start),
            duration: diff_field(&before.duration, &after.duration),
            notes: diff_value_map(&before.notes, &after.notes),
            extra_fields: diff_field(&before.extra_fields, &after.extra_fields),
        }
    }

    fn apply_forward(&self, clip: &mut MidiClip) {
        if let Some(swap) = &self.name {
            clip.name = swap.after.clone();
        }
        if let Some(swap) = &self.start {
            clip.start = swap.after;
        }
        if let Some(swap) = &self.duration {
            clip.duration = swap.after;
        }
        apply_value_map_forward(&mut clip.notes, &self.notes);
        if let Some(swap) = &self.extra_fields {
            clip.extra_fields = swap.after.clone();
        }
    }

    fn apply_backward(&self, clip: &mut MidiClip) {
        if let Some(swap) = &self.name {
            clip.name = swap.before.clone();
        }
        if let Some(swap) = &self.start {
            clip.start = swap.before;
        }
        if let Some(swap) = &self.duration {
            clip.duration = swap.before;
        }
        apply_value_map_backward(&mut clip.notes, &self.notes);
        if let Some(swap) = &self.extra_fields {
            clip.extra_fields = swap.before.clone();
        }
    }

    fn estimate_bytes(&self) -> u64 {
        let mut total = usize_to_u64(size_of::<Self>());
        if let Some(swap) = &self.name {
            total = total
                .saturating_add(usize_to_u64(swap.before.as_str().len()))
                .saturating_add(usize_to_u64(swap.after.as_str().len()));
        }
        for change in self.notes.values() {
            total = total
                .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
                .saturating_add(estimate_entity_swap_bytes(change, estimate_midi_note_bytes));
        }
        if let Some(swap) = &self.extra_fields {
            total = total
                .saturating_add(estimate_extra_fields_bytes(&swap.before))
                .saturating_add(estimate_extra_fields_bytes(&swap.after));
        }
        total
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MidiClipChange {
    Inserted(MidiClip),
    Removed(MidiClip),
    Patched(Box<MidiClipDelta>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackDelta {
    pub name: Option<FieldSwap<NonEmptyString>>,
    pub mute: Option<FieldSwap<bool>>,
    pub solo: Option<FieldSwap<bool>>,
    pub gain_db: Option<FieldSwap<GainDb>>,
    pub pan: Option<FieldSwap<Pan>>,
    pub color_index: Option<FieldSwap<u8>>,
    pub output_target: Option<FieldSwap<BusTarget>>,
    pub sends: BTreeMap<SendId, EntitySwap<BusSend>>,
    pub record_arm: Option<FieldSwap<TrackRecordArm>>,
    pub patch: Option<FieldSwap<PatchGraph>>,
    pub clips: BTreeMap<ClipId, MidiClipChange>,
    pub audio_clips: BTreeMap<AudioClipId, EntitySwap<AudioClip>>,
    pub freeze_state: Option<FieldSwap<TrackFreezeState>>,
    pub extra_fields: Option<FieldSwap<BTreeMap<String, serde_json::Value>>>,
}

impl TrackDelta {
    fn between(before: &Track, after: &Track) -> Self {
        let mut clips = BTreeMap::new();
        for (id, prev_clip) in &before.clips {
            match after.clips.get(id) {
                None => {
                    clips.insert(*id, MidiClipChange::Removed(prev_clip.clone()));
                }
                Some(next_clip) if next_clip != prev_clip => {
                    clips.insert(
                        *id,
                        MidiClipChange::Patched(Box::new(MidiClipDelta::between(
                            prev_clip, next_clip,
                        ))),
                    );
                }
                Some(_) => {}
            }
        }
        for (id, next_clip) in &after.clips {
            if !before.clips.contains_key(id) {
                clips.insert(*id, MidiClipChange::Inserted(next_clip.clone()));
            }
        }
        Self {
            name: diff_field(&before.name, &after.name),
            mute: diff_field(&before.mute, &after.mute),
            solo: diff_field(&before.solo, &after.solo),
            gain_db: diff_field(&before.gain_db, &after.gain_db),
            pan: diff_field(&before.pan, &after.pan),
            color_index: diff_field(&before.color_index, &after.color_index),
            output_target: diff_field(&before.output_target, &after.output_target),
            sends: diff_value_map(&before.sends, &after.sends),
            record_arm: diff_field(&before.record_arm, &after.record_arm),
            patch: diff_field(&before.patch, &after.patch),
            clips,
            audio_clips: diff_value_map(&before.audio_clips, &after.audio_clips),
            freeze_state: diff_field(&before.freeze_state, &after.freeze_state),
            extra_fields: diff_field(&before.extra_fields, &after.extra_fields),
        }
    }

    fn apply_forward(&self, track: &mut Track) {
        if let Some(swap) = &self.name {
            track.name = swap.after.clone();
        }
        if let Some(swap) = &self.mute {
            track.mute = swap.after;
        }
        if let Some(swap) = &self.solo {
            track.solo = swap.after;
        }
        if let Some(swap) = &self.gain_db {
            track.gain_db = swap.after;
        }
        if let Some(swap) = &self.pan {
            track.pan = swap.after;
        }
        if let Some(swap) = &self.color_index {
            track.color_index = swap.after;
        }
        if let Some(swap) = &self.output_target {
            track.output_target = swap.after;
        }
        apply_value_map_forward(&mut track.sends, &self.sends);
        if let Some(swap) = &self.record_arm {
            track.record_arm = swap.after.clone();
        }
        if let Some(swap) = &self.patch {
            track.patch = swap.after.clone();
        }
        for (clip_id, change) in &self.clips {
            match change {
                MidiClipChange::Inserted(clip) => {
                    track.clips.insert(*clip_id, clip.clone());
                }
                MidiClipChange::Removed(_) => {
                    track.clips.remove(clip_id);
                }
                MidiClipChange::Patched(delta) => {
                    if let Some(clip) = track.clips.get_mut(clip_id) {
                        delta.apply_forward(clip);
                    }
                }
            }
        }
        apply_value_map_forward(&mut track.audio_clips, &self.audio_clips);
        if let Some(swap) = &self.freeze_state {
            track.freeze_state = swap.after.clone();
        }
        if let Some(swap) = &self.extra_fields {
            track.extra_fields = swap.after.clone();
        }
    }

    fn apply_backward(&self, track: &mut Track) {
        if let Some(swap) = &self.name {
            track.name = swap.before.clone();
        }
        if let Some(swap) = &self.mute {
            track.mute = swap.before;
        }
        if let Some(swap) = &self.solo {
            track.solo = swap.before;
        }
        if let Some(swap) = &self.gain_db {
            track.gain_db = swap.before;
        }
        if let Some(swap) = &self.pan {
            track.pan = swap.before;
        }
        if let Some(swap) = &self.color_index {
            track.color_index = swap.before;
        }
        if let Some(swap) = &self.output_target {
            track.output_target = swap.before;
        }
        apply_value_map_backward(&mut track.sends, &self.sends);
        if let Some(swap) = &self.record_arm {
            track.record_arm = swap.before.clone();
        }
        if let Some(swap) = &self.patch {
            track.patch = swap.before.clone();
        }
        for (clip_id, change) in &self.clips {
            match change {
                MidiClipChange::Inserted(_) => {
                    track.clips.remove(clip_id);
                }
                MidiClipChange::Removed(clip) => {
                    track.clips.insert(*clip_id, clip.clone());
                }
                MidiClipChange::Patched(delta) => {
                    if let Some(clip) = track.clips.get_mut(clip_id) {
                        delta.apply_backward(clip);
                    }
                }
            }
        }
        apply_value_map_backward(&mut track.audio_clips, &self.audio_clips);
        if let Some(swap) = &self.freeze_state {
            track.freeze_state = swap.before.clone();
        }
        if let Some(swap) = &self.extra_fields {
            track.extra_fields = swap.before.clone();
        }
    }

    fn estimate_bytes(&self) -> u64 {
        let mut total = usize_to_u64(size_of::<Self>());
        if let Some(swap) = &self.name {
            total = total
                .saturating_add(usize_to_u64(swap.before.as_str().len()))
                .saturating_add(usize_to_u64(swap.after.as_str().len()));
        }
        for change in self.sends.values() {
            total = total
                .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
                .saturating_add(estimate_entity_swap_bytes(change, estimate_bus_send_bytes));
        }
        if let Some(swap) = &self.patch {
            total = total
                .saturating_add(estimate_patch_graph_bytes(&swap.before))
                .saturating_add(estimate_patch_graph_bytes(&swap.after));
        }
        for change in self.clips.values() {
            total = total.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES);
            total = total.saturating_add(match change {
                MidiClipChange::Inserted(clip) | MidiClipChange::Removed(clip) => {
                    estimate_midi_clip_bytes(clip)
                }
                MidiClipChange::Patched(delta) => delta.estimate_bytes(),
            });
        }
        for change in self.audio_clips.values() {
            total = total
                .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
                .saturating_add(estimate_entity_swap_bytes(
                    change,
                    estimate_audio_clip_bytes,
                ));
        }
        if let Some(swap) = &self.freeze_state {
            total = total
                .saturating_add(estimate_freeze_state_bytes(&swap.before))
                .saturating_add(estimate_freeze_state_bytes(&swap.after));
        }
        if let Some(swap) = &self.extra_fields {
            total = total
                .saturating_add(estimate_extra_fields_bytes(&swap.before))
                .saturating_add(estimate_extra_fields_bytes(&swap.after));
        }
        total
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrackChange {
    Inserted(Arc<Track>),
    Removed(Arc<Track>),
    Patched(Box<TrackDelta>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutomationLaneDelta {
    pub target: Option<FieldSwap<AutomationTarget>>,
    pub enabled: Option<FieldSwap<bool>>,
    pub points: BTreeMap<AutomationPointId, EntitySwap<AutomationPoint>>,
    pub extra_fields: Option<FieldSwap<BTreeMap<String, serde_json::Value>>>,
}

impl AutomationLaneDelta {
    fn between(before: &AutomationLane, after: &AutomationLane) -> Self {
        Self {
            target: diff_field(&before.target, &after.target),
            enabled: diff_field(&before.enabled, &after.enabled),
            points: diff_value_map(&before.points, &after.points),
            extra_fields: diff_field(&before.extra_fields, &after.extra_fields),
        }
    }

    fn apply_forward(&self, lane: &mut AutomationLane) {
        if let Some(swap) = &self.target {
            lane.target = swap.after.clone();
        }
        if let Some(swap) = &self.enabled {
            lane.enabled = swap.after;
        }
        apply_value_map_forward(&mut lane.points, &self.points);
        if let Some(swap) = &self.extra_fields {
            lane.extra_fields = swap.after.clone();
        }
    }

    fn apply_backward(&self, lane: &mut AutomationLane) {
        if let Some(swap) = &self.target {
            lane.target = swap.before.clone();
        }
        if let Some(swap) = &self.enabled {
            lane.enabled = swap.before;
        }
        apply_value_map_backward(&mut lane.points, &self.points);
        if let Some(swap) = &self.extra_fields {
            lane.extra_fields = swap.before.clone();
        }
    }

    fn estimate_bytes(&self) -> u64 {
        let mut total = usize_to_u64(size_of::<Self>());
        for change in self.points.values() {
            total = total
                .saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
                .saturating_add(estimate_entity_swap_bytes(
                    change,
                    estimate_automation_point_bytes,
                ));
        }
        if let Some(swap) = &self.extra_fields {
            total = total
                .saturating_add(estimate_extra_fields_bytes(&swap.before))
                .saturating_add(estimate_extra_fields_bytes(&swap.after));
        }
        total
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationLaneChange {
    Inserted(Arc<AutomationLane>),
    Removed(Arc<AutomationLane>),
    Patched(Box<AutomationLaneDelta>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompressedUndoDelta {
    pub before_revision: ProjectRevision,
    pub after_revision: ProjectRevision,
    pub metadata_change: Option<FieldSwap<Arc<ProjectMetadata>>>,
    pub track_changes: BTreeMap<TrackId, TrackChange>,
    pub bus_changes: BTreeMap<BusId, EntitySwap<Arc<MixerBus>>>,
    pub group_bus_meta_changes: BTreeMap<BusId, EntitySwap<Arc<GroupBusMetadata>>>,
    pub automation_lane_changes: BTreeMap<AutomationLaneId, AutomationLaneChange>,
    pub modulator_changes: BTreeMap<ModulatorId, EntitySwap<Arc<Modulator>>>,
    pub modulation_route_changes: BTreeMap<ModulationRouteId, EntitySwap<Arc<ModulationRoute>>>,
    pub audio_asset_changes: BTreeMap<AudioAssetId, EntitySwap<Arc<AudioAssetRef>>>,
    estimated_bytes: u64,
}

impl CompressedUndoDelta {
    pub fn between(before: &StructuralProjectSnapshot, after: &StructuralProjectSnapshot) -> Self {
        let metadata_change = if Arc::ptr_eq(&before.metadata, &after.metadata)
            || *before.metadata == *after.metadata
        {
            None
        } else {
            Some(FieldSwap {
                before: Arc::clone(&before.metadata),
                after: Arc::clone(&after.metadata),
            })
        };

        let mut track_changes = BTreeMap::new();
        for (id, prev_track) in &before.tracks {
            match after.tracks.get(id) {
                None => {
                    track_changes.insert(*id, TrackChange::Removed(Arc::clone(prev_track)));
                }
                Some(next_track)
                    if !Arc::ptr_eq(prev_track, next_track) && **prev_track != **next_track =>
                {
                    track_changes.insert(
                        *id,
                        TrackChange::Patched(Box::new(TrackDelta::between(prev_track, next_track))),
                    );
                }
                Some(_) => {}
            }
        }
        for (id, next_track) in &after.tracks {
            if !before.tracks.contains_key(id) {
                track_changes.insert(*id, TrackChange::Inserted(Arc::clone(next_track)));
            }
        }

        let mut automation_lane_changes = BTreeMap::new();
        for (id, prev_lane) in &before.automation_lanes {
            match after.automation_lanes.get(id) {
                None => {
                    automation_lane_changes
                        .insert(*id, AutomationLaneChange::Removed(Arc::clone(prev_lane)));
                }
                Some(next_lane)
                    if !Arc::ptr_eq(prev_lane, next_lane) && **prev_lane != **next_lane =>
                {
                    automation_lane_changes.insert(
                        *id,
                        AutomationLaneChange::Patched(Box::new(AutomationLaneDelta::between(
                            prev_lane, next_lane,
                        ))),
                    );
                }
                Some(_) => {}
            }
        }
        for (id, next_lane) in &after.automation_lanes {
            if !before.automation_lanes.contains_key(id) {
                automation_lane_changes
                    .insert(*id, AutomationLaneChange::Inserted(Arc::clone(next_lane)));
            }
        }

        let mut delta = Self {
            before_revision: before.revision(),
            after_revision: after.revision(),
            metadata_change,
            track_changes,
            bus_changes: diff_arc_map(&before.buses, &after.buses),
            group_bus_meta_changes: diff_arc_map(&before.group_bus_meta, &after.group_bus_meta),
            automation_lane_changes,
            modulator_changes: diff_arc_map(&before.modulators, &after.modulators),
            modulation_route_changes: diff_arc_map(
                &before.modulation_routes,
                &after.modulation_routes,
            ),
            audio_asset_changes: diff_arc_map(&before.audio_assets, &after.audio_assets),
            estimated_bytes: 0,
        };
        delta.estimated_bytes = delta.compute_estimated_bytes();
        delta
    }

    pub const fn estimated_bytes(&self) -> u64 {
        self.estimated_bytes
    }

    pub fn apply_forward(
        &self,
        snapshot: &mut StructuralProjectSnapshot,
    ) -> Result<(), MemoryBudgetError> {
        if snapshot.revision() != self.before_revision {
            return Err(MemoryBudgetError::DeltaRevisionMismatch {
                expected: self.before_revision,
                actual: snapshot.revision(),
            });
        }
        if let Some(swap) = &self.metadata_change {
            snapshot.metadata = Arc::clone(&swap.after);
        }
        for (track_id, change) in &self.track_changes {
            match change {
                TrackChange::Inserted(track) => {
                    snapshot.tracks.insert(*track_id, Arc::clone(track));
                }
                TrackChange::Removed(_) => {
                    snapshot.tracks.remove(track_id);
                }
                TrackChange::Patched(delta) => {
                    let Some(track_arc) = snapshot.tracks.get_mut(track_id) else {
                        return Err(MemoryBudgetError::MissingTrack(*track_id));
                    };
                    delta.apply_forward(Arc::make_mut(track_arc));
                }
            }
        }
        apply_arc_map_forward(&mut snapshot.buses, &self.bus_changes);
        apply_arc_map_forward(&mut snapshot.group_bus_meta, &self.group_bus_meta_changes);
        for (lane_id, change) in &self.automation_lane_changes {
            match change {
                AutomationLaneChange::Inserted(lane) => {
                    snapshot.automation_lanes.insert(*lane_id, Arc::clone(lane));
                }
                AutomationLaneChange::Removed(_) => {
                    snapshot.automation_lanes.remove(lane_id);
                }
                AutomationLaneChange::Patched(delta) => {
                    if let Some(lane_arc) = snapshot.automation_lanes.get_mut(lane_id) {
                        delta.apply_forward(Arc::make_mut(lane_arc));
                    }
                }
            }
        }
        apply_arc_map_forward(&mut snapshot.modulators, &self.modulator_changes);
        apply_arc_map_forward(
            &mut snapshot.modulation_routes,
            &self.modulation_route_changes,
        );
        apply_arc_map_forward(&mut snapshot.audio_assets, &self.audio_asset_changes);
        Ok(())
    }

    pub fn apply_backward(
        &self,
        snapshot: &mut StructuralProjectSnapshot,
    ) -> Result<(), MemoryBudgetError> {
        if snapshot.revision() != self.after_revision {
            return Err(MemoryBudgetError::DeltaRevisionMismatch {
                expected: self.after_revision,
                actual: snapshot.revision(),
            });
        }
        if let Some(swap) = &self.metadata_change {
            snapshot.metadata = Arc::clone(&swap.before);
        }
        for (track_id, change) in &self.track_changes {
            match change {
                TrackChange::Inserted(_) => {
                    snapshot.tracks.remove(track_id);
                }
                TrackChange::Removed(track) => {
                    snapshot.tracks.insert(*track_id, Arc::clone(track));
                }
                TrackChange::Patched(delta) => {
                    let Some(track_arc) = snapshot.tracks.get_mut(track_id) else {
                        return Err(MemoryBudgetError::MissingTrack(*track_id));
                    };
                    delta.apply_backward(Arc::make_mut(track_arc));
                }
            }
        }
        apply_arc_map_backward(&mut snapshot.buses, &self.bus_changes);
        apply_arc_map_backward(&mut snapshot.group_bus_meta, &self.group_bus_meta_changes);
        for (lane_id, change) in &self.automation_lane_changes {
            match change {
                AutomationLaneChange::Inserted(_) => {
                    snapshot.automation_lanes.remove(lane_id);
                }
                AutomationLaneChange::Removed(lane) => {
                    snapshot.automation_lanes.insert(*lane_id, Arc::clone(lane));
                }
                AutomationLaneChange::Patched(delta) => {
                    if let Some(lane_arc) = snapshot.automation_lanes.get_mut(lane_id) {
                        delta.apply_backward(Arc::make_mut(lane_arc));
                    }
                }
            }
        }
        apply_arc_map_backward(&mut snapshot.modulators, &self.modulator_changes);
        apply_arc_map_backward(
            &mut snapshot.modulation_routes,
            &self.modulation_route_changes,
        );
        apply_arc_map_backward(&mut snapshot.audio_assets, &self.audio_asset_changes);
        Ok(())
    }

    fn compute_estimated_bytes(&self) -> u64 {
        let mut total = usize_to_u64(size_of::<Self>());
        if let Some(swap) = &self.metadata_change {
            total = total
                .saturating_add(ARC_CONTROL_BLOCK_BYTES)
                .saturating_add(swap.before.estimate_bytes())
                .saturating_add(ARC_CONTROL_BLOCK_BYTES)
                .saturating_add(swap.after.estimate_bytes());
        }
        for change in self.track_changes.values() {
            total = total.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES);
            total = total.saturating_add(match change {
                TrackChange::Inserted(track) | TrackChange::Removed(track) => {
                    ARC_CONTROL_BLOCK_BYTES.saturating_add(estimate_track_bytes(track))
                }
                TrackChange::Patched(delta) => delta.estimate_bytes(),
            });
        }
        total = total.saturating_add(estimate_arc_swap_map(
            &self.bus_changes,
            estimate_mixer_bus_bytes,
        ));
        total = total.saturating_add(estimate_arc_swap_map(
            &self.group_bus_meta_changes,
            estimate_group_bus_meta_bytes,
        ));
        for change in self.automation_lane_changes.values() {
            total = total.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES);
            total = total.saturating_add(match change {
                AutomationLaneChange::Inserted(lane) | AutomationLaneChange::Removed(lane) => {
                    ARC_CONTROL_BLOCK_BYTES.saturating_add(estimate_automation_lane_bytes(lane))
                }
                AutomationLaneChange::Patched(delta) => delta.estimate_bytes(),
            });
        }
        total = total.saturating_add(estimate_arc_swap_map(
            &self.modulator_changes,
            estimate_modulator_bytes,
        ));
        total = total.saturating_add(estimate_arc_swap_map(
            &self.modulation_route_changes,
            estimate_modulation_route_bytes,
        ));
        total = total.saturating_add(estimate_arc_swap_map(
            &self.audio_asset_changes,
            estimate_audio_asset_ref_bytes,
        ));
        total
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UndoEntryMetadata {
    pub transaction_id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
    pub before_revision: ProjectRevision,
    pub after_revision: ProjectRevision,
}

#[derive(Debug, Clone)]
enum StoredHistoryPayload {
    HotSnapshot(StructuralProjectSnapshot),
    ColdDelta(Box<CompressedUndoDelta>),
}

#[derive(Debug, Clone)]
struct ArenaHistoryEntry {
    meta: UndoEntryMetadata,
    payload: StoredHistoryPayload,
}

#[derive(Debug, Clone)]
pub struct BoundedUndoArena {
    current: StructuralProjectSnapshot,
    undo_stack: VecDeque<ArenaHistoryEntry>,
    redo_stack: VecDeque<ArenaHistoryEntry>,
    policy: MemoryBudgetPolicy,
    hot_snapshot_count: usize,
    undo_stack_bytes: u64,
    undo_stack_peak_bytes: u64,
    redo_stack_bytes: u64,
    redo_stack_peak_bytes: u64,
    undo_trimmed_count: u64,
    redo_trimmed_count: u64,
}

impl BoundedUndoArena {
    pub fn new(
        initial: &Project,
        policy: MemoryBudgetPolicy,
        hot_snapshot_count: usize,
    ) -> Result<Self, MemoryBudgetError> {
        policy.validate()?;
        if hot_snapshot_count == 0 {
            return Err(MemoryBudgetError::InvalidHotSnapshotCount);
        }
        Ok(Self {
            current: StructuralProjectSnapshot::from_project(initial),
            undo_stack: VecDeque::new(),
            redo_stack: VecDeque::new(),
            policy,
            hot_snapshot_count,
            undo_stack_bytes: 0,
            undo_stack_peak_bytes: 0,
            redo_stack_bytes: 0,
            redo_stack_peak_bytes: 0,
            undo_trimmed_count: 0,
            redo_trimmed_count: 0,
        })
    }

    pub const fn current_snapshot(&self) -> &StructuralProjectSnapshot {
        &self.current
    }

    pub fn current_project(&self) -> Project {
        self.current.to_project()
    }

    pub fn revision(&self) -> ProjectRevision {
        self.current.revision()
    }

    pub const fn policy(&self) -> MemoryBudgetPolicy {
        self.policy
    }

    pub const fn hot_snapshot_count(&self) -> usize {
        self.hot_snapshot_count
    }

    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub const fn undo_stack_bytes(&self) -> u64 {
        self.undo_stack_bytes
    }

    pub const fn undo_stack_peak_bytes(&self) -> u64 {
        self.undo_stack_peak_bytes
    }

    pub const fn redo_stack_bytes(&self) -> u64 {
        self.redo_stack_bytes
    }

    pub const fn redo_stack_peak_bytes(&self) -> u64 {
        self.redo_stack_peak_bytes
    }

    pub const fn undo_trimmed_count(&self) -> u64 {
        self.undo_trimmed_count
    }

    pub const fn redo_trimmed_count(&self) -> u64 {
        self.redo_trimmed_count
    }

    pub fn active_hot_snapshot_count(&self) -> usize {
        let undo_hot = self
            .undo_stack
            .iter()
            .filter(|entry| matches!(entry.payload, StoredHistoryPayload::HotSnapshot(_)))
            .count();
        let redo_hot = self
            .redo_stack
            .iter()
            .filter(|entry| matches!(entry.payload, StoredHistoryPayload::HotSnapshot(_)))
            .count();
        undo_hot.saturating_add(redo_hot)
    }

    pub fn compressed_delta_count(&self) -> usize {
        let undo_cold = self
            .undo_stack
            .iter()
            .filter(|entry| matches!(entry.payload, StoredHistoryPayload::ColdDelta(_)))
            .count();
        let redo_cold = self
            .redo_stack
            .iter()
            .filter(|entry| matches!(entry.payload, StoredHistoryPayload::ColdDelta(_)))
            .count();
        undo_cold.saturating_add(redo_cold)
    }

    pub fn history_summaries(&self) -> Vec<HistoryEntrySummary> {
        self.undo_stack
            .iter()
            .map(|entry| HistoryEntrySummary {
                revision: entry.meta.before_revision,
                transaction_id: entry.meta.transaction_id,
                actor: entry.meta.actor,
                label: entry.meta.label.clone(),
            })
            .collect()
    }

    pub fn latest_undo_meta(&self) -> Option<&UndoEntryMetadata> {
        self.undo_stack.back().map(|entry| &entry.meta)
    }

    pub fn trim_undo_to_depth(&mut self, max_depth: usize) {
        let mut trimmed = false;
        while self.undo_stack.len() > max_depth {
            if self.undo_stack.pop_front().is_some() {
                self.undo_trimmed_count = self.undo_trimmed_count.saturating_add(1);
                trimmed = true;
            } else {
                break;
            }
        }
        if trimmed {
            self.recompute_undo_bytes();
        }
    }

    pub fn snapshot_at_revision(
        &self,
        target_revision: ProjectRevision,
    ) -> Option<(UndoEntryMetadata, StructuralProjectSnapshot)> {
        let target_index = self
            .undo_stack
            .iter()
            .rposition(|entry| entry.meta.before_revision == target_revision)?;
        let meta = self.undo_stack.get(target_index)?.meta.clone();
        let mut cursor = self.current.clone();
        for pos in (target_index..self.undo_stack.len()).rev() {
            let entry = self.undo_stack.get(pos)?;
            match &entry.payload {
                StoredHistoryPayload::HotSnapshot(snapshot) => {
                    cursor = snapshot.clone();
                }
                StoredHistoryPayload::ColdDelta(delta) => {
                    delta.apply_backward(&mut cursor).ok()?;
                }
            }
        }
        Some((meta, cursor))
    }

    pub fn commit_project(
        &mut self,
        transaction_id: TransactionId,
        actor: Actor,
        label: NonEmptyString,
        next_project: &Project,
    ) {
        let next_snapshot =
            StructuralProjectSnapshot::from_project_sharing(next_project, &self.current);
        self.commit_snapshot(transaction_id, actor, label, next_snapshot);
    }

    pub fn commit_snapshot(
        &mut self,
        transaction_id: TransactionId,
        actor: Actor,
        label: NonEmptyString,
        next_snapshot: StructuralProjectSnapshot,
    ) {
        let before_revision = self.current.revision();
        let after_revision = next_snapshot.revision();
        let previous = std::mem::replace(&mut self.current, next_snapshot);

        self.undo_stack.push_back(ArenaHistoryEntry {
            meta: UndoEntryMetadata {
                transaction_id,
                actor,
                label,
                before_revision,
                after_revision,
            },
            payload: StoredHistoryPayload::HotSnapshot(previous),
        });
        self.redo_stack.clear();
        self.redo_stack_bytes = 0;
        self.enforce_undo_budget();
    }

    pub fn undo(&mut self) -> Result<UndoEntryMetadata, MemoryBudgetError> {
        let entry = self
            .undo_stack
            .pop_back()
            .ok_or(MemoryBudgetError::NothingToUndo)?;
        let current_before_undo = self.current.clone();
        let (restored, redo_payload) = match entry.payload {
            StoredHistoryPayload::HotSnapshot(snapshot) => (
                snapshot,
                StoredHistoryPayload::HotSnapshot(current_before_undo),
            ),
            StoredHistoryPayload::ColdDelta(delta) => {
                let mut working = current_before_undo;
                delta.apply_backward(&mut working)?;
                (working, StoredHistoryPayload::ColdDelta(delta))
            }
        };

        self.current = restored;
        self.redo_stack.push_back(ArenaHistoryEntry {
            meta: entry.meta.clone(),
            payload: redo_payload,
        });
        self.recompute_undo_bytes();
        self.enforce_redo_budget();
        Ok(entry.meta)
    }

    pub fn redo(&mut self) -> Result<UndoEntryMetadata, MemoryBudgetError> {
        let entry = self
            .redo_stack
            .pop_back()
            .ok_or(MemoryBudgetError::NothingToRedo)?;
        let current_before_redo = self.current.clone();
        let (restored, undo_payload) = match entry.payload {
            StoredHistoryPayload::HotSnapshot(snapshot) => (
                snapshot,
                StoredHistoryPayload::HotSnapshot(current_before_redo),
            ),
            StoredHistoryPayload::ColdDelta(delta) => {
                let mut working = current_before_redo;
                delta.apply_forward(&mut working)?;
                (working, StoredHistoryPayload::ColdDelta(delta))
            }
        };

        self.current = restored;
        self.undo_stack.push_back(ArenaHistoryEntry {
            meta: entry.meta.clone(),
            payload: undo_payload,
        });
        self.recompute_redo_bytes();
        self.enforce_undo_budget();
        Ok(entry.meta)
    }

    pub fn compress_all_hot_snapshots(&mut self) {
        while self.demote_oldest_hot_undo() {}
        while self.demote_oldest_hot_redo() {}
        self.recompute_undo_bytes();
        self.recompute_redo_bytes();
    }

    fn enforce_undo_budget(&mut self) {
        let mut hot_count = self
            .undo_stack
            .iter()
            .filter(|entry| matches!(entry.payload, StoredHistoryPayload::HotSnapshot(_)))
            .count();
        while hot_count > self.hot_snapshot_count {
            if !self.demote_oldest_hot_undo() {
                break;
            }
            hot_count = hot_count.saturating_sub(1);
        }

        self.recompute_undo_bytes();

        while self.undo_stack_bytes > self.policy.undo_stack_max_bytes {
            if self.demote_oldest_hot_undo() {
                self.recompute_undo_bytes();
                continue;
            }
            if self.undo_stack.pop_front().is_some() {
                self.undo_trimmed_count = self.undo_trimmed_count.saturating_add(1);
                self.recompute_undo_bytes();
            } else {
                break;
            }
        }
        if self.undo_stack_bytes > self.undo_stack_peak_bytes {
            self.undo_stack_peak_bytes = self.undo_stack_bytes;
        }
    }

    fn enforce_redo_budget(&mut self) {
        let mut hot_count = self
            .redo_stack
            .iter()
            .filter(|entry| matches!(entry.payload, StoredHistoryPayload::HotSnapshot(_)))
            .count();
        while hot_count > self.hot_snapshot_count {
            if !self.demote_oldest_hot_redo() {
                break;
            }
            hot_count = hot_count.saturating_sub(1);
        }

        self.recompute_redo_bytes();

        while self.redo_stack_bytes > self.policy.redo_stack_max_bytes {
            if self.demote_oldest_hot_redo() {
                self.recompute_redo_bytes();
                continue;
            }
            if self.redo_stack.pop_front().is_some() {
                self.redo_trimmed_count = self.redo_trimmed_count.saturating_add(1);
                self.recompute_redo_bytes();
            } else {
                break;
            }
        }
        if self.redo_stack_bytes > self.redo_stack_peak_bytes {
            self.redo_stack_peak_bytes = self.redo_stack_bytes;
        }
    }

    fn demote_oldest_hot_undo(&mut self) -> bool {
        let Some(index) = self
            .undo_stack
            .iter()
            .position(|entry| matches!(entry.payload, StoredHistoryPayload::HotSnapshot(_)))
        else {
            return false;
        };

        let after_snapshot = self.resolve_undo_after_snapshot(index);
        let Some(after_snapshot) = after_snapshot else {
            return false;
        };

        let Some(entry) = self.undo_stack.get_mut(index) else {
            return false;
        };
        if let StoredHistoryPayload::HotSnapshot(before_snapshot) = &entry.payload {
            let delta = CompressedUndoDelta::between(before_snapshot, &after_snapshot);
            entry.payload = StoredHistoryPayload::ColdDelta(Box::new(delta));
            true
        } else {
            false
        }
    }

    fn resolve_undo_after_snapshot(&self, index: usize) -> Option<StructuralProjectSnapshot> {
        let next_index = index.checked_add(1)?;
        if next_index >= self.undo_stack.len() {
            return Some(self.current.clone());
        }
        if let Some(next_entry) = self.undo_stack.get(next_index)
            && let StoredHistoryPayload::HotSnapshot(snapshot) = &next_entry.payload
        {
            return Some(snapshot.clone());
        }
        let mut cursor = self.current.clone();
        for pos in (next_index..self.undo_stack.len()).rev() {
            let entry = self.undo_stack.get(pos)?;
            match &entry.payload {
                StoredHistoryPayload::HotSnapshot(snapshot) => {
                    cursor = snapshot.clone();
                }
                StoredHistoryPayload::ColdDelta(delta) => {
                    delta.apply_backward(&mut cursor).ok()?;
                }
            }
        }
        Some(cursor)
    }

    fn demote_oldest_hot_redo(&mut self) -> bool {
        let Some(index) = self
            .redo_stack
            .iter()
            .position(|entry| matches!(entry.payload, StoredHistoryPayload::HotSnapshot(_)))
        else {
            return false;
        };

        let before_snapshot = self.resolve_redo_before_snapshot(index);
        let Some(before_snapshot) = before_snapshot else {
            return false;
        };

        let Some(entry) = self.redo_stack.get_mut(index) else {
            return false;
        };
        if let StoredHistoryPayload::HotSnapshot(after_snapshot) = &entry.payload {
            let delta = CompressedUndoDelta::between(&before_snapshot, after_snapshot);
            entry.payload = StoredHistoryPayload::ColdDelta(Box::new(delta));
            true
        } else {
            false
        }
    }

    fn resolve_redo_before_snapshot(&self, index: usize) -> Option<StructuralProjectSnapshot> {
        let next_index = index.checked_add(1)?;
        if next_index >= self.redo_stack.len() {
            return Some(self.current.clone());
        }
        if let Some(next_entry) = self.redo_stack.get(next_index)
            && let StoredHistoryPayload::HotSnapshot(snapshot) = &next_entry.payload
        {
            return Some(snapshot.clone());
        }
        let mut cursor = self.current.clone();
        for pos in (next_index..self.redo_stack.len()).rev() {
            let entry = self.redo_stack.get(pos)?;
            match &entry.payload {
                StoredHistoryPayload::HotSnapshot(snapshot) => {
                    cursor = snapshot.clone();
                }
                StoredHistoryPayload::ColdDelta(delta) => {
                    delta.apply_forward(&mut cursor).ok()?;
                }
            }
        }
        Some(cursor)
    }

    fn recompute_undo_bytes(&mut self) {
        self.undo_stack_bytes = estimate_history_stack_bytes(&self.undo_stack);
    }

    fn recompute_redo_bytes(&mut self) {
        self.redo_stack_bytes = estimate_history_stack_bytes(&self.redo_stack);
    }
}

fn estimate_history_stack_bytes(stack: &VecDeque<ArenaHistoryEntry>) -> u64 {
    let mut seen_ptrs = BTreeSet::new();
    let entry_fixed = usize_to_u64(size_of::<ArenaHistoryEntry>());
    stack.iter().fold(0_u64, |acc, entry| {
        let label_bytes = usize_to_u64(entry.meta.label.as_str().len());
        let payload_bytes = match &entry.payload {
            StoredHistoryPayload::HotSnapshot(snapshot) => {
                snapshot.estimate_unique_bytes(&mut seen_ptrs)
            }
            StoredHistoryPayload::ColdDelta(delta) => delta.estimated_bytes(),
        };
        acc.saturating_add(entry_fixed)
            .saturating_add(label_bytes)
            .saturating_add(payload_bytes)
    })
}

fn diff_field<T: Clone + PartialEq>(before: &T, after: &T) -> Option<FieldSwap<T>> {
    if before == after {
        None
    } else {
        Some(FieldSwap {
            before: before.clone(),
            after: after.clone(),
        })
    }
}

fn diff_value_map<K: Copy + Ord, V: Clone + PartialEq>(
    before: &BTreeMap<K, V>,
    after: &BTreeMap<K, V>,
) -> BTreeMap<K, EntitySwap<V>> {
    let mut diff = BTreeMap::new();
    for (k, prev) in before {
        match after.get(k) {
            None => {
                diff.insert(*k, EntitySwap::Removed(prev.clone()));
            }
            Some(next) if next != prev => {
                diff.insert(
                    *k,
                    EntitySwap::Replaced {
                        before: prev.clone(),
                        after: next.clone(),
                    },
                );
            }
            Some(_) => {}
        }
    }
    for (k, next) in after {
        if !before.contains_key(k) {
            diff.insert(*k, EntitySwap::Inserted(next.clone()));
        }
    }
    diff
}

fn diff_arc_map<K: Copy + Ord, V: PartialEq>(
    before: &BTreeMap<K, Arc<V>>,
    after: &BTreeMap<K, Arc<V>>,
) -> BTreeMap<K, EntitySwap<Arc<V>>> {
    let mut diff = BTreeMap::new();
    for (k, prev) in before {
        match after.get(k) {
            None => {
                diff.insert(*k, EntitySwap::Removed(Arc::clone(prev)));
            }
            Some(next) if !Arc::ptr_eq(prev, next) && **prev != **next => {
                diff.insert(
                    *k,
                    EntitySwap::Replaced {
                        before: Arc::clone(prev),
                        after: Arc::clone(next),
                    },
                );
            }
            Some(_) => {}
        }
    }
    for (k, next) in after {
        if !before.contains_key(k) {
            diff.insert(*k, EntitySwap::Inserted(Arc::clone(next)));
        }
    }
    diff
}

fn apply_value_map_forward<K: Copy + Ord, V: Clone>(
    target: &mut BTreeMap<K, V>,
    diff: &BTreeMap<K, EntitySwap<V>>,
) {
    for (k, change) in diff {
        match change {
            EntitySwap::Inserted(value) | EntitySwap::Replaced { after: value, .. } => {
                target.insert(*k, value.clone());
            }
            EntitySwap::Removed(_) => {
                target.remove(k);
            }
        }
    }
}

fn apply_value_map_backward<K: Copy + Ord, V: Clone>(
    target: &mut BTreeMap<K, V>,
    diff: &BTreeMap<K, EntitySwap<V>>,
) {
    for (k, change) in diff {
        match change {
            EntitySwap::Inserted(_) => {
                target.remove(k);
            }
            EntitySwap::Removed(value) | EntitySwap::Replaced { before: value, .. } => {
                target.insert(*k, value.clone());
            }
        }
    }
}

fn apply_arc_map_forward<K: Copy + Ord, V>(
    target: &mut BTreeMap<K, Arc<V>>,
    diff: &BTreeMap<K, EntitySwap<Arc<V>>>,
) {
    for (k, change) in diff {
        match change {
            EntitySwap::Inserted(value) | EntitySwap::Replaced { after: value, .. } => {
                target.insert(*k, Arc::clone(value));
            }
            EntitySwap::Removed(_) => {
                target.remove(k);
            }
        }
    }
}

fn apply_arc_map_backward<K: Copy + Ord, V>(
    target: &mut BTreeMap<K, Arc<V>>,
    diff: &BTreeMap<K, EntitySwap<Arc<V>>>,
) {
    for (k, change) in diff {
        match change {
            EntitySwap::Inserted(_) => {
                target.remove(k);
            }
            EntitySwap::Removed(value) | EntitySwap::Replaced { before: value, .. } => {
                target.insert(*k, Arc::clone(value));
            }
        }
    }
}

fn estimate_entity_swap_bytes<T, F>(swap: &EntitySwap<T>, estimator: F) -> u64
where
    F: Fn(&T) -> u64,
{
    match swap {
        EntitySwap::Inserted(value) | EntitySwap::Removed(value) => estimator(value),
        EntitySwap::Replaced { before, after } => {
            estimator(before).saturating_add(estimator(after))
        }
    }
}

fn estimate_arc_swap_map<K, V, F>(map: &BTreeMap<K, EntitySwap<Arc<V>>>, estimator: F) -> u64
where
    F: Fn(&V) -> u64,
{
    map.values().fold(0_u64, |acc, swap| {
        let swap_bytes = match swap {
            EntitySwap::Inserted(value) | EntitySwap::Removed(value) => {
                ARC_CONTROL_BLOCK_BYTES.saturating_add(estimator(value))
            }
            EntitySwap::Replaced { before, after } => ARC_CONTROL_BLOCK_BYTES
                .saturating_add(estimator(before))
                .saturating_add(ARC_CONTROL_BLOCK_BYTES)
                .saturating_add(estimator(after)),
        };
        acc.saturating_add(BTREE_ENTRY_OVERHEAD_BYTES)
            .saturating_add(swap_bytes)
    })
}
