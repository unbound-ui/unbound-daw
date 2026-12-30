use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::arranger_track::{ArrangerSectionId, ArrangerSectionKind, ArrangerTrackError};
use crate::id::{AudioClipId, ClipId, IdError, TrackId};
use crate::model::ModelError;
use crate::patch::ValueError;
use crate::tempo_map::TempoMapError;
use crate::timebase::{Tick, TickDuration, TimebaseError};

pub const DEFAULT_ARRANGEMENT_HISTORY_DEPTH: usize = 128;
pub const MIN_MICRO_FADE_MS: f64 = 2.0;
pub const MAX_MICRO_FADE_MS: f64 = 50.0;
pub const DEFAULT_MICRO_FADE_MS: f64 = 10.0;
pub const DEFAULT_MIN_OVERLAP_MS: f64 = 1.0;
pub const MIN_CROSSFADE_TENSION: f64 = -1.0;
pub const MAX_CROSSFADE_TENSION: f64 = 1.0;
pub const MIN_CENTER_BIAS: f64 = -0.8;
pub const MAX_CENTER_BIAS: f64 = 0.8;
pub const MIN_ARRANGER_REPEAT_COUNT: u16 = 1;
pub const MAX_ARRANGER_REPEAT_COUNT: u16 = 16;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ArrangementErgonomicsError {
    #[error("track {0:?} not found")]
    TrackNotFound(TrackId),
    #[error("track {0:?} is locked")]
    TrackLocked(TrackId),
    #[error("clip {0} not found")]
    ClipNotFound(u64),
    #[error("ripple shift {delta_ticks} would underflow tick {entity_tick}")]
    NegativeTickUnderflow { entity_tick: u64, delta_ticks: i64 },
    #[error("tick arithmetic overflow")]
    TickOverflow,
    #[error("invalid tick range: start {} >= end {}", start.get(), end.get())]
    InvalidRange { start: Tick, end: Tick },
    #[error("crossfade duration {0} ms is out of range")]
    InvalidCrossfadeDurationMs(String),
    #[error("crossfade tension {0} is out of range")]
    InvalidCrossfadeTension(String),
    #[error("crossfade center bias {0} is out of range")]
    InvalidCenterBias(String),
    #[error("audio clips {first:?} and {second:?} do not form a valid crossfade pair")]
    InvalidFadePair {
        first: AudioClipId,
        second: AudioClipId,
    },
    #[error("arranger section {0:?} not found")]
    SectionNotFound(ArrangerSectionId),
    #[error("arranger chain entry {0:?} not found")]
    ChainEntryNotFound(ArrangerChainEntryId),
    #[error("repeat count {0} is out of range 1..=16")]
    InvalidRepeatCount(u16),
    #[error("arranger chain has no active unmuted entries")]
    EmptyArrangerChain,
    #[error(transparent)]
    ArrangerTrack(#[from] ArrangerTrackError),
    #[error(transparent)]
    Model(#[from] ModelError),
    #[error(transparent)]
    TempoMap(#[from] TempoMapError),
    #[error(transparent)]
    Timebase(#[from] TimebaseError),
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error(transparent)]
    Id(#[from] IdError),
    #[error("snapshot serialization failed: {0}")]
    Serialization(String),
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RippleEditMode {
    #[default]
    Off,
    SingleTrack,
    AllTracks,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RippleOperation {
    DeleteRange {
        track_id: TrackId,
        start_tick: Tick,
        duration_ticks: TickDuration,
    },
    InsertGap {
        track_id: TrackId,
        at_tick: Tick,
        duration_ticks: TickDuration,
    },
    ShiftClip {
        track_id: TrackId,
        clip_id: ClipId,
        delta_ticks: i64,
    },
    ShiftAudioClip {
        track_id: TrackId,
        clip_id: AudioClipId,
        delta_ticks: i64,
    },
    ResizeClipDuration {
        track_id: TrackId,
        clip_id: ClipId,
        new_duration: TickDuration,
    },
    ResizeAudioClipDuration {
        track_id: TrackId,
        clip_id: AudioClipId,
        new_duration: TickDuration,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RippleEditConfig {
    pub mode: RippleEditMode,
    pub locked_tracks: BTreeSet<TrackId>,
    pub sync_automation: bool,
    pub sync_tempo_map: bool,
    pub sync_arranger_sections: bool,
}

impl Default for RippleEditConfig {
    fn default() -> Self {
        Self {
            mode: RippleEditMode::SingleTrack,
            locked_tracks: BTreeSet::new(),
            sync_automation: true,
            sync_tempo_map: true,
            sync_arranger_sections: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RippleImpactPreview {
    pub mode: RippleEditMode,
    pub anchor_tick: Tick,
    pub delta_ticks: i64,
    pub affected_track_ids: Vec<TrackId>,
    pub skipped_locked_tracks: Vec<TrackId>,
    pub affected_midi_clips: usize,
    pub affected_audio_clips: usize,
    pub affected_automation_points: usize,
    pub affected_tempo_points: usize,
    pub affected_arranger_sections: usize,
    pub would_underflow: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangementProjectSnapshot {
    pub project_json: Vec<u8>,
    pub content_hash: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangementUndoRecord {
    pub label: String,
    pub before: ArrangementProjectSnapshot,
    pub after: ArrangementProjectSnapshot,
}

#[derive(Debug, Clone)]
pub struct ArrangementHistory {
    undo_stack: Vec<ArrangementUndoRecord>,
    redo_stack: Vec<ArrangementUndoRecord>,
    max_depth: usize,
}

impl Default for ArrangementHistory {
    fn default() -> Self {
        Self::new()
    }
}

impl ArrangementHistory {
    pub fn new() -> Self {
        Self::with_max_depth(DEFAULT_ARRANGEMENT_HISTORY_DEPTH)
    }

    pub fn with_max_depth(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: max_depth.max(1),
        }
    }

    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn clear(&mut self) {
        self.undo_stack.clear();
        self.redo_stack.clear();
    }

    pub(crate) fn push_record(&mut self, record: ArrangementUndoRecord) {
        self.redo_stack.clear();
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(record);
    }

    pub(crate) fn pop_undo(&mut self) -> Option<ArrangementUndoRecord> {
        self.undo_stack.pop()
    }

    pub(crate) fn push_redo(&mut self, record: ArrangementUndoRecord) {
        self.redo_stack.push(record);
    }

    pub(crate) fn pop_redo(&mut self) -> Option<ArrangementUndoRecord> {
        self.redo_stack.pop()
    }

    pub(crate) fn push_undo_preserving_redo(&mut self, record: ArrangementUndoRecord) {
        self.undo_stack.push(record);
    }
}

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum CrossfadeCurveKind {
    #[default]
    EqualPower,
    Linear,
    SCurve,
}

#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CrossfadeSymmetry {
    #[default]
    Symmetric,
    Asymmetric {
        center_bias: f64,
    },
}

impl CrossfadeSymmetry {
    pub fn bias_value(self) -> f64 {
        match self {
            Self::Symmetric => 0.0,
            Self::Asymmetric { center_bias } => center_bias,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AutoCrossfadeConfig {
    pub enabled: bool,
    pub default_curve: CrossfadeCurveKind,
    pub default_micro_fade_ms: f64,
    pub min_overlap_ms: f64,
    pub default_tension: f64,
}

impl Default for AutoCrossfadeConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            default_curve: CrossfadeCurveKind::EqualPower,
            default_micro_fade_ms: DEFAULT_MICRO_FADE_MS,
            min_overlap_ms: DEFAULT_MIN_OVERLAP_MS,
            default_tension: 0.0,
        }
    }
}

impl AutoCrossfadeConfig {
    pub fn validate(&self) -> Result<(), ArrangementErgonomicsError> {
        if !self.default_micro_fade_ms.is_finite()
            || !(MIN_MICRO_FADE_MS..=MAX_MICRO_FADE_MS).contains(&self.default_micro_fade_ms)
        {
            return Err(ArrangementErgonomicsError::InvalidCrossfadeDurationMs(
                format!("{:.3}", self.default_micro_fade_ms),
            ));
        }
        if !self.min_overlap_ms.is_finite() || self.min_overlap_ms <= 0.0 {
            return Err(ArrangementErgonomicsError::InvalidCrossfadeDurationMs(
                format!("{:.3}", self.min_overlap_ms),
            ));
        }
        if !self.default_tension.is_finite()
            || !(MIN_CROSSFADE_TENSION..=MAX_CROSSFADE_TENSION).contains(&self.default_tension)
        {
            return Err(ArrangementErgonomicsError::InvalidCrossfadeTension(
                format!("{:.3}", self.default_tension),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AudioCrossfadeZone {
    pub track_id: TrackId,
    pub outgoing_clip_id: AudioClipId,
    pub incoming_clip_id: AudioClipId,
    pub start_tick: Tick,
    pub end_tick: Tick,
    pub curve: CrossfadeCurveKind,
    pub tension: f64,
    pub center_bias: f64,
    pub is_micro_fade: bool,
}

impl AudioCrossfadeZone {
    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.get().saturating_sub(self.start_tick.get())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CrossfadeGainSample {
    pub position: f64,
    pub outgoing_gain: f64,
    pub incoming_gain: f64,
    pub power_sum: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClickFreeVerificationReport {
    pub sample_count: usize,
    pub max_adjacent_delta: f64,
    pub max_dc_step: f64,
    pub max_equal_power_error: f64,
    pub endpoint_continuity_ok: bool,
    pub click_free: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ArrangerChainEntryId(u64);

impl ArrangerChainEntryId {
    pub const fn new(value: u64) -> Self {
        Self(value)
    }

    pub const fn get(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrangerChainEntry {
    pub id: ArrangerChainEntryId,
    pub section_id: ArrangerSectionId,
    pub repeat_count: u16,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ArrangerChainPlan {
    pub entries: Vec<ArrangerChainEntry>,
    pub next_entry_id: u64,
}

impl ArrangerChainPlan {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            next_entry_id: 1,
        }
    }

    pub fn from_sections(section_ids: &[ArrangerSectionId]) -> Self {
        let mut plan = Self::new();
        for &section_id in section_ids {
            let _ = plan.append_section(section_id, 1);
        }
        plan
    }

    pub fn append_section(
        &mut self,
        section_id: ArrangerSectionId,
        repeat_count: u16,
    ) -> Result<ArrangerChainEntryId, ArrangementErgonomicsError> {
        if !(MIN_ARRANGER_REPEAT_COUNT..=MAX_ARRANGER_REPEAT_COUNT).contains(&repeat_count) {
            return Err(ArrangementErgonomicsError::InvalidRepeatCount(repeat_count));
        }
        let next_floor = self
            .entries
            .iter()
            .map(|e| e.id.get())
            .max()
            .unwrap_or(0)
            .saturating_add(1);
        if self.next_entry_id < next_floor {
            self.next_entry_id = next_floor;
        }
        let id = ArrangerChainEntryId::new(self.next_entry_id);
        self.next_entry_id = self.next_entry_id.saturating_add(1);
        self.entries.push(ArrangerChainEntry {
            id,
            section_id,
            repeat_count,
            muted: false,
        });
        Ok(id)
    }

    pub fn remove_entry(
        &mut self,
        entry_id: ArrangerChainEntryId,
    ) -> Result<(), ArrangementErgonomicsError> {
        let pos = self
            .entries
            .iter()
            .position(|e| e.id == entry_id)
            .ok_or(ArrangementErgonomicsError::ChainEntryNotFound(entry_id))?;
        self.entries.remove(pos);
        Ok(())
    }

    pub fn move_entry(
        &mut self,
        entry_id: ArrangerChainEntryId,
        target_index: usize,
    ) -> Result<(), ArrangementErgonomicsError> {
        let pos = self
            .entries
            .iter()
            .position(|e| e.id == entry_id)
            .ok_or(ArrangementErgonomicsError::ChainEntryNotFound(entry_id))?;
        let bounded = target_index.min(self.entries.len().saturating_sub(1));
        if pos != bounded {
            let entry = self.entries.remove(pos);
            self.entries.insert(bounded, entry);
        }
        Ok(())
    }

    pub fn set_repeat_count(
        &mut self,
        entry_id: ArrangerChainEntryId,
        repeat_count: u16,
    ) -> Result<(), ArrangementErgonomicsError> {
        if !(MIN_ARRANGER_REPEAT_COUNT..=MAX_ARRANGER_REPEAT_COUNT).contains(&repeat_count) {
            return Err(ArrangementErgonomicsError::InvalidRepeatCount(repeat_count));
        }
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.id == entry_id)
            .ok_or(ArrangementErgonomicsError::ChainEntryNotFound(entry_id))?;
        entry.repeat_count = repeat_count;
        Ok(())
    }

    pub fn toggle_mute(
        &mut self,
        entry_id: ArrangerChainEntryId,
    ) -> Result<bool, ArrangementErgonomicsError> {
        let entry = self
            .entries
            .iter_mut()
            .find(|e| e.id == entry_id)
            .ok_or(ArrangementErgonomicsError::ChainEntryNotFound(entry_id))?;
        entry.muted = !entry.muted;
        Ok(entry.muted)
    }

    pub fn build_playback_sequence(
        &self,
        doc: &crate::arranger_track::ArrangerTrackDocument,
    ) -> Result<Vec<ArrangerPlaybackStep>, ArrangementErgonomicsError> {
        let mut steps = Vec::new();
        let mut cursor_tick = 0u64;
        for entry in &self.entries {
            if entry.muted {
                continue;
            }
            if !(MIN_ARRANGER_REPEAT_COUNT..=MAX_ARRANGER_REPEAT_COUNT)
                .contains(&entry.repeat_count)
            {
                return Err(ArrangementErgonomicsError::InvalidRepeatCount(
                    entry.repeat_count,
                ));
            }
            let section = doc.section(entry.section_id).ok_or(
                ArrangementErgonomicsError::SectionNotFound(entry.section_id),
            )?;
            for repeat_idx in 0..entry.repeat_count {
                let start = Tick::new(cursor_tick);
                let next_cursor = cursor_tick
                    .checked_add(section.duration_ticks.get())
                    .ok_or(ArrangementErgonomicsError::TickOverflow)?;
                steps.push(ArrangerPlaybackStep {
                    step_index: steps.len(),
                    entry_id: entry.id,
                    section_id: section.id,
                    section_name: section.name.as_str().to_string(),
                    section_kind: section.kind,
                    repeat_iteration: repeat_idx + 1,
                    repeat_total: entry.repeat_count,
                    source_start_tick: section.start_tick,
                    source_duration_ticks: section.duration_ticks,
                    flattened_start_tick: start,
                    flattened_duration_ticks: section.duration_ticks,
                });
                cursor_tick = next_cursor;
            }
        }
        if steps.is_empty() {
            return Err(ArrangementErgonomicsError::EmptyArrangerChain);
        }
        Ok(steps)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrangerPlaybackStep {
    pub step_index: usize,
    pub entry_id: ArrangerChainEntryId,
    pub section_id: ArrangerSectionId,
    pub section_name: String,
    pub section_kind: ArrangerSectionKind,
    pub repeat_iteration: u16,
    pub repeat_total: u16,
    pub source_start_tick: Tick,
    pub source_duration_ticks: TickDuration,
    pub flattened_start_tick: Tick,
    pub flattened_duration_ticks: TickDuration,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArrangerFlattenReport {
    pub steps: Vec<ArrangerPlaybackStep>,
    pub total_ticks: u64,
    pub midi_clips_written: usize,
    pub audio_clips_written: usize,
    pub automation_points_written: usize,
    pub tempo_points_written: usize,
    pub time_signature_points_written: usize,
    pub sections_written: usize,
}
