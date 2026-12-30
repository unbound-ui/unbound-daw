use std::collections::BTreeMap;
use std::num::NonZeroUsize;

use serde::{Deserialize, Serialize};

use crate::acoustic_drum_model::AcousticDrumStudioState;
use crate::adaptive_music_model::AdaptiveMusicDocument;
use crate::analog_filterbank_model::AnalogFilterbankStudioState;
use crate::arranger_track::ArrangerCommand;
use crate::audio_clip::{AudioAssetRef, AudioClip};
use crate::audio_slicing::{AudioSlicePlan, AudioSlicingCommand};
use crate::automation::{AutomationLane, AutomationPoint, ModulationRoute, Modulator};
use crate::broadcast_loudness_spec::BroadcastLoudnessConfig;
use crate::comping::{CompingCommand, TakeLaneGroupId};
use crate::control_surface_model::ControlSurfaceState;
use crate::diff::ProjectDiff;
use crate::dj_deck_model::DjStemStudioState;
use crate::electric_piano_model::ElectricPianoStudioState;
use crate::expression_map_model::ExpressionMapsStudioState;
use crate::film_scoring_studio_bridge::FilmScoringStudioState;
use crate::fm_additive_synth_model::FmAdditiveProjectState;
use crate::folder_vca::FolderVcaCommand;
use crate::freeze::{BounceInPlaceOptions, FreezeAssetMeta};
use crate::groove_pool::GroovePoolCommand;
use crate::group_bus::{GroupBusDissolvePolicy, GroupBusMember};
use crate::guitar_fretboard_model::GuitarTabStudioProjectState;
use crate::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, AutomationPointId, BusId, ClipId,
    ModulationRouteId, ModulatorId, NoteId, PatchNodeId, ProjectRevision, SendId, TrackId,
    TransactionId,
};
use crate::instrument_builder::InstrumentBuilderDocument;
use crate::midi_fx::MidiFxCommand;
use crate::midi_record::{MidiQuantizeGrid, MidiRecordMode, RecordedMidiNote, TrackRecordArm};
use crate::model::{BusKind, BusSend, BusTarget, GainDb, MidiClip, MidiNote, Pan, Track};
use crate::modular_patch_graph::ModularPatch;
use crate::multiband_saturator_model::SaturatorStudioState;
use crate::patch::{NonEmptyString, ParamKey, ParamValue, PatchGraph};
use crate::project_archive::ProjectArchiveMetadata;
use crate::sampler_mastering::SamplerMatrixSpec;
use crate::session_launcher::{ArrangementWritePlan, SessionCommand};
use crate::session_launcher_model::SessionMatrixModel;
use crate::sound_library_index::SoundLibraryState;
use crate::spatial_reverb_model::SpatialReverbProjectState;
use crate::step_sequencer::{StepPatternId, StepSequencerCommand};
use crate::tempo_map::{AudioStretchMode, StretchRatioMilli};
use crate::tempo_ops::{TempoWriteOp, TimeSignatureWriteOp};
use crate::timebase::{BpmMilli, Tick, TickDuration, TickRange, Timebase};
use crate::tonewheel_organ_model::OrganStudioState;
use crate::tuning_system::TuningSystemState;

