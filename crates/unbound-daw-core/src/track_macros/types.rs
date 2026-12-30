use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::id::{PatchNodeId, ProjectRevision, TrackId};
use crate::patch::{NonEmptyString, ParamKey};
use crate::sampler_mastering::{MacroBankSpec, MacroCurve, SamplerMasteringError};

pub const TRACK_MACROS_EXTENSION_KEY: &str = "track_macros_v1";
pub const TRACK_MACRO_SLOT_COUNT: usize = 8;
pub const MAX_BINDINGS_PER_MACRO: usize = 16;
pub const MIN_MACRO_NORM: f64 = 0.0;
pub const MAX_MACRO_NORM: f64 = 1.0;
pub const MAX_MIDI_CC: u8 = 127;

const fn default_enabled() -> bool {
    true
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct PhysicalValueRange {
    pub min: f64,
    pub max: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackMacroBindingSpec {
    pub node_id: PatchNodeId,
    pub param_key: ParamKey,
    pub range_start_norm: f64,
    pub range_end_norm: f64,
    pub curve: MacroCurve,
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical_range: Option<PhysicalValueRange>,
}

impl TrackMacroBindingSpec {
    pub fn is_inverted(&self) -> bool {
        self.range_start_norm > self.range_end_norm
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackMacroSlotSpec {
    pub index: u8,
    pub label: NonEmptyString,
    pub value_norm: f64,
    pub default_norm: f64,
    #[serde(default)]
    pub bipolar_display: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub midi_cc: Option<u8>,
    #[serde(default)]
    pub bindings: Vec<TrackMacroBindingSpec>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrackMacroBankSpec {
    pub track_id: TrackId,
    pub slots: [TrackMacroSlotSpec; TRACK_MACRO_SLOT_COUNT],
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ProjectTrackMacrosState {
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub banks: BTreeMap<TrackId, TrackMacroBankSpec>,
}

impl ProjectTrackMacrosState {
    pub fn is_empty(&self) -> bool {
        self.banks.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EvaluatedTrackMacroTarget {
    pub track_id: TrackId,
    pub slot_index: u8,
    pub node_id: PatchNodeId,
    pub param_key: ParamKey,
    pub value_norm: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub physical_value: Option<f64>,
    pub inverted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum MacroCommand {
    UpsertTrackBank {
        bank: Box<TrackMacroBankSpec>,
    },
    RemoveTrackBank {
        track_id: TrackId,
    },
    ImportLegacyBank {
        track_id: TrackId,
        default_node_id: PatchNodeId,
        legacy_bank: Box<MacroBankSpec>,
    },
    SetSlotValue {
        track_id: TrackId,
        slot_index: u8,
        value_norm: f64,
    },
    ResetSlotValue {
        track_id: TrackId,
        slot_index: u8,
    },
    ResetTrackValues {
        track_id: TrackId,
    },
    RenameSlot {
        track_id: TrackId,
        slot_index: u8,
        label: NonEmptyString,
    },
    SetSlotMidiCc {
        track_id: TrackId,
        slot_index: u8,
        midi_cc: Option<u8>,
    },
    SetSlotBipolarDisplay {
        track_id: TrackId,
        slot_index: u8,
        bipolar_display: bool,
    },
    UpsertBinding {
        track_id: TrackId,
        slot_index: u8,
        binding: TrackMacroBindingSpec,
    },
    RemoveBinding {
        track_id: TrackId,
        slot_index: u8,
        node_id: PatchNodeId,
        param_key: ParamKey,
    },
    SetBindingEnabled {
        track_id: TrackId,
        slot_index: u8,
        node_id: PatchNodeId,
        param_key: ParamKey,
        enabled: bool,
    },
    UpdateSlot {
        track_id: TrackId,
        slot: Box<TrackMacroSlotSpec>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MacroDiffAction {
    Added,
    Modified,
    Removed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroDiffChange {
    pub track_id: TrackId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub slot_index: Option<u8>,
    pub action: MacroDiffAction,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct MacroDiffSummary {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks_added: Vec<TrackId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks_removed: Vec<TrackId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tracks_modified: Vec<TrackId>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub changes: Vec<MacroDiffChange>,
}

impl MacroDiffSummary {
    pub fn is_empty(&self) -> bool {
        self.tracks_added.is_empty()
            && self.tracks_removed.is_empty()
            && self.tracks_modified.is_empty()
            && self.changes.is_empty()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MacroUndoRecord {
    pub command: MacroCommand,
    pub previous_revision: ProjectRevision,
    pub next_revision: ProjectRevision,
    pub before_state: ProjectTrackMacrosState,
    pub after_state: ProjectTrackMacrosState,
    pub diff: MacroDiffSummary,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum TrackMacroError {
    #[error("track {} not found", .0.get())]
    TrackNotFound(TrackId),
    #[error("track macro bank not found for track {}", .0.get())]
    TrackBankNotFound(TrackId),
    #[error("track macro bank track_id mismatch: map key {} vs spec {}", key.get(), spec.get())]
    TrackBankIdMismatch { key: TrackId, spec: TrackId },
    #[error("patch node {} not found on track {}", node_id.get(), track_id.get())]
    PatchNodeNotFound {
        track_id: TrackId,
        node_id: PatchNodeId,
    },
    #[error("invalid macro slot index {index}; expected 0..{TRACK_MACRO_SLOT_COUNT}")]
    InvalidSlotIndex { index: u8 },
    #[error("macro slot at position {expected} has mismatched index {actual}")]
    SlotIndexMismatch { expected: u8, actual: u8 },
    #[error("invalid MIDI CC {cc}; expected 0..={MAX_MIDI_CC}")]
    InvalidMidiCc { cc: u8 },
    #[error("non-finite float for field '{field}': {value}")]
    NonFiniteFloat { field: &'static str, value: f64 },
    #[error("field '{field}' value {value} out of range {min}..={max}")]
    FloatOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("invalid physical value range [{min}, {max}]; expected finite values with min <= max")]
    InvalidPhysicalRange { min: f64, max: f64 },
    #[error("macro slot {slot_index} has {count} bindings, exceeding maximum {max}")]
    TooManyBindings {
        slot_index: u8,
        count: usize,
        max: usize,
    },
    #[error(
        "duplicate macro binding target (node {}, param '{param_key}') in slot {slot_index}",
        node_id.get()
    )]
    DuplicateBindingTarget {
        slot_index: u8,
        node_id: PatchNodeId,
        param_key: String,
    },
    #[error(
        "macro binding (node {}, param '{param_key}') not found in track {} slot {slot_index}",
        node_id.get(),
        track_id.get()
    )]
    BindingNotFound {
        track_id: TrackId,
        slot_index: u8,
        node_id: PatchNodeId,
        param_key: String,
    },
    #[error("preset '{preset_id}' does not define a legacy macro bank")]
    PresetMissingMacroBank { preset_id: String },
    #[error("invalid legacy macro bank: {source}")]
    LegacyMacroBankInvalid {
        #[source]
        source: SamplerMasteringError,
    },
    #[error("project revision overflow")]
    RevisionOverflow,
    #[error("invalid track_macros extension payload: {reason}")]
    InvalidExtensionPayload { reason: String },
}
