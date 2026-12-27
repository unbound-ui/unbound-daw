pub mod actions;
pub mod automation;
pub mod piano_roll;
pub mod timeline;

use thiserror::Error;
use unbound_app::prelude::DirtyFlags;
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
use unbound_daw_core::timebase::PPQ;
use unbound_ui::theme::Token;
use unbound_ui::widgets::Draw2dColor;

use crate::bridge::{SynthParamKey, TransportState};
use crate::views::layout::BottomDrawerTab;
use crate::views::shortcuts::TextInputFieldKind;

pub use actions::compile_workspace_action;
pub use automation::{
    AUTOMATION_LANE_INNER_PAD_PX, AUTOMATION_TENSION_SNAP_EPSILON, AutomationOverlayState,
    AutomationTargetPreset, TransientAutomationPointDrag, TransientAutomationTensionDrag,
    automation_target_label, automation_target_range, automation_target_track_id,
    automation_value_to_y, evaluate_automation_segment, format_automation_value,
    format_tension_label, y_to_automation_value,
};
pub use piano_roll::{
    DEFAULT_PIANO_SCROLL_TOP_PITCH, MarqueeSelection, NoteDragMode, NoteUpdateSpec,
    PianoRollViewState, TransientNoteDrag,
};
pub use timeline::{
    ClipDragMode, LoopBraceDragMode, TimelineViewState, TransientClipDrag, TransientLoopDrag,
    check_clip_overlap, compute_bar_ruler_step,
};

pub const TRACK_COLOR_COUNT: usize = 12;
pub const MAX_TRACK_COLOR_INDEX: u8 = 11;
pub const PAD_CYAN_COLOR_INDEX: u8 = 3;
pub const PAD_CYAN_DARK_RGBA: [u8; 4] = [56, 199, 214, 255];
pub const PAD_CYAN_DARK_TOP_RGBA: [u8; 4] = [115, 230, 240, 255];
pub const PAD_CYAN_LIGHT_RGBA: [u8; 4] = [15, 143, 163, 255];
pub const PAD_CYAN_LIGHT_TOP_RGBA: [u8; 4] = [41, 173, 194, 255];
pub const DEFAULT_PIXELS_PER_TICK: f32 = 0.06;
pub const MIN_PIXELS_PER_TICK: f32 = 0.01;
pub const MAX_PIXELS_PER_TICK: f32 = 0.5;
pub const DEFAULT_TRACK_HEIGHT_PX: f32 = 52.0;
pub const DEFAULT_PIANO_KEY_WIDTH_PX: f32 = 52.0;
pub const DEFAULT_PIANO_ROW_HEIGHT_PX: f32 = 14.0;
pub const DEFAULT_VELOCITY_LANE_HEIGHT_PX: f32 = 72.0;
pub const MAX_FRAME_PRIMITIVES_BUDGET: usize = 4096;

pub fn track_color_token(color_index: u8) -> Token {
    match usize::from(color_index) % TRACK_COLOR_COUNT {
        0 => Token::PRIMARY,
        1 => Token::SUCCESS,
        2 => Token::WARNING,
        3 => Token::ACCENT,
        4 => Token::ERROR,
        5 => Token::SECONDARY,
        6 => Token::PRIMARY_HOVER,
        7 => Token::SUCCESS_SOFT,
        8 => Token::WARNING_SOFT,
        9 => Token::ACCENT_SOFT,
        10 => Token::ERROR_SOFT,
        _ => Token::SECONDARY_SOFT,
    }
}

pub fn track_accent_bar_token(color_index: u8) -> Token {
    match usize::from(color_index) % TRACK_COLOR_COUNT {
        0 => Token::PRIMARY_HOVER,
        1 => Token::SUCCESS_SOFT,
        2 => Token::WARNING_SOFT,
        3 => Token::ACCENT_SOFT,
        4 => Token::ERROR_SOFT,
        5 => Token::SECONDARY_SOFT,
        6 => Token::PRIMARY,
        7 => Token::SUCCESS,
        8 => Token::WARNING,
        9 => Token::ACCENT,
        10 => Token::ERROR,
        _ => Token::SECONDARY,
    }
}

pub fn track_color_draw(color_index: u8, is_dark: bool) -> Draw2dColor {
    if usize::from(color_index) % TRACK_COLOR_COUNT == usize::from(PAD_CYAN_COLOR_INDEX) {
        if is_dark {
            Draw2dColor::Rgba(PAD_CYAN_DARK_RGBA)
        } else {
            Draw2dColor::Rgba(PAD_CYAN_LIGHT_RGBA)
        }
    } else {
        Draw2dColor::Token(track_color_token(color_index))
    }
}

pub fn track_accent_bar_draw(color_index: u8, is_dark: bool) -> Draw2dColor {
    if usize::from(color_index) % TRACK_COLOR_COUNT == usize::from(PAD_CYAN_COLOR_INDEX) {
        if is_dark {
            Draw2dColor::Rgba(PAD_CYAN_DARK_TOP_RGBA)
        } else {
            Draw2dColor::Rgba(PAD_CYAN_LIGHT_TOP_RGBA)
        }
    } else {
        Draw2dColor::Token(track_accent_bar_token(color_index))
    }
}

