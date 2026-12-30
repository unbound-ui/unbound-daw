use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::session_launch_inspector_ui::copy::{
    COPY_CLIP_NAME_DEFAULT, COPY_SETLIST_NOTE_0, COPY_SETLIST_NOTE_1, COPY_SETLIST_NOTE_2,
    COPY_SETLIST_NOTE_3, COPY_SETLIST_NOTE_4, COPY_SETLIST_NOTE_5, COPY_SETLIST_TITLE_0,
    COPY_SETLIST_TITLE_1, COPY_SETLIST_TITLE_2, COPY_SETLIST_TITLE_3, COPY_SETLIST_TITLE_4,
    COPY_SETLIST_TITLE_5, COPY_SNAPSHOT_NAME_0, COPY_SNAPSHOT_NAME_1, COPY_SNAPSHOT_NAME_2,
    COPY_SNAPSHOT_NAME_3, COPY_STATUS_BAKED, COPY_STATUS_FOLLOW_UPDATED,
    COPY_STATUS_LEGATO_DISABLED, COPY_STATUS_LEGATO_ENABLED, COPY_STATUS_MODE_UPDATED,
    COPY_STATUS_PHASE_LOCK_TOGGLED, COPY_STATUS_QUANTIZE_UPDATED, COPY_STATUS_READY,
    COPY_STATUS_REC_STARTED, COPY_STATUS_REC_STOPPED, COPY_STATUS_ROLLED_BACK,
    COPY_STATUS_SETLIST_SWITCHED, COPY_STATUS_SNAPSHOT_RECALLED, COPY_STATUS_SNAPSHOT_SAVED,
    COPY_STATUS_TAP_UPDATED, COPY_TRACK_NAME_DEFAULT,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const GLOBAL_BAR_MAX_PRIMITIVES: usize = 180;
pub const LAUNCH_INSPECTOR_MAX_PRIMITIVES: usize = 360;
pub const SETLIST_SNAPSHOT_MAX_PRIMITIVES: usize = 320;
pub const ARRANGEMENT_BAR_MAX_PRIMITIVES: usize = 140;
pub const SESSION_LAUNCH_INSPECTOR_MAX_PRIMITIVES: usize = 1000;
pub const SESSION_CLIP_MATRIX_BUDGET_PRIMITIVES: usize = 1350;
pub const SESSION_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2350;
pub const MAX_SETLIST_ENTRIES: usize = 6;
pub const MAX_SNAPSHOT_SLOTS: usize = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LaunchQuantizeOption {
    Global,
    None,
    Sixteenth,
    Eighth,
    Quarter,
    Half,
    Bar1,
    Bar2,
    Bar4,
    Bar8,
}

impl LaunchQuantizeOption {
    pub const ALL: [Self; 10] = [
        Self::Global,
        Self::None,
        Self::Sixteenth,
        Self::Eighth,
        Self::Quarter,
        Self::Half,
        Self::Bar1,
        Self::Bar2,
        Self::Bar4,
        Self::Bar8,
    ];

    pub const GLOBAL_CHOICES: [Self; 9] = [
        Self::None,
        Self::Sixteenth,
        Self::Eighth,
        Self::Quarter,
        Self::Half,
        Self::Bar1,
        Self::Bar2,
        Self::Bar4,
        Self::Bar8,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClipLaunchModeOption {
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

impl ClipLaunchModeOption {
    pub const ALL: [Self; 4] = [Self::Trigger, Self::Gate, Self::Toggle, Self::Repeat];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum FollowActionKind {
    None,
    Stop,
    PlayAgain,
    Previous,
    Next,
    First,
    Last,
    Any,
    Other,
    JumpScene,
}

impl FollowActionKind {
    pub const ALL: [Self; 10] = [
        Self::None,
        Self::Stop,
        Self::PlayAgain,
        Self::Previous,
        Self::Next,
        Self::First,
        Self::Last,
        Self::Any,
        Self::Other,
        Self::JumpScene,
    ];

    #[must_use]
    pub const fn next_cycled(self) -> Self {
        match self {
            Self::None => Self::Stop,
            Self::Stop => Self::PlayAgain,
            Self::PlayAgain => Self::Previous,
            Self::Previous => Self::Next,
            Self::Next => Self::First,
            Self::First => Self::Last,
            Self::Last => Self::Any,
            Self::Any => Self::Other,
            Self::Other => Self::JumpScene,
            Self::JumpScene => Self::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClipPlaybackStatus {
    Stopped,
    Queued,
    Playing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseLockStatus {
    Unlocked,
    Tracking,
    Locked,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FollowActionConfig {
    pub enabled: bool,
    pub after_bars: u8,
    pub after_beats: u8,
    pub action_a: FollowActionKind,
    pub action_b: FollowActionKind,
    pub target_scene_a: u8,
    pub target_scene_b: u8,
    pub chance_a_pct: u8,
    pub chance_b_pct: u8,
}

impl FollowActionConfig {
    #[must_use]
    pub const fn normalized(mut self) -> Self {
        let a = if self.chance_a_pct > 100 {
            100
        } else {
            self.chance_a_pct
        };
        self.chance_a_pct = a;
        self.chance_b_pct = 100 - a;
        if self.after_bars == 0 && self.after_beats == 0 {
            self.after_bars = 1;
        }
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectedClipInspectorVm {
    pub track_index: u8,
    pub scene_index: u8,
    pub track_name: String,
    pub clip_name: String,
    pub loop_bars: u8,
    pub playback_status: ClipPlaybackStatus,
    pub quantize_override: LaunchQuantizeOption,
    pub launch_mode: ClipLaunchModeOption,
    pub legato_enabled: bool,
    pub follow_action: FollowActionConfig,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TapTempoStatusVm {
    pub global_quantize: LaunchQuantizeOption,
    pub bpm: f32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub tap_count: u8,
    pub phase_lock: PhaseLockStatus,
    pub phase_confidence_pct: u8,
    pub phase_error_beats: f32,
    pub beat_pulse_active: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetlistEntryVm {
    pub index: usize,
    pub title: String,
    pub scene_start: u8,
    pub scene_end: u8,
    pub target_bpm: f32,
    pub time_sig_num: u8,
    pub time_sig_den: u8,
    pub cue_note: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PerformanceSnapshotSlotVm {
    pub slot_index: usize,
    pub label: String,
    pub occupied: bool,
    pub active_clips_count: u8,
    pub saved_bpm: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArrangementRecorderVm {
    pub recording_active: bool,
    pub captured_segments: u32,
    pub captured_bars: u32,
    pub has_baked_result: bool,
    pub last_baked_segments: u32,
    pub can_rollback: bool,
    pub bake_count: u32,
    pub rollback_count: u32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionLaunchInspectorState {
    pub theme_id: DawThemeId,
    pub global_bar: TapTempoStatusVm,
    pub selected_clip: SelectedClipInspectorVm,
    pub setlist: Vec<SetlistEntryVm>,
    pub active_setlist_index: usize,
    pub snapshots: Vec<PerformanceSnapshotSlotVm>,
    pub active_snapshot_slot: usize,
    pub recorder: ArrangementRecorderVm,
    pub status_summary_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SessionLaunchInspectorAction {
    SetGlobalQuantize(LaunchQuantizeOption),
    TriggerTapTempo { interval_ms: f32 },
    ToggleBeatPhaseLock,
    SetClipQuantizeOverride(LaunchQuantizeOption),
    SetClipLaunchMode(ClipLaunchModeOption),
    ToggleClipLegato,
    ToggleFollowActionEnabled,
    StepFollowActionBars(i8),
    StepFollowActionBeats(i8),
    SetFollowActionA(FollowActionKind),
    SetFollowActionB(FollowActionKind),
    CycleFollowActionA,
    CycleFollowActionB,
    SetFollowActionChanceA(u8),
    SelectSetlistEntry(usize),
    StepSetlistEntry(i8),
    SelectSnapshotSlot(usize),
    SavePerformanceSnapshot(usize),
    RecallPerformanceSnapshot(usize),
    ToggleArrangementRecording,
    RecordCapturedSegment { bars: u32 },
    BakeSessionToArrangement,
    RollbackArrangementBake,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionLaunchInspectorLayoutMetrics {
    pub root_rect: Draw2dRect,
    pub global_bar_rect: Draw2dRect,
    pub inspector_rect: Draw2dRect,
    pub setlist_rect: Draw2dRect,
    pub arrangement_bar_rect: Draw2dRect,
}

impl SessionLaunchInspectorLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Draw2dRect) -> Self {
        let pad = 12.0;
        let gap = 10.0;
        let inner_x = rect.origin.x + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(600.0);
        let global_h = 88.0;
        let arrangement_h = 74.0;
        let body_y = rect.origin.y + pad + global_h + gap;
        let body_h = (rect.size.y - pad * 2.0 - global_h - arrangement_h - gap * 2.0).max(260.0);
        let left_w = ((inner_w - gap) * 0.54).round();
        let right_w = (inner_w - gap - left_w).max(260.0);
        let arr_y = body_y + body_h + gap;

        Self {
            root_rect: rect,
            global_bar_rect: Rect::new(inner_x, rect.origin.y + pad, inner_w, global_h),
            inspector_rect: Rect::new(inner_x, body_y, left_w, body_h),
            setlist_rect: Rect::new(inner_x + left_w + gap, body_y, right_w, body_h),
            arrangement_bar_rect: Rect::new(inner_x, arr_y, inner_w, arrangement_h),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionLaunchInspectorRenderStats {
    pub global_bar_primitives: usize,
    pub inspector_primitives: usize,
    pub setlist_primitives: usize,
    pub arrangement_bar_primitives: usize,
    pub total_primitives: usize,
}

impl SessionLaunchInspectorState {
    #[must_use]
    pub fn demo_full_load(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            global_bar: TapTempoStatusVm {
                global_quantize: LaunchQuantizeOption::Bar1,
                bpm: 124.0,
                time_sig_num: 4,
                time_sig_den: 4,
                tap_count: 4,
                phase_lock: PhaseLockStatus::Locked,
                phase_confidence_pct: 96,
                phase_error_beats: 0.02,
                beat_pulse_active: true,
            },
            selected_clip: SelectedClipInspectorVm {
                track_index: 2,
                scene_index: 1,
                track_name: COPY_TRACK_NAME_DEFAULT.to_string(),
                clip_name: COPY_CLIP_NAME_DEFAULT.to_string(),
                loop_bars: 4,
                playback_status: ClipPlaybackStatus::Playing,
                quantize_override: LaunchQuantizeOption::Bar1,
                launch_mode: ClipLaunchModeOption::Trigger,
                legato_enabled: true,
                follow_action: FollowActionConfig {
                    enabled: true,
                    after_bars: 4,
                    after_beats: 0,
                    action_a: FollowActionKind::Next,
                    action_b: FollowActionKind::JumpScene,
                    target_scene_a: 3,
                    target_scene_b: 5,
                    chance_a_pct: 70,
                    chance_b_pct: 30,
                },
            },
            setlist: vec![
                SetlistEntryVm {
                    index: 0,
                    title: COPY_SETLIST_TITLE_0.to_string(),
                    scene_start: 1,
                    scene_end: 4,
                    target_bpm: 124.0,
                    time_sig_num: 4,
                    time_sig_den: 4,
                    cue_note: COPY_SETLIST_NOTE_0.to_string(),
                },
                SetlistEntryVm {
                    index: 1,
                    title: COPY_SETLIST_TITLE_1.to_string(),
                    scene_start: 5,
                    scene_end: 8,
                    target_bpm: 128.0,
                    time_sig_num: 4,
                    time_sig_den: 4,
                    cue_note: COPY_SETLIST_NOTE_1.to_string(),
                },
                SetlistEntryVm {
                    index: 2,
                    title: COPY_SETLIST_TITLE_2.to_string(),
                    scene_start: 9,
                    scene_end: 12,
                    target_bpm: 118.0,
                    time_sig_num: 3,
                    time_sig_den: 4,
                    cue_note: COPY_SETLIST_NOTE_2.to_string(),
                },
                SetlistEntryVm {
                    index: 3,
                    title: COPY_SETLIST_TITLE_3.to_string(),
                    scene_start: 13,
                    scene_end: 16,
                    target_bpm: 132.0,
                    time_sig_num: 4,
                    time_sig_den: 4,
                    cue_note: COPY_SETLIST_NOTE_3.to_string(),
                },
                SetlistEntryVm {
                    index: 4,
                    title: COPY_SETLIST_TITLE_4.to_string(),
                    scene_start: 17,
                    scene_end: 20,
                    target_bpm: 110.0,
                    time_sig_num: 6,
                    time_sig_den: 8,
                    cue_note: COPY_SETLIST_NOTE_4.to_string(),
                },
                SetlistEntryVm {
                    index: 5,
                    title: COPY_SETLIST_TITLE_5.to_string(),
                    scene_start: 21,
                    scene_end: 24,
                    target_bpm: 126.0,
                    time_sig_num: 4,
                    time_sig_den: 4,
                    cue_note: COPY_SETLIST_NOTE_5.to_string(),
                },
            ],
            active_setlist_index: 0,
            snapshots: vec![
                PerformanceSnapshotSlotVm {
                    slot_index: 0,
                    label: COPY_SNAPSHOT_NAME_0.to_string(),
                    occupied: true,
                    active_clips_count: 6,
                    saved_bpm: 124.0,
                },
                PerformanceSnapshotSlotVm {
                    slot_index: 1,
                    label: COPY_SNAPSHOT_NAME_1.to_string(),
                    occupied: true,
                    active_clips_count: 8,
                    saved_bpm: 128.0,
                },
                PerformanceSnapshotSlotVm {
                    slot_index: 2,
                    label: COPY_SNAPSHOT_NAME_2.to_string(),
                    occupied: true,
                    active_clips_count: 4,
                    saved_bpm: 118.0,
                },
                PerformanceSnapshotSlotVm {
                    slot_index: 3,
                    label: COPY_SNAPSHOT_NAME_3.to_string(),
                    occupied: false,
                    active_clips_count: 0,
                    saved_bpm: 124.0,
                },
            ],
            active_snapshot_slot: 0,
            recorder: ArrangementRecorderVm {
                recording_active: true,
                captured_segments: 18,
                captured_bars: 32,
                has_baked_result: true,
                last_baked_segments: 14,
                can_rollback: true,
                bake_count: 1,
                rollback_count: 0,
            },
            status_summary_zh: COPY_STATUS_READY.to_string(),
        }
    }

    #[must_use]
    pub fn demo_recording_baked(theme_id: DawThemeId) -> Self {
        let mut state = Self::demo_full_load(theme_id);
        state.active_setlist_index = 1;
        state.active_snapshot_slot = 1;
        state.global_bar.bpm = 128.0;
        state.global_bar.global_quantize = LaunchQuantizeOption::Bar2;
        state.global_bar.phase_lock = PhaseLockStatus::Tracking;
        state.global_bar.phase_confidence_pct = 84;
        state.global_bar.phase_error_beats = -0.06;
        state.selected_clip.launch_mode = ClipLaunchModeOption::Toggle;
        state.selected_clip.quantize_override = LaunchQuantizeOption::Quarter;
        state.selected_clip.follow_action.chance_a_pct = 55;
        state.selected_clip.follow_action.chance_b_pct = 45;
        state.recorder.recording_active = false;
        state.recorder.captured_segments = 24;
        state.recorder.captured_bars = 48;
        state.recorder.last_baked_segments = 24;
        state.status_summary_zh = COPY_STATUS_BAKED.to_string();
        state
    }
}

fn sanitize_bpm(bpm: f32) -> f32 {
    if bpm.is_finite() {
        bpm.clamp(20.0, 300.0)
    } else {
        120.0
    }
}

pub fn apply_session_launch_inspector_action(
    state: &mut SessionLaunchInspectorState,
    action: &SessionLaunchInspectorAction,
) {
    match action {
        SessionLaunchInspectorAction::SetGlobalQuantize(grid) => {
            if *grid != LaunchQuantizeOption::Global {
                state.global_bar.global_quantize = *grid;
                state.status_summary_zh = COPY_STATUS_QUANTIZE_UPDATED.to_string();
            }
        }
        SessionLaunchInspectorAction::TriggerTapTempo { interval_ms } => {
            if interval_ms.is_finite() && (200.0..=3000.0).contains(interval_ms) {
                let target_bpm = sanitize_bpm(60_000.0 / *interval_ms);
                state.global_bar.bpm =
                    sanitize_bpm(state.global_bar.bpm * 0.35 + target_bpm * 0.65);
                state.global_bar.tap_count = state.global_bar.tap_count.saturating_add(1).min(8);
                state.global_bar.beat_pulse_active = !state.global_bar.beat_pulse_active;
                if state.global_bar.tap_count >= 3 {
                    state.global_bar.phase_lock = PhaseLockStatus::Locked;
                    state.global_bar.phase_confidence_pct = 96;
                    state.global_bar.phase_error_beats = 0.01;
                } else {
                    state.global_bar.phase_lock = PhaseLockStatus::Tracking;
                    state.global_bar.phase_confidence_pct = 72;
                    state.global_bar.phase_error_beats = 0.05;
                }
                state.status_summary_zh = COPY_STATUS_TAP_UPDATED.to_string();
            }
        }
        SessionLaunchInspectorAction::ToggleBeatPhaseLock => {
            state.global_bar.phase_lock = match state.global_bar.phase_lock {
                PhaseLockStatus::Locked => PhaseLockStatus::Unlocked,
                PhaseLockStatus::Unlocked | PhaseLockStatus::Tracking => PhaseLockStatus::Locked,
            };
            state.status_summary_zh = COPY_STATUS_PHASE_LOCK_TOGGLED.to_string();
        }
        SessionLaunchInspectorAction::SetClipQuantizeOverride(grid) => {
            state.selected_clip.quantize_override = *grid;
            state.status_summary_zh = COPY_STATUS_QUANTIZE_UPDATED.to_string();
        }
        SessionLaunchInspectorAction::SetClipLaunchMode(mode) => {
            state.selected_clip.launch_mode = *mode;
            state.status_summary_zh = COPY_STATUS_MODE_UPDATED.to_string();
        }
        SessionLaunchInspectorAction::ToggleClipLegato => {
            state.selected_clip.legato_enabled = !state.selected_clip.legato_enabled;
            state.status_summary_zh = if state.selected_clip.legato_enabled {
                COPY_STATUS_LEGATO_ENABLED.to_string()
            } else {
                COPY_STATUS_LEGATO_DISABLED.to_string()
            };
        }
        SessionLaunchInspectorAction::ToggleFollowActionEnabled => {
            state.selected_clip.follow_action.enabled = !state.selected_clip.follow_action.enabled;
            state.status_summary_zh = COPY_STATUS_FOLLOW_UPDATED.to_string();
        }
        SessionLaunchInspectorAction::StepFollowActionBars(delta) => {
            let next = (i16::from(state.selected_clip.follow_action.after_bars) + i16::from(*delta))
                .clamp(0, 64) as u8;
            state.selected_clip.follow_action.after_bars = next;
            state.selected_clip.follow_action = state.selected_clip.follow_action.normalized();
            state.status_summary_zh = COPY_STATUS_FOLLOW_UPDATED.to_string();
        }
        SessionLaunchInspectorAction::StepFollowActionBeats(delta) => {
            let next = (i16::from(state.selected_clip.follow_action.after_beats)
                + i16::from(*delta))
            .clamp(0, 15) as u8;
            state.selected_clip.follow_action.after_beats = next;
            state.selected_clip.follow_action = state.selected_clip.follow_action.normalized();
            state.status_summary_zh = COPY_STATUS_FOLLOW_UPDATED.to_string();
        }
        SessionLaunchInspectorAction::SetFollowActionA(kind) => {
            state.selected_clip.follow_action.action_a = *kind;
            state.status_summary_zh = COPY_STATUS_FOLLOW_UPDATED.to_string();
        }
        SessionLaunchInspectorAction::SetFollowActionB(kind) => {
            state.selected_clip.follow_action.action_b = *kind;
            state.status_summary_zh = COPY_STATUS_FOLLOW_UPDATED.to_string();
        }
        SessionLaunchInspectorAction::CycleFollowActionA => {
            state.selected_clip.follow_action.action_a =
                state.selected_clip.follow_action.action_a.next_cycled();
            state.status_summary_zh = COPY_STATUS_FOLLOW_UPDATED.to_string();
        }
        SessionLaunchInspectorAction::CycleFollowActionB => {
            state.selected_clip.follow_action.action_b =
                state.selected_clip.follow_action.action_b.next_cycled();
            state.status_summary_zh = COPY_STATUS_FOLLOW_UPDATED.to_string();
        }
        SessionLaunchInspectorAction::SetFollowActionChanceA(pct) => {
            state.selected_clip.follow_action.chance_a_pct = (*pct).min(100);
            state.selected_clip.follow_action = state.selected_clip.follow_action.normalized();
            state.status_summary_zh = COPY_STATUS_FOLLOW_UPDATED.to_string();
        }
        SessionLaunchInspectorAction::SelectSetlistEntry(idx) => {
            if let Some(entry) = state.setlist.get(*idx) {
                state.active_setlist_index = *idx;
                state.global_bar.bpm = sanitize_bpm(entry.target_bpm);
                state.global_bar.time_sig_num = entry.time_sig_num;
                state.global_bar.time_sig_den = entry.time_sig_den;
                state.status_summary_zh = COPY_STATUS_SETLIST_SWITCHED.to_string();
            }
        }
        SessionLaunchInspectorAction::StepSetlistEntry(delta) => {
            if !state.setlist.is_empty() {
                let len = state.setlist.len() as isize;
                let next = (state.active_setlist_index as isize + *delta as isize).clamp(0, len - 1)
                    as usize;
                apply_session_launch_inspector_action(
                    state,
                    &SessionLaunchInspectorAction::SelectSetlistEntry(next),
                );
            }
        }
        SessionLaunchInspectorAction::SelectSnapshotSlot(slot_idx) => {
            if *slot_idx < state.snapshots.len() {
                state.active_snapshot_slot = *slot_idx;
            }
        }
        SessionLaunchInspectorAction::SavePerformanceSnapshot(slot_idx) => {
            if let Some(slot) = state.snapshots.get_mut(*slot_idx) {
                slot.occupied = true;
                slot.saved_bpm = sanitize_bpm(state.global_bar.bpm);
                slot.active_clips_count = slot.active_clips_count.max(4);
                state.active_snapshot_slot = *slot_idx;
                state.status_summary_zh = COPY_STATUS_SNAPSHOT_SAVED.to_string();
            }
        }
        SessionLaunchInspectorAction::RecallPerformanceSnapshot(slot_idx) => {
            if let Some(slot) = state.snapshots.get(*slot_idx)
                && slot.occupied
            {
                state.active_snapshot_slot = *slot_idx;
                state.global_bar.bpm = sanitize_bpm(slot.saved_bpm);
                state.status_summary_zh = COPY_STATUS_SNAPSHOT_RECALLED.to_string();
            }
        }
        SessionLaunchInspectorAction::ToggleArrangementRecording => {
            state.recorder.recording_active = !state.recorder.recording_active;
            state.status_summary_zh = if state.recorder.recording_active {
                COPY_STATUS_REC_STARTED.to_string()
            } else {
                COPY_STATUS_REC_STOPPED.to_string()
            };
        }
        SessionLaunchInspectorAction::RecordCapturedSegment { bars } => {
            if state.recorder.recording_active && *bars > 0 {
                state.recorder.captured_segments =
                    state.recorder.captured_segments.saturating_add(1);
                state.recorder.captured_bars = state.recorder.captured_bars.saturating_add(*bars);
            }
        }
        SessionLaunchInspectorAction::BakeSessionToArrangement => {
            if state.recorder.captured_segments > 0 {
                state.recorder.has_baked_result = true;
                state.recorder.last_baked_segments = state.recorder.captured_segments;
                state.recorder.can_rollback = true;
                state.recorder.bake_count = state.recorder.bake_count.saturating_add(1);
                state.status_summary_zh = COPY_STATUS_BAKED.to_string();
            }
        }
        SessionLaunchInspectorAction::RollbackArrangementBake => {
            if state.recorder.can_rollback {
                state.recorder.has_baked_result = false;
                state.recorder.last_baked_segments = 0;
                state.recorder.can_rollback = false;
                state.recorder.rollback_count = state.recorder.rollback_count.saturating_add(1);
                state.status_summary_zh = COPY_STATUS_ROLLED_BACK.to_string();
            }
        }
    }
}