use super::error::BusError;
use super::event::BusEvent;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Actor {
    Human,
    Agent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HistoryConfig {
    pub max_undo_depth: NonZeroUsize,
}

impl HistoryConfig {
    pub fn new(max_undo_depth: usize) -> Result<Self, BusError> {
        let max_undo_depth =
            NonZeroUsize::new(max_undo_depth).ok_or(BusError::ZeroHistoryCapacity)?;
        Ok(Self { max_undo_depth })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HistoryEntrySummary {
    pub revision: ProjectRevision,
    pub transaction_id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
}

#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    RenameProject {
        name: NonEmptyString,
    },
    SetProjectArchiveMetadata {
        metadata: Box<ProjectArchiveMetadata>,
    },
    SetModularPatch {
        patch: Option<Box<ModularPatch>>,
    },
    SetSpatialReverbState {
        state: Option<Box<SpatialReverbProjectState>>,
    },
    SetFmAdditiveState {
        state: Option<Box<FmAdditiveProjectState>>,
    },
    SetDjStemState {
        state: Option<Box<DjStemStudioState>>,
    },
    SetMultibandSaturatorState {
        state: Option<Box<SaturatorStudioState>>,
    },
    SetElectricPianoState {
        state: Option<Box<ElectricPianoStudioState>>,
    },
    SetTonewheelOrganState {
        state: Option<Box<OrganStudioState>>,
    },
    SetAnalogFilterbankState {
        state: Option<Box<AnalogFilterbankStudioState>>,
    },
    SetAcousticDrumStudioState {
        state: Option<Box<AcousticDrumStudioState>>,
    },
    SetControlSurfaceState {
        state: Option<Box<ControlSurfaceState>>,
    },
    SetBroadcastLoudnessConfig {
        config: Option<Box<BroadcastLoudnessConfig>>,
    },
    SetLiveSessionMatrixState {
        state: Option<Box<SessionMatrixModel>>,
    },
    SetGuitarTabStudioState {
        state: Option<Box<GuitarTabStudioProjectState>>,
    },
    SetControlRoomState {
        state: Option<Box<crate::control_room::MonitorControllerState>>,
    },
    SetSoundLibraryState {
        state: Option<Box<SoundLibraryState>>,
    },
    SetExpressionMapStudioState {
        state: Option<Box<ExpressionMapsStudioState>>,
    },
    SetFilmScoringStudioState {
        state: Option<Box<FilmScoringStudioState>>,
    },
    SetTuningSystemState {
        state: Option<Box<TuningSystemState>>,
    },
    SetSpatialStudioState {
        state: Option<Box<crate::spatial_bed_model::SpatialStudioProjectState>>,
    },
    SetInstrumentBuilderDocument {
        document: Option<Box<InstrumentBuilderDocument>>,
    },
    SetAdaptiveMusicStudioState {
        state: Option<Box<AdaptiveMusicDocument>>,
    },
    SetTimebase {
        timebase: Timebase,
    },
    SetLoopRegion {
        enabled: bool,
        range: Option<TickRange>,
    },
    AddTrack {
        track_id: TrackId,
        name: NonEmptyString,
        gain_db: GainDb,
        pan: Pan,
        patch: PatchGraph,
    },
    RemoveTrack {
        track_id: TrackId,
    },
    SetTrackParams {
        track_id: TrackId,
        name: Option<NonEmptyString>,
        mute: Option<bool>,
        solo: Option<bool>,
        gain_db: Option<GainDb>,
        pan: Option<Pan>,
    },
    SetTrackColor {
        track_id: TrackId,
        color_index: u8,
    },
    SetTrackOutput {
        track_id: TrackId,
        output_target: BusTarget,
    },
    UpsertTrackSend {
        track_id: TrackId,
        send: BusSend,
    },
    RemoveTrackSend {
        track_id: TrackId,
        send_id: SendId,
    },
    ReplaceTrackPatch {
        track_id: TrackId,
        patch: PatchGraph,
    },
    SetPatchNodeParam {
        track_id: TrackId,
        node_id: PatchNodeId,
        key: ParamKey,
        value: ParamValue,
    },
    SetPatchNodeBypass {
        track_id: TrackId,
        node_id: PatchNodeId,
        bypass: bool,
    },
    AddMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        name: NonEmptyString,
        start: Tick,
        duration: TickDuration,
    },
    RemoveMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    MoveMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        start: Tick,
        duration: TickDuration,
    },
    RenameMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        name: NonEmptyString,
    },
    SplitMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        split_tick: Tick,
        right_clip_id: ClipId,
        #[serde(default)]
        split_note_ids: BTreeMap<NoteId, NoteId>,
    },
    DuplicateMidiClip {
        track_id: TrackId,
        source_clip_id: ClipId,
        new_clip_id: ClipId,
        target_start: Tick,
        #[serde(default)]
        note_id_map: BTreeMap<NoteId, NoteId>,
    },
    AddMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        note: MidiNote,
    },
    RemoveMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        note_id: NoteId,
    },
    UpdateMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        note: MidiNote,
    },
    AddBus {
        bus_id: BusId,
        name: NonEmptyString,
        kind: BusKind,
        gain_db: GainDb,
        pan: Pan,
        #[serde(default)]
        output_target: BusTarget,
        fx_chain: PatchGraph,
    },
    RemoveBus {
        bus_id: BusId,
    },
    SetBusParams {
        bus_id: BusId,
        name: Option<NonEmptyString>,
        mute: Option<bool>,
        solo: Option<bool>,
        gain_db: Option<GainDb>,
        pan: Option<Pan>,
        output_target: Option<BusTarget>,
    },
    ReplaceBusFx {
        bus_id: BusId,
        fx_chain: PatchGraph,
    },
    SetBusFxParam {
        bus_id: BusId,
        node_id: PatchNodeId,
        key: ParamKey,
        value: ParamValue,
    },
    SetBusFxBypass {
        bus_id: BusId,
        node_id: PatchNodeId,
        bypass: bool,
    },
    ReplaceMasterFx {
        master_fx: Option<PatchGraph>,
    },
    SetMasterFxParam {
        node_id: PatchNodeId,
        key: ParamKey,
        value: ParamValue,
    },
    SetMasterFxBypass {
        node_id: PatchNodeId,
        bypass: bool,
    },
    UpsertAutomationLane {
        lane: AutomationLane,
    },
    RemoveAutomationLane {
        lane_id: AutomationLaneId,
    },
    UpsertAutomationPoint {
        lane_id: AutomationLaneId,
        point: AutomationPoint,
    },
    RemoveAutomationPoint {
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
    },
    UpsertModulator {
        modulator: Modulator,
    },
    RemoveModulator {
        modulator_id: ModulatorId,
    },
    UpsertModulationRoute {
        route: ModulationRoute,
    },
    RemoveModulationRoute {
        route_id: ModulationRouteId,
    },
    SetTrackRecordArm {
        track_id: TrackId,
        record_arm: TrackRecordArm,
    },
    CommitRecordedMidiTake {
        track_id: TrackId,
        mode: MidiRecordMode,
        quantize: MidiQuantizeGrid,
        take_range: TickRange,
        notes: Vec<RecordedMidiNote>,
        new_clip_id: ClipId,
        clip_name: NonEmptyString,
        allocated_note_ids: Vec<NoteId>,
    },
    RegisterAudioAsset {
        asset: AudioAssetRef,
    },
    RemoveAudioAsset {
        asset_id: AudioAssetId,
    },
    AddAudioClip {
        track_id: TrackId,
        clip: AudioClip,
    },
    UpdateAudioClip {
        track_id: TrackId,
        clip: AudioClip,
    },
    RemoveAudioClip {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
    ApplyTempoWriteOp {
        op: TempoWriteOp,
    },
    ApplyTempoWriteOps {
        ops: Vec<TempoWriteOp>,
    },
    ApplyTimeSignatureWriteOp {
        op: TimeSignatureWriteOp,
    },
    ApplyTimeSignatureWriteOps {
        ops: Vec<TimeSignatureWriteOp>,
    },
    SetAudioClipStretchMode {
        track_id: TrackId,
        clip_id: AudioClipId,
        stretch_mode: AudioStretchMode,
        #[serde(default)]
        stretch_ratio_milli: Option<StretchRatioMilli>,
        #[serde(default)]
        source_bpm_milli: Option<BpmMilli>,
    },
    FreezeTrack {
        track_id: TrackId,
        asset_meta: FreezeAssetMeta,
    },
    UnfreezeTrack {
        track_id: TrackId,
    },
    BounceTrackInPlace {
        options: BounceInPlaceOptions,
        rendered_clip: AudioClip,
        #[serde(default)]
        created_track: Option<Track>,
    },
    CreateGroupBus {
        bus_id: BusId,
        name: NonEmptyString,
        gain_db: GainDb,
        pan: Pan,
        #[serde(default)]
        output_target: BusTarget,
        #[serde(default)]
        collapsed: bool,
        #[serde(default)]
        color_index: u8,
        #[serde(default)]
        members: Vec<GroupBusMember>,
        fx_chain: PatchGraph,
    },
    DissolveGroupBus {
        bus_id: BusId,
        policy: GroupBusDissolvePolicy,
    },
    AssignGroupBusMembers {
        target_bus_id: BusId,
        members: Vec<GroupBusMember>,
    },
    DetachGroupBusMembers {
        members: Vec<GroupBusMember>,
        fallback_target: BusTarget,
    },
    SetGroupBusMix {
        bus_id: BusId,
        name: Option<NonEmptyString>,
        gain_db: Option<GainDb>,
        pan: Option<Pan>,
        collapsed: Option<bool>,
        color_index: Option<u8>,
        output_target: Option<BusTarget>,
    },
    SetGroupBusMuteSolo {
        bus_id: BusId,
        mute: Option<bool>,
        solo: Option<bool>,
        propagate_to_members: bool,
    },
    ApplySessionCommand {
        command: SessionCommand,
    },
    ApplyArrangerCommand {
        command: ArrangerCommand,
    },
    ApplyFolderVcaCommand {
        command: FolderVcaCommand,
    },
    ApplyCompingCommand {
        command: CompingCommand,
    },
    ApplyStepSequencerCommand {
        command: StepSequencerCommand,
    },
    ApplyMidiFxCommand {
        command: MidiFxCommand,
    },
    ApplyGroovePoolCommand {
        command: GroovePoolCommand,
    },
    ApplyAudioSlicingCommand {
        command: AudioSlicingCommand,
    },
    CommitSessionToArrangement {
        plan: ArrangementWritePlan,
    },
    FlattenCompToTrack {
        group_id: TakeLaneGroupId,
        cleanup_unused_takes: bool,
        bpm_milli: u32,
    },
    BakeStepPatternToMidiClip {
        pattern_id: StepPatternId,
        start_tick: Tick,
        target_bars: u32,
        seed: u64,
    },
    PrintMidiFxToClip {
        track_id: TrackId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        source_clip_id: Option<ClipId>,
        new_clip: MidiClip,
        #[serde(default)]
        bypass_rack_after_print: bool,
    },
    SliceAudioToDrumPad {
        source_track_id: TrackId,
        source_clip_id: AudioClipId,
        slice_plan: AudioSlicePlan,
        target_track_id: TrackId,
        sampler_matrix: SamplerMatrixSpec,
        midi_clip: MidiClip,
    },
    ModFxStudio {
        command: Box<crate::multitap_mod_fx_studio_bridge::ModFxStudioCommand>,
    },
    DrumTriggerStudio {
        command: Box<crate::drum_trigger_model::DrumTriggerCommand>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct ConflictEntityRef {
    pub entity_kind: String,
    pub entity_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RevisionConflict {
    pub expected_revision: ProjectRevision,
    pub actual_revision: ProjectRevision,
    pub latest_actor: Option<Actor>,
    pub latest_label: Option<String>,
    pub affected_entities: Vec<ConflictEntityRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Transaction {
    pub id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
    pub commands: Vec<Command>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommitOutcome {
    pub transaction_id: TransactionId,
    pub actor: Actor,
    pub label: NonEmptyString,
    pub revision: ProjectRevision,
    pub diff: ProjectDiff,
    #[serde(default)]
    pub events: Vec<BusEvent>,
}
