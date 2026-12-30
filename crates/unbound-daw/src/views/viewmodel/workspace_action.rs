use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::audio_to_patch::AudioToPatchPreviewMode;
use unbound_daw_core::automation::{AutomationCurve, AutomationTarget};
use unbound_daw_core::autosave::RecoveryAction;
use unbound_daw_core::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, AutomationPointId, ClipId, NoteId, PatchNodeId,
    SendId, TrackId,
};
use unbound_daw_core::midi_record::{
    MidiInputDeviceSelection, MidiQuantizeGrid, MidiRecordMode, RecordedMidiNote,
};
use unbound_daw_core::preview::PreviewSlot;

use crate::bridge::SynthParamKey;
use crate::views::freeze_panel::FreezePanelAction;
use crate::views::layout::BottomDrawerTab;
use crate::views::shortcuts::TextInputFieldKind;
use crate::views::viewmodel::{NoteUpdateSpec, QuantizeGrid};

#[derive(Debug, Clone, PartialEq)]
pub enum WorkspaceAction {
    AddTrack {
        name: String,
        color_index: u8,
    },
    RemoveTrack {
        track_id: TrackId,
    },
    SelectTrack {
        track_id: TrackId,
    },
    SetTrackColor {
        track_id: TrackId,
        color_index: u8,
    },
    SetTrackGainDb {
        track_id: TrackId,
        gain_db: f64,
    },
    SetTrackPan {
        track_id: TrackId,
        pan: f64,
    },
    ToggleTrackMute {
        track_id: TrackId,
    },
    ToggleTrackSolo {
        track_id: TrackId,
    },
    ToggleTrackRecordArm {
        track_id: TrackId,
    },
    SetTrackRecordInputDevice {
        track_id: TrackId,
        device: MidiInputDeviceSelection,
    },
    ToggleMidiRecord,
    SetMidiRecordMode(MidiRecordMode),
    CycleMidiInputPort,
    CommitRecordedMidiTake {
        track_id: TrackId,
        mode: MidiRecordMode,
        quantize: MidiQuantizeGrid,
        start_tick: u64,
        end_tick: u64,
        clip_name: String,
        notes: Vec<RecordedMidiNote>,
    },
    RegisterAudioAsset {
        asset: AudioAssetRef,
    },
    AddAudioClip {
        track_id: TrackId,
        asset_id: AudioAssetId,
        name: String,
        start_tick: u64,
        duration_ticks: u64,
        source_offset_frames: u64,
        gain_db: f64,
        fade_in_ticks: u64,
        fade_out_ticks: u64,
        fade_curve: AudioFadeCurve,
    },
    UpdateAudioClip {
        track_id: TrackId,
        clip: AudioClip,
    },
    RemoveAudioClip {
        track_id: TrackId,
        clip_id: AudioClipId,
    },
    SetTrackSendGainDb {
        track_id: TrackId,
        send_id: SendId,
        gain_db: f64,
    },
    ToggleTrackSendEnabled {
        track_id: TrackId,
        send_id: SendId,
    },
    ToggleFxNodeBypass {
        track_id: TrackId,
        node_id: PatchNodeId,
    },
    InspectFxNode {
        track_id: TrackId,
        node_id: PatchNodeId,
    },
    SeekTick(u64),
    SetLoopRegion {
        enabled: bool,
        start_tick: Option<u64>,
        end_tick: Option<u64>,
    },
    SelectClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    AddMidiClip {
        track_id: TrackId,
        name: String,
        start_tick: u64,
        duration_ticks: u64,
    },
    MoveMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        start_tick: u64,
        duration_ticks: u64,
    },
    RenameMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        name: String,
    },
    SplitMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
        split_tick: u64,
    },
    DuplicateMidiClip {
        track_id: TrackId,
        source_clip_id: ClipId,
        target_start_tick: u64,
    },
    RemoveMidiClip {
        track_id: TrackId,
        clip_id: ClipId,
    },
    AddMidiNote {
        track_id: TrackId,
        clip_id: ClipId,
        start_offset: u64,
        duration: u64,
        pitch: u8,
        velocity: u8,
    },
    BatchUpdateMidiNotes {
        track_id: TrackId,
        clip_id: ClipId,
        updates: Vec<NoteUpdateSpec>,
    },
    RemoveMidiNotes {
        track_id: TrackId,
        clip_id: ClipId,
        note_ids: Vec<NoteId>,
    },
    LiveNoteOn {
        track_id: TrackId,
        pitch: u8,
        velocity: u8,
    },
    LiveNoteOff {
        track_id: TrackId,
        pitch: u8,
    },
    SetSynthParamFine {
        key: SynthParamKey,
        value: f32,
    },
    ResetSynthParam {
        key: SynthParamKey,
    },
    SetBottomDrawerTab(BottomDrawerTab),
    SelectSoundMatchTab,
    SelectAutoMixTab,
    SelectStemTelemetryTab,
    SelectMidiExprTab,
    SelectTimelineElasticTab,
    SelectSamplerMatrixTab,
    SelectMasteringRackTab,
    SelectTapeConsoleStudioTab,
    SelectGranularMorphStudioTab,
    SelectSpectralDynamicsStudioTab,
    SelectPhysicalModelStudioTab,
    SelectModFxStudioTab,
    SelectFmAdditiveStudioTab,
    SelectVocalPitchHarmonyStudioTab,
    SelectDrumTriggerStudioTab,
    SelectDjStemStudioTab,
    SelectMultibandSaturatorStudioTab,
    SelectVocoderStudioTab,
    SelectElectricPianoStudioTab,
    SelectTonewheelOrganStudioTab,
    SelectAnalogFilterbankStudioTab,
    SelectAcousticDrumStudioTab,
    SelectControlSurfaceStudioTab,
    SelectBroadcastLoudnessStudioTab,
    SelectSessionStudioTab,
    SelectGuitarTabStudioTab,
    SelectControlRoomStudioTab,
    SelectSoundLibraryStudioTab,
    SelectExpressionMapStudioTab,
    SelectFilmScoringStudioTab,
    SelectHarmonyWorkbenchTab,
    TriggerHarmonyPadAudition {
        pad_index: u8,
        velocity_u7: u8,
        track_index: usize,
    },
    ConvertAudioClipToMidi {
        track_id: unbound_daw_core::id::TrackId,
        audio_clip_id: unbound_daw_core::id::AudioClipId,
        mode: unbound_daw_dsp::audio_to_midi::AudioToMidiMode,
    },
    AnalyzeAudioClipHarmony {
        track_id: unbound_daw_core::id::TrackId,
        audio_clip_id: unbound_daw_core::id::AudioClipId,
    },
    SelectPresetLibraryTab,
    SelectPerfExportHudTab,
    SelectModularStudioTab,
    SelectPolyrhythmStudioTab,
    ModularPatchbayIntent(crate::views::modular_patchbay_canvas_ui::ModularPatchbayIntent),
    ModularMacroBrowserAction(crate::views::modular_macro_browser_ui::ModularMacroBrowserAction),
    ModularCommitPatch,
    SelectSpatialReverbStudioTab,
    SpatialReverbSelectEngineTab(crate::views::spatial_reverb_studio_view::SpatialReverbEngineTab),
    SpatialReverbFloorplanIntent(
        crate::views::acoustic_room_floorplan_ui::AcousticRoomFloorplanIntent,
    ),
    SpatialReverbConsoleAction(crate::views::reverb_decay_console_ui::ReverbDecayConsoleAction),
    SpatialReverbConvCanvasEvent(crate::views::ir_envelope_waterfall_ui::IrCanvasEvent),
    SpatialReverbConvRoomEvent(crate::views::reverb_room_designer_ui::RoomDesignerEvent),
    SpatialReverbCommitState,
    SelectM6DrawerTab(crate::views::groove_pool::M6DrawerTab),
    ToggleWorkspaceViewMode,
    LoadM3Preset(String),
    FreezePanel(FreezePanelAction),
    ToggleBottomDrawer,
    SetBottomDrawerHeight(f32),
    ToggleRightInspector,
    SetTimelineQuantize(QuantizeGrid),
    SetPianoRollQuantize(QuantizeGrid),
    OpenCollabDiff,
    ToggleCollabAbPreview,
    RollbackLastCollab,
    ToggleDiffGhostOverlay,
    ToggleAutomationOverlay,
    SelectAutomationLane {
        lane_id: Option<AutomationLaneId>,
    },
    EnsureTrackAutomationLane {
        track_id: TrackId,
        target: AutomationTarget,
    },
    RemoveAutomationLane {
        lane_id: AutomationLaneId,
    },
    UpsertAutomationPoint {
        lane_id: AutomationLaneId,
        point_id: Option<AutomationPointId>,
        tick: u64,
        value: f64,
        curve: AutomationCurve,
    },
    RemoveAutomationPoint {
        lane_id: AutomationLaneId,
        point_id: AutomationPointId,
    },
    ImportReferenceAudio,
    StartAudioToPatch {
        track_id: TrackId,
    },
    StopAudioToPatch,
    SelectAudioToPatchCandidate {
        candidate_index: usize,
    },
    SetAudioToPatchPreviewMode(AudioToPatchPreviewMode),
    ApplyAudioToPatchCandidate {
        candidate_index: usize,
    },
    RollbackAudioToPatch,
    StartAutoMix,
    SetAutoMixPreviewSlot {
        slot: PreviewSlot,
        candidate_index: Option<usize>,
    },
    ApplyAutoMixCandidate {
        candidate_index: Option<usize>,
    },
    RollbackAutoMix,
    TriggerRecoveryAction(RecoveryAction),
    RequestOpenProject,
    RequestSaveProject,
    CycleAudioInputDevice,
    SetTextInputFocus {
        widget_key: Option<u64>,
        kind: Option<TextInputFieldKind>,
    },
    OpenHardwarePrefs,
    OpenProjectArchive,
    OpenAssetRelocator,
    OpenStreamingDelivery,
    OpenCollabProposalReview,
    CloseM8Overlays,
}
