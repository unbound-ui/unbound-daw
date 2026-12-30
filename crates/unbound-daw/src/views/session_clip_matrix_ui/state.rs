use unbound_ui::math::{Rect, Vec2};

use crate::views::session_clip_matrix_ui::copy::{
    COPY_DEFAULT_CLIP_NAMES, COPY_DEFAULT_SCENE_NAMES, COPY_DEFAULT_TRACK_NAMES, COPY_MODE_GATE,
    COPY_MODE_REPEAT, COPY_MODE_TOGGLE, COPY_MODE_TRIGGER, COPY_QUANTIZE_BAR1, COPY_QUANTIZE_BAR2,
    COPY_QUANTIZE_BAR4, COPY_QUANTIZE_NONE, COPY_QUANTIZE_QUARTER, COPY_STATUS_ALL_STOPPED,
    COPY_STATUS_CLIP_TRIGGERED, COPY_STATUS_PANNED, COPY_STATUS_READY, COPY_STATUS_SCENE_TRIGGERED,
    COPY_STATUS_TRACK_FLAG_TOGGLED, COPY_STATUS_TRACK_STOPPED,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const CLIP_MATRIX_COLS: usize = 8;
pub const CLIP_MATRIX_ROWS: usize = 8;
pub const LOGICAL_MAX_TRACKS: usize = 64;
pub const LOGICAL_MAX_SCENES: usize = 128;
pub const SESSION_CLIP_MATRIX_MAX_PRIMITIVES: usize = 1350;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipLaunchModeBadge {
    #[default]
    Trigger,
    Gate,
    Toggle,
    Repeat,
}

impl ClipLaunchModeBadge {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Trigger => COPY_MODE_TRIGGER,
            Self::Gate => COPY_MODE_GATE,
            Self::Toggle => COPY_MODE_TOGGLE,
            Self::Repeat => COPY_MODE_REPEAT,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipPlaybackStatus {
    #[default]
    Empty,
    Stopped,
    Playing,
    Queued,
    StoppingQueued,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MatrixQuantizeLabel {
    None,
    Quarter,
    #[default]
    Bar1,
    Bar2,
    Bar4,
}

impl MatrixQuantizeLabel {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::None => COPY_QUANTIZE_NONE,
            Self::Quarter => COPY_QUANTIZE_QUARTER,
            Self::Bar1 => COPY_QUANTIZE_BAR1,
            Self::Bar2 => COPY_QUANTIZE_BAR2,
            Self::Bar4 => COPY_QUANTIZE_BAR4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClipSlotState {
    pub name: String,
    pub status: ClipPlaybackStatus,
    pub launch_mode: ClipLaunchModeBadge,
    pub looped: bool,
    pub legato: bool,
    pub progress_ratio: f32,
    pub countdown_beats: u8,
}

impl Default for ClipSlotState {
    fn default() -> Self {
        Self::empty()
    }
}

impl ClipSlotState {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            name: String::new(),
            status: ClipPlaybackStatus::Empty,
            launch_mode: ClipLaunchModeBadge::Trigger,
            looped: false,
            legato: false,
            progress_ratio: 0.0,
            countdown_beats: 0,
        }
    }

    #[must_use]
    pub fn populated(
        name: impl Into<String>,
        status: ClipPlaybackStatus,
        launch_mode: ClipLaunchModeBadge,
        looped: bool,
        legato: bool,
        progress_ratio: f32,
        countdown_beats: u8,
    ) -> Self {
        Self {
            name: name.into(),
            status,
            launch_mode,
            looped,
            legato,
            progress_ratio: if progress_ratio.is_finite() {
                progress_ratio.clamp(0.0, 1.0)
            } else {
                0.0
            },
            countdown_beats,
        }
    }

    #[must_use]
    pub const fn is_empty(&self) -> bool {
        matches!(self.status, ClipPlaybackStatus::Empty)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrackHeaderState {
    pub name: String,
    pub swatch_index: usize,
    pub muted: bool,
    pub soloed: bool,
    pub armed: bool,
    pub meter_level: f32,
}

impl Default for TrackHeaderState {
    fn default() -> Self {
        Self {
            name: COPY_DEFAULT_TRACK_NAMES[0].to_string(),
            swatch_index: 0,
            muted: false,
            soloed: false,
            armed: false,
            meter_level: 0.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SceneRowState {
    pub name: String,
    pub bpm_override_milli: Option<u32>,
    pub time_sig_override: Option<(u8, u8)>,
    pub active: bool,
    pub queued: bool,
}

impl Default for SceneRowState {
    fn default() -> Self {
        Self {
            name: COPY_DEFAULT_SCENE_NAMES[0].to_string(),
            bpm_override_milli: None,
            time_sig_override: None,
            active: false,
            queued: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SessionClipMatrixState {
    pub theme_id: DawThemeId,
    pub track_offset: usize,
    pub scene_offset: usize,
    pub total_tracks: usize,
    pub total_scenes: usize,
    pub global_bpm_milli: u32,
    pub global_time_sig: (u8, u8),
    pub global_quantize: MatrixQuantizeLabel,
    pub blink_phase: f32,
    pub selected_slot: (usize, usize),
    pub tracks: [TrackHeaderState; CLIP_MATRIX_COLS],
    pub scenes: [SceneRowState; CLIP_MATRIX_ROWS],
    pub slots: [[ClipSlotState; CLIP_MATRIX_COLS]; CLIP_MATRIX_ROWS],
    pub status_notice: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SessionClipMatrixAction {
    TriggerClip {
        track_index: usize,
        scene_index: usize,
    },
    SelectSlot {
        track_index: usize,
        scene_index: usize,
    },
    LaunchScene(usize),
    StopTrack(usize),
    StopAll,
    ToggleTrackMute(usize),
    ToggleTrackSolo(usize),
    ToggleTrackArm(usize),
    PanTracks(i32),
    PanScenes(i32),
    SetTheme(DawThemeId),
    AdvanceAnimation {
        dt_sec: f32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SessionClipMatrixRenderStats {
    pub chrome_primitives: usize,
    pub track_header_primitives: usize,
    pub matrix_cell_primitives: usize,
    pub scene_column_primitives: usize,
    pub stop_bar_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionClipMatrixLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub pan_left_rect: Rect,
    pub pan_right_rect: Rect,
    pub pan_up_rect: Rect,
    pub pan_down_rect: Rect,
    pub track_header_rects: [Rect; CLIP_MATRIX_COLS],
    pub track_mute_rects: [Rect; CLIP_MATRIX_COLS],
    pub track_solo_rects: [Rect; CLIP_MATRIX_COLS],
    pub track_arm_rects: [Rect; CLIP_MATRIX_COLS],
    pub scene_header_rect: Rect,
    pub cell_rects: [[Rect; CLIP_MATRIX_COLS]; CLIP_MATRIX_ROWS],
    pub scene_row_rects: [Rect; CLIP_MATRIX_ROWS],
    pub scene_launch_rects: [Rect; CLIP_MATRIX_ROWS],
    pub track_stop_rects: [Rect; CLIP_MATRIX_COLS],
    pub stop_all_rect: Rect,
    pub footer_rect: Rect,
}

impl SessionClipMatrixLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let width = if viewport_size.x.is_finite() {
            viewport_size.x.max(900.0)
        } else {
            1280.0
        };
        let height = if viewport_size.y.is_finite() {
            viewport_size.y.max(620.0)
        } else {
            800.0
        };

        let pad = 12.0;
        let root_rect = Rect::new(0.0, 0.0, width, height);
        let inner_w = width - pad * 2.0;

        let header_h = 46.0;
        let header_rect = Rect::new(pad, pad, inner_w, header_h);

        let pan_btn_w = 64.0;
        let pan_btn_h = 24.0;
        let pan_gap = 6.0;
        let pan_y = header_rect.origin.y + (header_h - pan_btn_h) * 0.5;
        let pan_start_x = header_rect.origin.x + 256.0;
        let pan_left_rect = Rect::new(pan_start_x, pan_y, pan_btn_w, pan_btn_h);
        let pan_right_rect = Rect::new(
            pan_left_rect.origin.x + pan_btn_w + pan_gap,
            pan_y,
            pan_btn_w,
            pan_btn_h,
        );
        let pan_up_rect = Rect::new(
            pan_right_rect.origin.x + pan_btn_w + pan_gap,
            pan_y,
            pan_btn_w + 10.0,
            pan_btn_h,
        );
        let pan_down_rect = Rect::new(
            pan_up_rect.origin.x + pan_btn_w + 10.0 + pan_gap,
            pan_y,
            pan_btn_w + 10.0,
            pan_btn_h,
        );

        let scene_col_w = if width >= 1180.0 { 220.0 } else { 190.0 };
        let col_gap = 6.0;
        let section_gap = 10.0;
        let matrix_w = inner_w - scene_col_w - section_gap;
        let col_w =
            (matrix_w - col_gap * (CLIP_MATRIX_COLS as f32 - 1.0)) / CLIP_MATRIX_COLS as f32;
        let scene_x = pad + matrix_w + section_gap;

        let track_hdr_y = header_rect.origin.y + header_h + 8.0;
        let track_hdr_h = 68.0;

        let mut track_header_rects = [Rect::ZERO; CLIP_MATRIX_COLS];
        let mut track_mute_rects = [Rect::ZERO; CLIP_MATRIX_COLS];
        let mut track_solo_rects = [Rect::ZERO; CLIP_MATRIX_COLS];
        let mut track_arm_rects = [Rect::ZERO; CLIP_MATRIX_COLS];

        for col in 0..CLIP_MATRIX_COLS {
            let x = pad + col as f32 * (col_w + col_gap);
            let rect = Rect::new(x, track_hdr_y, col_w, track_hdr_h);
            track_header_rects[col] = rect;

            let pill_pad = 5.0;
            let pill_gap = 4.0;
            let pill_w = ((col_w - pill_pad * 2.0 - pill_gap * 2.0) / 3.0).max(16.0);
            let pill_y = rect.origin.y + 28.0;
            let pill_h = 18.0;
            track_mute_rects[col] = Rect::new(x + pill_pad, pill_y, pill_w, pill_h);
            track_solo_rects[col] =
                Rect::new(x + pill_pad + pill_w + pill_gap, pill_y, pill_w, pill_h);
            track_arm_rects[col] = Rect::new(
                x + pill_pad + (pill_w + pill_gap) * 2.0,
                pill_y,
                pill_w,
                pill_h,
            );
        }

        let scene_header_rect = Rect::new(scene_x, track_hdr_y, scene_col_w, track_hdr_h);

        let footer_h = 28.0;
        let footer_rect = Rect::new(pad, height - pad - footer_h, inner_w, footer_h);

        let stop_bar_h = 32.0;
        let stop_bar_y = footer_rect.origin.y - 6.0 - stop_bar_h;

        let mut track_stop_rects = [Rect::ZERO; CLIP_MATRIX_COLS];
        for (col, slot_rect) in track_stop_rects.iter_mut().enumerate() {
            let x = pad + col as f32 * (col_w + col_gap);
            *slot_rect = Rect::new(x, stop_bar_y, col_w, stop_bar_h);
        }
        let stop_all_rect = Rect::new(scene_x, stop_bar_y, scene_col_w, stop_bar_h);

        let matrix_y = track_hdr_y + track_hdr_h + 6.0;
        let matrix_h = (stop_bar_y - 6.0 - matrix_y).max(240.0);
        let row_gap = 6.0;
        let row_h =
            (matrix_h - row_gap * (CLIP_MATRIX_ROWS as f32 - 1.0)) / CLIP_MATRIX_ROWS as f32;

        let mut cell_rects = [[Rect::ZERO; CLIP_MATRIX_COLS]; CLIP_MATRIX_ROWS];
        let mut scene_row_rects = [Rect::ZERO; CLIP_MATRIX_ROWS];
        let mut scene_launch_rects = [Rect::ZERO; CLIP_MATRIX_ROWS];

        for row in 0..CLIP_MATRIX_ROWS {
            let y = matrix_y + row as f32 * (row_h + row_gap);
            for (col, cell_rect) in cell_rects[row].iter_mut().enumerate() {
                let x = pad + col as f32 * (col_w + col_gap);
                *cell_rect = Rect::new(x, y, col_w, row_h);
            }
            let s_rect = Rect::new(scene_x, y, scene_col_w, row_h);
            scene_row_rects[row] = s_rect;
            let launch_w = 54.0;
            let launch_h = (row_h - 14.0).clamp(22.0, 30.0);
            let launch_y = y + (row_h - launch_h) * 0.5;
            scene_launch_rects[row] = Rect::new(
                scene_x + scene_col_w - launch_w - 8.0,
                launch_y,
                launch_w,
                launch_h,
            );
        }

        Self {
            root_rect,
            header_rect,
            pan_left_rect,
            pan_right_rect,
            pan_up_rect,
            pan_down_rect,
            track_header_rects,
            track_mute_rects,
            track_solo_rects,
            track_arm_rects,
            scene_header_rect,
            cell_rects,
            scene_row_rects,
            scene_launch_rects,
            track_stop_rects,
            stop_all_rect,
            footer_rect,
        }
    }
}

impl SessionClipMatrixState {
    #[must_use]
    pub fn default_idle(theme_id: DawThemeId) -> Self {
        let tracks = std::array::from_fn(|col| TrackHeaderState {
            name: COPY_DEFAULT_TRACK_NAMES[col].to_string(),
            swatch_index: col,
            muted: false,
            soloed: false,
            armed: col == 6,
            meter_level: 0.08,
        });
        let scenes = std::array::from_fn(|row| SceneRowState {
            name: COPY_DEFAULT_SCENE_NAMES[row].to_string(),
            bpm_override_milli: match row {
                0 => Some(120_000),
                3 => Some(128_000),
                5 => Some(124_000),
                _ => None,
            },
            time_sig_override: match row {
                0 => Some((4, 4)),
                4 => Some((6, 8)),
                _ => None,
            },
            active: false,
            queued: false,
        });
        let slots = std::array::from_fn(|row| {
            std::array::from_fn(|col| {
                if (row + col) % 3 == 2 {
                    ClipSlotState::empty()
                } else {
                    let clip_name = COPY_DEFAULT_CLIP_NAMES
                        [(col * 2 + (row % 2)) % COPY_DEFAULT_CLIP_NAMES.len()];
                    ClipSlotState::populated(
                        clip_name,
                        ClipPlaybackStatus::Stopped,
                        ClipLaunchModeBadge::Trigger,
                        true,
                        col % 2 == 1,
                        0.0,
                        0,
                    )
                }
            })
        });
        Self {
            theme_id,
            track_offset: 0,
            scene_offset: 0,
            total_tracks: LOGICAL_MAX_TRACKS,
            total_scenes: LOGICAL_MAX_SCENES,
            global_bpm_milli: 124_000,
            global_time_sig: (4, 4),
            global_quantize: MatrixQuantizeLabel::Bar1,
            blink_phase: 0.0,
            selected_slot: (0, 0),
            tracks,
            scenes,
            slots,
            status_notice: COPY_STATUS_READY,
        }
    }

    #[must_use]
    pub fn live_performance_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::default_idle(theme_id);
        let meters = [0.82, 0.68, 0.76, 0.58, 0.64, 0.42, 0.91, 0.35];
        for col in 0..CLIP_MATRIX_COLS {
            state.tracks[col].meter_level = meters[col];
        }
        state.tracks[5].muted = true;
        state.tracks[2].soloed = true;
        state.tracks[6].armed = true;

        state.scenes[1].active = true;
        state.scenes[3].queued = true;
        state.scenes[1].bpm_override_milli = Some(124_000);
        state.scenes[1].time_sig_override = Some((4, 4));
        state.scenes[3].bpm_override_milli = Some(128_000);
        state.scenes[3].time_sig_override = Some((4, 4));
        state.scenes[6].bpm_override_milli = Some(132_000);

        let modes = [
            ClipLaunchModeBadge::Trigger,
            ClipLaunchModeBadge::Toggle,
            ClipLaunchModeBadge::Gate,
            ClipLaunchModeBadge::Repeat,
        ];
        for row in 0..CLIP_MATRIX_ROWS {
            for col in 0..CLIP_MATRIX_COLS {
                let is_empty = (row == 7 && col >= 5) || (row == 4 && col == 7);
                if is_empty {
                    state.slots[row][col] = ClipSlotState::empty();
                    continue;
                }
                let clip_name =
                    COPY_DEFAULT_CLIP_NAMES[(col * 2 + (row % 2)) % COPY_DEFAULT_CLIP_NAMES.len()];
                let mode = modes[(row + col) % modes.len()];
                let looped = (row + col) % 4 != 3;
                let legato = (row + col) % 3 == 0;
                let (status, progress, countdown) = if row == 1 && col != 5 {
                    (
                        ClipPlaybackStatus::Playing,
                        ((col as f32 * 0.13) + 0.22) % 1.0,
                        0,
                    )
                } else if row == 3 && col < 5 {
                    (
                        ClipPlaybackStatus::Queued,
                        0.0,
                        ((col % 4) as u8).saturating_add(1),
                    )
                } else if row == 2 && col == 5 {
                    (ClipPlaybackStatus::StoppingQueued, 0.48, 2)
                } else {
                    (ClipPlaybackStatus::Stopped, 0.0, 0)
                };
                state.slots[row][col] = ClipSlotState::populated(
                    clip_name, status, mode, looped, legato, progress, countdown,
                );
            }
        }
        state.selected_slot = (2, 1);
        state.blink_phase = 0.72;
        state.status_notice = COPY_STATUS_SCENE_TRIGGERED;
        state
    }

    #[must_use]
    pub fn full_load_stress_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::live_performance_showcase(theme_id);
        for row in 0..CLIP_MATRIX_ROWS {
            state.scenes[row].bpm_override_milli = Some(120_000 + row as u32 * 2_000);
            state.scenes[row].time_sig_override = Some((4, 4));
            for col in 0..CLIP_MATRIX_COLS {
                let clip_name =
                    COPY_DEFAULT_CLIP_NAMES[(col * 2 + (row % 2)) % COPY_DEFAULT_CLIP_NAMES.len()];
                state.slots[row][col] = ClipSlotState::populated(
                    clip_name,
                    ClipPlaybackStatus::Playing,
                    ClipLaunchModeBadge::Repeat,
                    true,
                    true,
                    ((row * 8 + col) as f32 * 0.07) % 1.0,
                    2,
                );
            }
        }
        state
    }

    #[must_use]
    pub fn track_has_active_clip(&self, col: usize) -> bool {
        if col >= CLIP_MATRIX_COLS {
            return false;
        }
        for row_slots in &self.slots {
            if matches!(
                row_slots[col].status,
                ClipPlaybackStatus::Playing
                    | ClipPlaybackStatus::Queued
                    | ClipPlaybackStatus::StoppingQueued
            ) {
                return true;
            }
        }
        false
    }
}

pub fn apply_matrix_action(state: &mut SessionClipMatrixState, action: &SessionClipMatrixAction) {
    match *action {
        SessionClipMatrixAction::TriggerClip {
            track_index,
            scene_index,
        } => {
            if track_index >= CLIP_MATRIX_COLS || scene_index >= CLIP_MATRIX_ROWS {
                return;
            }
            state.selected_slot = (track_index, scene_index);
            if state.slots[scene_index][track_index].is_empty() {
                for row_slots in &mut state.slots {
                    if matches!(
                        row_slots[track_index].status,
                        ClipPlaybackStatus::Playing | ClipPlaybackStatus::Queued
                    ) {
                        row_slots[track_index].status = ClipPlaybackStatus::StoppingQueued;
                        row_slots[track_index].countdown_beats = 2;
                    }
                }
                state.status_notice = COPY_STATUS_TRACK_STOPPED;
                return;
            }
            for (row, row_slots) in state.slots.iter_mut().enumerate() {
                if row == scene_index {
                    row_slots[track_index].status = ClipPlaybackStatus::Queued;
                    row_slots[track_index].countdown_beats = 4;
                } else if row_slots[track_index].status == ClipPlaybackStatus::Queued {
                    row_slots[track_index].status = ClipPlaybackStatus::Stopped;
                    row_slots[track_index].countdown_beats = 0;
                }
            }
            state.status_notice = COPY_STATUS_CLIP_TRIGGERED;
        }
        SessionClipMatrixAction::SelectSlot {
            track_index,
            scene_index,
        } => {
            if track_index < CLIP_MATRIX_COLS && scene_index < CLIP_MATRIX_ROWS {
                state.selected_slot = (track_index, scene_index);
            }
        }
        SessionClipMatrixAction::LaunchScene(scene_index) => {
            if scene_index >= CLIP_MATRIX_ROWS {
                return;
            }
            for (row, scene) in state.scenes.iter_mut().enumerate() {
                scene.active = row == scene_index;
                scene.queued = false;
            }
            if let Some(bpm) = state.scenes[scene_index].bpm_override_milli {
                state.global_bpm_milli = bpm;
            }
            if let Some(sig) = state.scenes[scene_index].time_sig_override {
                state.global_time_sig = sig;
            }
            for (row, row_slots) in state.slots.iter_mut().enumerate() {
                for slot in row_slots.iter_mut() {
                    if slot.is_empty() {
                        continue;
                    }
                    if row == scene_index {
                        slot.status = ClipPlaybackStatus::Playing;
                        slot.progress_ratio = 0.05;
                        slot.countdown_beats = 0;
                    } else {
                        slot.status = ClipPlaybackStatus::Stopped;
                        slot.progress_ratio = 0.0;
                        slot.countdown_beats = 0;
                    }
                }
            }
            state.status_notice = COPY_STATUS_SCENE_TRIGGERED;
        }
        SessionClipMatrixAction::StopTrack(track_index) => {
            if track_index >= CLIP_MATRIX_COLS {
                return;
            }
            for row_slots in &mut state.slots {
                if !row_slots[track_index].is_empty() {
                    row_slots[track_index].status = ClipPlaybackStatus::Stopped;
                    row_slots[track_index].progress_ratio = 0.0;
                    row_slots[track_index].countdown_beats = 0;
                }
            }
            state.tracks[track_index].meter_level = 0.04;
            state.status_notice = COPY_STATUS_TRACK_STOPPED;
        }
        SessionClipMatrixAction::StopAll => {
            for (row, scene) in state.scenes.iter_mut().enumerate() {
                scene.active = false;
                scene.queued = false;
                for slot in &mut state.slots[row] {
                    if !slot.is_empty() {
                        slot.status = ClipPlaybackStatus::Stopped;
                        slot.progress_ratio = 0.0;
                        slot.countdown_beats = 0;
                    }
                }
            }
            for track in &mut state.tracks {
                track.meter_level = 0.03;
            }
            state.status_notice = COPY_STATUS_ALL_STOPPED;
        }
        SessionClipMatrixAction::ToggleTrackMute(col) => {
            if col < CLIP_MATRIX_COLS {
                state.tracks[col].muted = !state.tracks[col].muted;
                state.status_notice = COPY_STATUS_TRACK_FLAG_TOGGLED;
            }
        }
        SessionClipMatrixAction::ToggleTrackSolo(col) => {
            if col < CLIP_MATRIX_COLS {
                state.tracks[col].soloed = !state.tracks[col].soloed;
                state.status_notice = COPY_STATUS_TRACK_FLAG_TOGGLED;
            }
        }
        SessionClipMatrixAction::ToggleTrackArm(col) => {
            if col < CLIP_MATRIX_COLS {
                state.tracks[col].armed = !state.tracks[col].armed;
                state.status_notice = COPY_STATUS_TRACK_FLAG_TOGGLED;
            }
        }
        SessionClipMatrixAction::PanTracks(delta) => {
            let max_offset = state.total_tracks.saturating_sub(CLIP_MATRIX_COLS);
            let next = if delta >= 0 {
                state
                    .track_offset
                    .saturating_add(delta as usize)
                    .min(max_offset)
            } else {
                state
                    .track_offset
                    .saturating_sub(delta.unsigned_abs() as usize)
            };
            state.track_offset = next;
            state.status_notice = COPY_STATUS_PANNED;
        }
        SessionClipMatrixAction::PanScenes(delta) => {
            let max_offset = state.total_scenes.saturating_sub(CLIP_MATRIX_ROWS);
            let next = if delta >= 0 {
                state
                    .scene_offset
                    .saturating_add(delta as usize)
                    .min(max_offset)
            } else {
                state
                    .scene_offset
                    .saturating_sub(delta.unsigned_abs() as usize)
            };
            state.scene_offset = next;
            state.status_notice = COPY_STATUS_PANNED;
        }
        SessionClipMatrixAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
        }
        SessionClipMatrixAction::AdvanceAnimation { dt_sec } => {
            if !dt_sec.is_finite() || dt_sec <= 0.0 {
                return;
            }
            let clamped = dt_sec.min(1.0);
            state.blink_phase = (state.blink_phase + clamped * 2.5) % 1.0;
            for row_slots in &mut state.slots {
                for slot in row_slots.iter_mut() {
                    if slot.status == ClipPlaybackStatus::Playing {
                        slot.progress_ratio = (slot.progress_ratio + clamped * 0.25) % 1.0;
                    }
                }
            }
        }
    }
}
