use std::f32::consts::PI;

use unbound_daw_core::id::TrackId;
use unbound_daw_core::model::Project;
use unbound_daw_core::session_launcher::{
    ClipSlot, LaunchQuantize, SceneId, SessionDocument, SlotClipRef, SlotKey, SlotPlayState,
};
use unbound_daw_core::timebase::{Tick, TimeSignature};
use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dColor;

pub const SESSION_TRACK_COL_WIDTH_PX: f32 = 136.0;
pub const SESSION_MASTER_COL_WIDTH_PX: f32 = 172.0;
pub const SESSION_HEADER_HEIGHT_PX: f32 = 52.0;
pub const SESSION_STOP_STRIP_HEIGHT_PX: f32 = 28.0;
pub const SESSION_SCENE_ROW_HEIGHT_PX: f32 = 44.0;
pub const SESSION_CELL_GAP_PX: f32 = 4.0;
pub const SESSION_PROGRESS_RING_RADIUS_PX: f32 = 10.0;

pub const GLOBAL_QUANTIZE_OPTIONS: [LaunchQuantize; 5] = [
    LaunchQuantize::None,
    LaunchQuantize::Beat1,
    LaunchQuantize::Bar1,
    LaunchQuantize::Bar2,
    LaunchQuantize::Bar4,
];

pub const SLOT_QUANTIZE_OPTIONS: [LaunchQuantize; 6] = [
    LaunchQuantize::Global,
    LaunchQuantize::None,
    LaunchQuantize::Beat1,
    LaunchQuantize::Bar1,
    LaunchQuantize::Bar2,
    LaunchQuantize::Bar4,
];