pub fn track_color_label(color_index: u8) -> &'static str {
    match usize::from(color_index) % TRACK_COLOR_COUNT {
        0 => "主色蓝",
        1 => "翠绿",
        2 => "琥珀",
        3 => "强调青",
        4 => "珊瑚红",
        5 => "次要紫",
        6 => "深钴蓝",
        7 => "柔绿",
        8 => "柔金",
        9 => "柔青",
        10 => "柔红",
        _ => "柔紫",
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum QuantizeGrid {
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    EighthTriplet,
    SixteenthTriplet,
}

impl QuantizeGrid {
    pub const ALL: [Self; 6] = [
        Self::Quarter,
        Self::Eighth,
        Self::Sixteenth,
        Self::ThirtySecond,
        Self::EighthTriplet,
        Self::SixteenthTriplet,
    ];

    pub const fn ticks(self) -> u64 {
        match self {
            Self::Quarter => PPQ,
            Self::Eighth => PPQ / 2,
            Self::Sixteenth => PPQ / 4,
            Self::ThirtySecond => PPQ / 8,
            Self::EighthTriplet => PPQ / 3,
            Self::SixteenthTriplet => PPQ / 6,
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Quarter => "1/4",
            Self::Eighth => "1/8",
            Self::Sixteenth => "1/16",
            Self::ThirtySecond => "1/32",
            Self::EighthTriplet => "1/8T",
            Self::SixteenthTriplet => "1/16T",
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Quarter => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
            Self::EighthTriplet => 4,
            Self::SixteenthTriplet => 5,
        }
    }

    pub const fn from_index(index: usize) -> Self {
        match index {
            0 => Self::Quarter,
            1 => Self::Eighth,
            2 => Self::Sixteenth,
            3 => Self::ThirtySecond,
            4 => Self::EighthTriplet,
            _ => Self::SixteenthTriplet,
        }
    }

    pub const fn quantize_tick(self, tick: u64) -> u64 {
        let step = self.ticks();
        let half = step / 2;
        tick.saturating_add(half) / step * step
    }

    pub const fn quantize_duration(self, duration: u64) -> u64 {
        let step = self.ticks();
        let snapped = self.quantize_tick(duration);
        if snapped < step { step } else { snapped }
    }
}

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum ViewModelError {
    #[error("音轨不存在")]
    TrackNotFound,
    #[error("片段不存在")]
    ClipNotFound,
    #[error("音频片段不存在")]
    AudioClipNotFound,
    #[error("音频素材不存在")]
    AudioAssetNotFound,
    #[error("音频片段参数无效")]
    InvalidAudioClipParam,
    #[error("音符不存在")]
    NoteNotFound,
    #[error("名称不能为空")]
    EmptyName,
    #[error("区间参数无效")]
    InvalidRange,
    #[error("片段区间与同轨其他片段重叠")]
    ClipOverlap,
    #[error("音符参数无效")]
    InvalidNoteParam,
    #[error("轨道参数无效")]
    InvalidTrackParam,
    #[error("效果节点不存在")]
    NodeNotFound,
    #[error("发送通道不存在")]
    SendNotFound,
    #[error("自动化轨不存在")]
    AutomationLaneNotFound,
    #[error("自动化关键帧不存在")]
    AutomationPointNotFound,
    #[error("自动化参数值无效")]
    InvalidAutomationValue,
    #[error("标识分配溢出")]
    IdOverflow,
}

#[derive(Debug, Clone, Default)]
pub struct FrameInvalidationTracker {
    last_playhead_tick: u64,
    last_was_active: bool,
    layout_generation: u64,
}

impl FrameInvalidationTracker {
    pub fn evaluate_tick(
        &mut self,
        transport: TransportState,
        playhead_tick: u64,
        meters_active: bool,
    ) -> DirtyFlags {
        let is_playing = transport == TransportState::Playing;
        let playhead_moved = playhead_tick != self.last_playhead_tick;
        let is_active = is_playing || meters_active || playhead_moved;
        let needs_paint = is_active || self.last_was_active;

        self.last_playhead_tick = playhead_tick;
        self.last_was_active = is_active;

        if needs_paint {
            DirtyFlags::PAINT
        } else {
            DirtyFlags::NONE
        }
    }

    pub fn notify_layout_change(&mut self) -> DirtyFlags {
        self.layout_generation = self.layout_generation.saturating_add(1);
        DirtyFlags::PAINT | DirtyFlags::LAYOUT
    }

    pub fn layout_generation(&self) -> u64 {
        self.layout_generation
    }
}

pub(crate) fn apply_signed_delta(base: u64, delta: i64) -> u64 {
    if delta < 0 {
        base.saturating_sub(delta.unsigned_abs())
    } else {
        base.saturating_add(delta as u64)
    }
}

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
}