pub const fn session_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const fn indexed_session_key(base: u64, index: usize) -> u64 {
    base ^ ((index as u64)
        .wrapping_add(1)
        .wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

pub const fn slot_session_key(base: u64, track_id: TrackId, scene_id: SceneId) -> u64 {
    base ^ (track_id.get().wrapping_mul(0x9E37_79B9_7F4A_7C15))
        ^ (scene_id.get().wrapping_mul(0xBF58_476D_1CE4_E5B9))
}

pub const KEY_SESSION_VIEW_ROOT: u64 = session_key("daw_session_view_root");
pub const KEY_SESSION_TOOLBAR: u64 = session_key("daw_session_toolbar");
pub const KEY_SESSION_MODE_SWITCHER: u64 = session_key("daw_session_mode_switcher");
pub const KEY_SESSION_MODE_SESSION_BTN: u64 = session_key("daw_session_mode_session_btn");
pub const KEY_SESSION_MODE_ARRANGEMENT_BTN: u64 = session_key("daw_session_mode_arrangement_btn");
pub const KEY_SESSION_QUANTIZE_BAR: u64 = session_key("daw_session_quantize_bar");
pub const KEY_SESSION_QUANTIZE_BTN_BASE: u64 = session_key("daw_session_quantize_btn");
pub const KEY_SESSION_SLOT_QUANTIZE_BTN_BASE: u64 = session_key("daw_session_slot_quantize_btn");
pub const KEY_SESSION_RECORD_BAR: u64 = session_key("daw_session_record_bar");
pub const KEY_SESSION_RECORD_ARRANGEMENT_BTN: u64 =
    session_key("daw_session_record_arrangement_btn");
pub const KEY_SESSION_RECORD_BADGE: u64 = session_key("daw_session_record_badge");
pub const KEY_SESSION_ADD_SCENE_BTN: u64 = session_key("daw_session_add_scene_btn");
pub const KEY_SESSION_STOP_ALL_BTN: u64 = session_key("daw_session_stop_all_btn");
pub const KEY_SESSION_UNDO_BTN: u64 = session_key("daw_session_undo_btn");
pub const KEY_SESSION_REDO_BTN: u64 = session_key("daw_session_redo_btn");
pub const KEY_SESSION_MATRIX_CANVAS: u64 = session_key("daw_session_matrix_canvas");
pub const KEY_SESSION_MASTER_COLUMN: u64 = session_key("daw_session_master_column");
pub const KEY_SESSION_TRACK_HEADER_STRIP: u64 = session_key("daw_session_track_header_strip");
pub const KEY_SESSION_STATUS_BAR: u64 = session_key("daw_session_status_bar");
pub const KEY_SESSION_ARRANGEMENT_HANDOFF: u64 = session_key("daw_session_arrangement_handoff");
pub const KEY_SESSION_TRACK_MUTE_BASE: u64 = session_key("daw_session_track_mute");
pub const KEY_SESSION_TRACK_SOLO_BASE: u64 = session_key("daw_session_track_solo");
pub const KEY_SESSION_TRACK_ARM_BASE: u64 = session_key("daw_session_track_arm");
pub const KEY_SESSION_TRACK_STOP_BASE: u64 = session_key("daw_session_track_stop");
pub const KEY_SESSION_SCENE_TRIGGER_BASE: u64 = session_key("daw_session_scene_trigger");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WorkspaceViewMode {
    #[default]
    Session,
    Arrangement,
}

impl WorkspaceViewMode {
    pub const fn toggled(self) -> Self {
        match self {
            Self::Session => Self::Arrangement,
            Self::Arrangement => Self::Session,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SlotVisualState {
    Empty,
    Stopped,
    QueuedLaunch,
    Playing,
    QueuedStop,
    Recording,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SlotRenderSnapshot {
    pub key: SlotKey,
    pub track_index: usize,
    pub scene_index: usize,
    pub visual_state: SlotVisualState,
    pub clip_name: Option<String>,
    pub color_index: u8,
    pub progress_phase: f32,
    pub pulse_intensity: f32,
    pub quantize: LaunchQuantize,
    pub is_selected: bool,
    pub is_hovered: bool,
    pub track_armed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionHitTarget {
    TrackHeader(TrackId),
    TrackStopButton(TrackId),
    ClipSlot(SlotKey),
    MasterSceneTrigger(SceneId),
    MasterStopAllButton,
    EmptyBackground,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionGridLayout {
    pub track_col_width: f32,
    pub master_col_width: f32,
    pub header_height: f32,
    pub stop_strip_height: f32,
    pub scene_row_height: f32,
    pub cell_gap: f32,
    pub viewport_width: f32,
    pub viewport_height: f32,
}

impl Default for SessionGridLayout {
    fn default() -> Self {
        Self::from_viewport(1080.0, 620.0)
    }
}

impl SessionGridLayout {
    pub fn from_viewport(viewport_width: f32, viewport_height: f32) -> Self {
        Self {
            track_col_width: SESSION_TRACK_COL_WIDTH_PX,
            master_col_width: SESSION_MASTER_COL_WIDTH_PX,
            header_height: SESSION_HEADER_HEIGHT_PX,
            stop_strip_height: SESSION_STOP_STRIP_HEIGHT_PX,
            scene_row_height: SESSION_SCENE_ROW_HEIGHT_PX,
            cell_gap: SESSION_CELL_GAP_PX,
            viewport_width: viewport_width.max(480.0),
            viewport_height: viewport_height.max(240.0),
        }
    }

    pub fn grid_origin_y(self) -> f32 {
        self.header_height + self.stop_strip_height + self.cell_gap * 2.0
    }

    pub fn master_column_x(self, track_count: usize) -> f32 {
        let tracks_w = track_count as f32 * (self.track_col_width + self.cell_gap);
        tracks_w.max(self.viewport_width - self.master_col_width - self.cell_gap)
    }

    pub fn total_width(self, track_count: usize) -> f32 {
        (self.master_column_x(track_count) + self.master_col_width + self.cell_gap)
            .max(self.viewport_width)
    }

    pub fn total_height(self, scene_count: usize) -> f32 {
        let rows_h = scene_count.max(1) as f32 * (self.scene_row_height + self.cell_gap);
        (self.grid_origin_y() + rows_h + self.cell_gap).max(self.viewport_height)
    }

    pub fn track_header_rect(self, track_index: usize) -> Rect {
        let x = self.cell_gap + track_index as f32 * (self.track_col_width + self.cell_gap);
        Rect::new(x, self.cell_gap, self.track_col_width, self.header_height)
    }

    pub fn track_stop_rect(self, track_index: usize) -> Rect {
        let x = self.cell_gap + track_index as f32 * (self.track_col_width + self.cell_gap);
        let y = self.header_height + self.cell_gap * 1.5;
        Rect::new(x, y, self.track_col_width, self.stop_strip_height)
    }

    pub fn slot_rect(self, track_index: usize, scene_index: usize) -> Rect {
        let x = self.cell_gap + track_index as f32 * (self.track_col_width + self.cell_gap);
        let y = self.grid_origin_y() + scene_index as f32 * (self.scene_row_height + self.cell_gap);
        Rect::new(x, y, self.track_col_width, self.scene_row_height)
    }

    pub fn master_stop_all_rect(self, track_count: usize) -> Rect {
        let x = self.master_column_x(track_count);
        let y = self.header_height + self.cell_gap * 1.5;
        Rect::new(x, y, self.master_col_width, self.stop_strip_height)
    }

    pub fn master_scene_rect(self, track_count: usize, scene_index: usize) -> Rect {
        let x = self.master_column_x(track_count);
        let y = self.grid_origin_y() + scene_index as f32 * (self.scene_row_height + self.cell_gap);
        Rect::new(x, y, self.master_col_width, self.scene_row_height)
    }
}

pub fn hit_test_session_matrix(
    layout: SessionGridLayout,
    track_ids: &[TrackId],
    scene_ids: &[SceneId],
    x: f32,
    y: f32,
) -> SessionHitTarget {
    if x < 0.0 || y < 0.0 {
        return SessionHitTarget::EmptyBackground;
    }

    let stop_all = layout.master_stop_all_rect(track_ids.len());
    if point_in_rect(x, y, stop_all) {
        return SessionHitTarget::MasterStopAllButton;
    }

    for (scene_idx, &scene_id) in scene_ids.iter().enumerate() {
        let rect = layout.master_scene_rect(track_ids.len(), scene_idx);
        if point_in_rect(x, y, rect) {
            return SessionHitTarget::MasterSceneTrigger(scene_id);
        }
    }

    for (track_idx, &track_id) in track_ids.iter().enumerate() {
        if point_in_rect(x, y, layout.track_header_rect(track_idx)) {
            return SessionHitTarget::TrackHeader(track_id);
        }
        if point_in_rect(x, y, layout.track_stop_rect(track_idx)) {
            return SessionHitTarget::TrackStopButton(track_id);
        }
        for (scene_idx, &scene_id) in scene_ids.iter().enumerate() {
            if point_in_rect(x, y, layout.slot_rect(track_idx, scene_idx)) {
                return SessionHitTarget::ClipSlot(SlotKey::new(track_id, scene_id));
            }
        }
    }

    SessionHitTarget::EmptyBackground
}

fn point_in_rect(x: f32, y: f32, rect: Rect) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[derive(Debug, Clone, PartialEq)]
pub enum SessionViewAction {
    SetViewMode(WorkspaceViewMode),
    ToggleViewMode,
    SelectSlot(Option<SlotKey>),
    HoverSlot(Option<SlotKey>),
    SelectTrack(Option<TrackId>),
    SelectScene(Option<SceneId>),
    ClickSlot {
        track_id: TrackId,
        scene_id: SceneId,
    },
    LaunchSlot {
        track_id: TrackId,
        scene_id: SceneId,
        record_mode: bool,
    },
    StopTrack {
        track_id: TrackId,
    },
    TriggerScene {
        scene_id: SceneId,
    },
    StopAllClips,
    AddScene {
        name: Option<String>,
        color_index: u8,
        bpm_override: Option<f64>,
        time_signature_override: Option<TimeSignature>,
    },
    RemoveScene {
        scene_id: SceneId,
    },
    AssignSlotClip {
        track_id: TrackId,
        scene_id: SceneId,
        clip: SlotClipRef,
    },
    ClearSlotClip {
        track_id: TrackId,
        scene_id: SceneId,
    },
    SetGlobalQuantize(LaunchQuantize),
    SetSlotQuantize {
        track_id: TrackId,
        scene_id: SceneId,
        quantize: LaunchQuantize,
    },
    ToggleTrackMute(TrackId),
    ToggleTrackSolo(TrackId),
    ToggleTrackRecordArm(TrackId),
    ToggleRecordToArrangement,
    AdvancePlayhead(Tick),
    SetPlaying(bool),
    Undo,
    Redo,
}

pub fn compute_slot_progress_phase(slot: &ClipSlot, current_tick: Tick) -> f32 {
    let Some(clip) = &slot.clip else {
        return 0.0;
    };
    let started_tick = match slot.play_state {
        SlotPlayState::Playing { started_tick } | SlotPlayState::Recording { started_tick } => {
            started_tick
        }
        SlotPlayState::Stopped
        | SlotPlayState::QueuedLaunch { .. }
        | SlotPlayState::QueuedStop { .. } => return 0.0,
    };

    let elapsed = current_tick.get().saturating_sub(started_tick.get());
    if clip.loop_enabled {
        let period = clip.loop_length_ticks.get().max(1);
        ((elapsed % period) as f64 / period as f64) as f32
    } else {
        let effective_len = clip
            .length_ticks
            .get()
            .saturating_sub(clip.start_offset_ticks)
            .max(1);
        ((elapsed as f64 / effective_len as f64) as f32).clamp(0.0, 1.0)
    }
}

pub fn compute_beat_pulse(current_tick: Tick, ticks_per_beat: u64) -> f32 {
    let beat = ticks_per_beat.max(1);
    let phase = (current_tick.get() % beat) as f32 / beat as f32;
    0.5 + 0.5 * (phase * 2.0 * PI).cos()
}

pub fn resolve_slot_visual_state(slot: Option<&ClipSlot>) -> SlotVisualState {
    let Some(slot) = slot else {
        return SlotVisualState::Empty;
    };
    if slot.clip.is_none() {
        return match slot.play_state {
            SlotPlayState::Recording { .. } => SlotVisualState::Recording,
            _ => SlotVisualState::Empty,
        };
    }
    match slot.play_state {
        SlotPlayState::Stopped => SlotVisualState::Stopped,
        SlotPlayState::QueuedLaunch { .. } => SlotVisualState::QueuedLaunch,
        SlotPlayState::Playing { .. } => SlotVisualState::Playing,
        SlotPlayState::QueuedStop { .. } => SlotVisualState::QueuedStop,
        SlotPlayState::Recording { .. } => SlotVisualState::Recording,
    }
}

pub fn collect_slot_render_snapshots(
    project: &Project,
    doc: &SessionDocument,
    selected_slot: Option<SlotKey>,
    hovered_slot: Option<SlotKey>,
    current_tick: Tick,
) -> Vec<SlotRenderSnapshot> {
    let ticks_per_beat = project
        .effective_tempo_map()
        .time_signature_at(current_tick)
        .ticks_per_beat();
    let pulse = compute_beat_pulse(current_tick, ticks_per_beat);
    let mut snapshots = Vec::with_capacity(project.tracks.len() * doc.scenes.len());

    for (track_index, (&track_id, track)) in project.tracks.iter().enumerate() {
        for (scene_index, scene) in doc.scenes.iter().enumerate() {
            let key = SlotKey::new(track_id, scene.id);
            let slot = doc.slot(track_id, scene.id);
            let visual_state = resolve_slot_visual_state(slot);
            let progress_phase = slot
                .map(|s| compute_slot_progress_phase(s, current_tick))
                .unwrap_or(0.0);
            let pulse_intensity = match visual_state {
                SlotVisualState::QueuedLaunch
                | SlotVisualState::QueuedStop
                | SlotVisualState::Recording => pulse,
                _ => 0.0,
            };
            snapshots.push(SlotRenderSnapshot {
                key,
                track_index,
                scene_index,
                visual_state,
                clip_name: slot
                    .and_then(|s| s.clip.as_ref())
                    .map(|c| c.name.as_str().to_string()),
                color_index: track.color_index,
                progress_phase,
                pulse_intensity,
                quantize: slot.map_or(LaunchQuantize::Global, |s| s.quantize),
                is_selected: selected_slot == Some(key),
                is_hovered: hovered_slot == Some(key),
                track_armed: track.record_arm.armed,
            });
        }
    }

    snapshots
}

pub const fn slot_palette_fill(color_index: u8, dark: bool) -> Draw2dColor {
    let rgba = match (color_index % 12, dark) {
        (0, true) => [28, 118, 138, 224],
        (0, false) => [44, 152, 174, 218],
        (1, true) => [46, 102, 188, 224],
        (1, false) => [62, 126, 216, 218],
        (2, true) => [108, 78, 186, 224],
        (2, false) => [132, 96, 214, 218],
        (3, true) => [198, 98, 40, 228],
        (3, false) => [222, 116, 52, 222],
        (4, true) => [176, 52, 112, 224],
        (4, false) => [204, 72, 134, 218],
        (5, true) => [40, 138, 92, 224],
        (5, false) => [54, 164, 110, 218],
        (6, true) => [104, 112, 126, 220],
        (6, false) => [128, 138, 154, 214],
        (7, true) => [178, 138, 34, 224],
        (7, false) => [206, 162, 46, 218],
        (8, true) => [178, 62, 62, 224],
        (8, false) => [206, 78, 78, 218],
        (9, true) => [48, 142, 142, 224],
        (9, false) => [64, 168, 168, 218],
        (10, true) => [140, 106, 58, 224],
        (10, false) => [164, 128, 76, 218],
        (_, true) => [86, 118, 168, 224],
        (_, false) => [104, 140, 196, 218],
    };
    Draw2dColor::Rgba(rgba)
}

pub const fn slot_palette_accent(color_index: u8) -> Draw2dColor {
    let rgba = match color_index % 12 {
        0 => [92, 225, 245, 255],
        1 => [120, 184, 255, 255],
        2 => [186, 154, 255, 255],
        3 => [255, 178, 108, 255],
        4 => [255, 128, 190, 255],
        5 => [108, 234, 174, 255],
        6 => [196, 204, 218, 255],
        7 => [255, 218, 102, 255],
        8 => [255, 134, 134, 255],
        9 => [118, 238, 238, 255],
        10 => [232, 196, 134, 255],
        _ => [156, 194, 255, 255],
    };
    Draw2dColor::Rgba(rgba)
}
