use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;
use crate::views::vocal_align_ui::model::{
    TransientAnchor, VocalAlignActionEffect, VocalAlignCommitPayload, VocalAlignCompareMode,
    VocalAlignDubStripVm, VocalAlignOverlayInput, VocalAlignStateError, VocalAlignUndoPayload,
};

pub const VOCAL_ALIGN_MAX_PRIMITIVES: usize = 1250;
pub const TIME_TIGHTNESS_MIN: f32 = 0.0;
pub const TIME_TIGHTNESS_MAX: f32 = 1.0;
pub const PITCH_TIGHTNESS_MIN: f32 = 0.0;
pub const PITCH_TIGHTNESS_MAX: f32 = 1.0;
pub const FORMANT_PRESERVE_MIN: f32 = 0.0;
pub const FORMANT_PRESERVE_MAX: f32 = 1.0;
pub const MAX_OFFSET_MS_MIN: f32 = 5.0;
pub const MAX_OFFSET_MS_MAX: f32 = 500.0;
pub const DEFAULT_MAX_OFFSET_MS: f32 = 120.0;
pub const MIN_VISIBLE_FRAMES: u64 = 256;
pub const MAX_HISTORY_DEPTH: usize = 64;
const ANCHOR_HIT_RADIUS_PX: f32 = 10.0;

#[derive(Debug, Clone, PartialEq)]
struct VocalAlignHistorySnapshot {
    revision: u64,
    time_tightness: f32,
    pitch_tightness: f32,
    formant_preserve: f32,
    max_offset_ms: f32,
    anchors: Vec<TransientAnchor>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalAlignUiState {
    pub theme_id: DawThemeId,
    pub guide_track_name: String,
    pub guide_peaks: Vec<(f32, f32)>,
    pub dub_tracks: Vec<VocalAlignDubStripVm>,
    pub selected_dub_track: usize,
    pub total_frames: u64,
    pub visible_start_frame: u64,
    pub visible_end_frame: u64,
    pub sample_rate: u32,
    pub time_tightness: f32,
    pub pitch_tightness: f32,
    pub formant_preserve: f32,
    pub max_offset_ms: f32,
    pub compare_mode: VocalAlignCompareMode,
    pub show_raw_overlay: bool,
    pub show_stretch_curve: bool,
    pub show_pitch_curve: bool,
    pub read_only: bool,
    pub anchors: Vec<TransientAnchor>,
    pub selected_anchor_id: Option<u64>,
    pub next_anchor_id: u64,
    pub revision: u64,
    undo_stack: Vec<VocalAlignHistorySnapshot>,
    redo_stack: Vec<VocalAlignHistorySnapshot>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum VocalAlignAction {
    UpdateTimeTightness(f32),
    UpdatePitchTightness(f32),
    UpdateFormantPreserve(f32),
    UpdateMaxOffsetMs(f32),
    ToggleRawOverlay(bool),
    ToggleStretchCurve(bool),
    TogglePitchCurve(bool),
    SetCompareMode(VocalAlignCompareMode),
    ToggleAbCompare,
    SelectDubTrack(usize),
    SetReadOnly(bool),
    SetTheme(DawThemeId),
    AddTransientAnchor {
        dub_track_index: usize,
        guide_frame: u64,
        dub_frame: u64,
    },
    RemoveTransientAnchor {
        anchor_id: u64,
    },
    SelectTransientAnchor(Option<u64>),
    DragTransientAnchor {
        anchor_id: u64,
        new_dub_frame: u64,
    },
    ToggleAnchorLock {
        anchor_id: u64,
    },
    SetViewportRange {
        start_frame: u64,
        end_frame: u64,
    },
    ZoomViewport {
        factor: f32,
        anchor_ratio: f32,
    },
    ScrollViewport {
        delta_frames: i64,
    },
    TriggerAutoAlign,
    RequestApply,
    RequestUndo,
    RequestRedo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VocalAlignRenderStats {
    pub total_primitives: usize,
    pub waveform_primitives: usize,
    pub heatmap_primitives: usize,
    pub curve_primitives: usize,
    pub anchor_primitives: usize,
    pub budget_clamped: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DubStripLayout {
    pub strip_rect: Rect,
    pub header_rect: Rect,
    pub waveform_rect: Rect,
    pub heatmap_rect: Rect,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalAlignLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub toolbar_rect: Rect,
    pub controls_rect: Rect,
    pub guide_lane_rect: Rect,
    pub guide_waveform_rect: Rect,
    pub dub_lanes_rect: Rect,
    pub dub_strips: Vec<DubStripLayout>,
    pub footer_rect: Rect,
    pub btn_auto_align: Rect,
    pub btn_ab_toggle: Rect,
    pub btn_raw_overlay: Rect,
    pub btn_stretch_curve: Rect,
    pub btn_pitch_curve: Rect,
    pub btn_apply: Rect,
    pub btn_undo: Rect,
    pub btn_redo: Rect,
    pub slider_time_tightness: Rect,
    pub slider_pitch_tightness: Rect,
    pub slider_formant_preserve: Rect,
    pub slider_max_offset: Rect,
}

#[must_use]
pub fn clamp_unit_param(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback.clamp(0.0, 1.0)
    }
}

#[must_use]
pub fn clamp_max_offset_ms(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(MAX_OFFSET_MS_MIN, MAX_OFFSET_MS_MAX)
    } else {
        DEFAULT_MAX_OFFSET_MS
    }
}

#[must_use]
pub fn clamp_viewport_range(start_frame: u64, end_frame: u64, total_frames: u64) -> (u64, u64) {
    if total_frames == 0 {
        return (0, 0);
    }
    if total_frames <= MIN_VISIBLE_FRAMES {
        return (0, total_frames);
    }
    let min_span = MIN_VISIBLE_FRAMES;
    let raw_end = end_frame.min(total_frames);
    let raw_start = start_frame.min(raw_end);
    let span = raw_end
        .saturating_sub(raw_start)
        .clamp(min_span, total_frames);
    let clamped_start = raw_start.min(total_frames.saturating_sub(span));
    let clamped_end = clamped_start.saturating_add(span).min(total_frames);
    (clamped_start, clamped_end)
}

impl VocalAlignUiState {
    #[must_use]
    pub fn empty(sample_rate: u32, theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            guide_track_name: String::new(),
            guide_peaks: Vec::new(),
            dub_tracks: Vec::new(),
            selected_dub_track: 0,
            total_frames: 0,
            visible_start_frame: 0,
            visible_end_frame: 0,
            sample_rate: sample_rate.max(1),
            time_tightness: 0.75,
            pitch_tightness: 0.5,
            formant_preserve: 0.85,
            max_offset_ms: DEFAULT_MAX_OFFSET_MS,
            compare_mode: VocalAlignCompareMode::Aligned,
            show_raw_overlay: true,
            show_stretch_curve: true,
            show_pitch_curve: true,
            read_only: false,
            anchors: Vec::new(),
            selected_anchor_id: None,
            next_anchor_id: 1,
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    #[must_use]
    pub fn from_overlay_input(input: VocalAlignOverlayInput, theme_id: DawThemeId) -> Self {
        let total_frames = input.total_frames.max(input.visible_end_frame);
        let (visible_start_frame, visible_end_frame) = clamp_viewport_range(
            input.visible_start_frame,
            input.visible_end_frame,
            total_frames,
        );
        Self {
            theme_id,
            guide_track_name: input.guide_track_name,
            guide_peaks: input.guide_peaks,
            dub_tracks: input.dub_tracks,
            selected_dub_track: 0,
            total_frames,
            visible_start_frame,
            visible_end_frame,
            sample_rate: input.sample_rate.max(1),
            time_tightness: clamp_unit_param(input.time_tightness, 0.75),
            pitch_tightness: clamp_unit_param(input.pitch_tightness, 0.5),
            formant_preserve: clamp_unit_param(input.formant_preserve, 0.85),
            max_offset_ms: clamp_max_offset_ms(input.max_offset_ms),
            compare_mode: VocalAlignCompareMode::Aligned,
            show_raw_overlay: true,
            show_stretch_curve: true,
            show_pitch_curve: true,
            read_only: false,
            anchors: Vec::new(),
            selected_anchor_id: None,
            next_anchor_id: 1,
            revision: 0,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty() && !self.read_only
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty() && !self.read_only
    }

    #[must_use]
    pub fn visible_span_frames(&self) -> u64 {
        self.visible_end_frame
            .saturating_sub(self.visible_start_frame)
    }

    #[must_use]
    pub fn max_offset_frames(&self) -> u64 {
        let frames = (f64::from(self.max_offset_ms) / 1000.0) * f64::from(self.sample_rate.max(1));
        frames.round().max(1.0) as u64
    }

    #[must_use]
    pub fn clamp_dub_frame_for_guide(&self, guide_frame: u64, dub_frame: u64) -> u64 {
        let max_delta = self.max_offset_frames();
        let low = guide_frame.saturating_sub(max_delta);
        let high = guide_frame.saturating_add(max_delta).min(self.total_frames);
        dub_frame.clamp(low, high)
    }

    #[must_use]
    pub fn frame_to_ratio(&self, frame: u64) -> Option<f32> {
        let span = self.visible_span_frames();
        if span == 0 || frame < self.visible_start_frame || frame > self.visible_end_frame {
            return None;
        }
        let rel = frame.saturating_sub(self.visible_start_frame) as f64;
        Some((rel / span as f64).clamp(0.0, 1.0) as f32)
    }

    #[must_use]
    pub fn ratio_to_frame(&self, ratio: f32) -> u64 {
        let safe_ratio = if ratio.is_finite() {
            ratio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let span = self.visible_span_frames();
        let offset = (span as f64 * f64::from(safe_ratio)).round() as u64;
        self.visible_start_frame
            .saturating_add(offset)
            .min(self.total_frames)
    }

    fn snapshot(&self) -> VocalAlignHistorySnapshot {
        VocalAlignHistorySnapshot {
            revision: self.revision,
            time_tightness: self.time_tightness,
            pitch_tightness: self.pitch_tightness,
            formant_preserve: self.formant_preserve,
            max_offset_ms: self.max_offset_ms,
            anchors: self.anchors.clone(),
        }
    }

    fn push_undo_snapshot(&mut self) {
        let snap = self.snapshot();
        if self.undo_stack.len() >= MAX_HISTORY_DEPTH {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(snap);
        self.redo_stack.clear();
        self.revision = self.revision.saturating_add(1);
    }

    fn apply_snapshot(&mut self, snap: VocalAlignHistorySnapshot) {
        self.revision = snap.revision;
        self.time_tightness = snap.time_tightness;
        self.pitch_tightness = snap.pitch_tightness;
        self.formant_preserve = snap.formant_preserve;
        self.max_offset_ms = snap.max_offset_ms;
        self.anchors = snap.anchors;
        if let Some(selected) = self.selected_anchor_id
            && !self.anchors.iter().any(|anchor| anchor.id == selected)
        {
            self.selected_anchor_id = None;
        }
    }
}

pub fn apply_vocal_align_action(
    state: &mut VocalAlignUiState,
    action: VocalAlignAction,
) -> Result<VocalAlignActionEffect, VocalAlignStateError> {
    match action {
        VocalAlignAction::UpdateTimeTightness(value) => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            let clamped = clamp_unit_param(value, state.time_tightness);
            if (clamped - state.time_tightness).abs() > f32::EPSILON {
                state.push_undo_snapshot();
                state.time_tightness = clamped;
            }
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::UpdatePitchTightness(value) => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            let clamped = clamp_unit_param(value, state.pitch_tightness);
            if (clamped - state.pitch_tightness).abs() > f32::EPSILON {
                state.push_undo_snapshot();
                state.pitch_tightness = clamped;
            }
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::UpdateFormantPreserve(value) => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            let clamped = clamp_unit_param(value, state.formant_preserve);
            if (clamped - state.formant_preserve).abs() > f32::EPSILON {
                state.push_undo_snapshot();
                state.formant_preserve = clamped;
            }
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::UpdateMaxOffsetMs(value) => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            let clamped = clamp_max_offset_ms(value);
            if (clamped - state.max_offset_ms).abs() > f32::EPSILON {
                state.push_undo_snapshot();
                state.max_offset_ms = clamped;
                let max_delta = state.max_offset_frames();
                let total = state.total_frames;
                for anchor in &mut state.anchors {
                    let low = anchor.guide_frame.saturating_sub(max_delta);
                    let high = anchor.guide_frame.saturating_add(max_delta).min(total);
                    anchor.dub_frame = anchor.dub_frame.clamp(low, high);
                }
            }
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::ToggleRawOverlay(enabled) => {
            state.show_raw_overlay = enabled;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::ToggleStretchCurve(enabled) => {
            state.show_stretch_curve = enabled;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::TogglePitchCurve(enabled) => {
            state.show_pitch_curve = enabled;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::SetCompareMode(mode) => {
            state.compare_mode = mode;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::ToggleAbCompare => {
            state.compare_mode = state.compare_mode.toggled();
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::SelectDubTrack(index) => {
            if index >= state.dub_tracks.len() {
                return Err(VocalAlignStateError::InvalidDubTrackIndex {
                    index,
                    count: state.dub_tracks.len(),
                });
            }
            state.selected_dub_track = index;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::SetReadOnly(read_only) => {
            state.read_only = read_only;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::SetTheme(theme_id) => {
            state.theme_id = theme_id;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::AddTransientAnchor {
            dub_track_index,
            guide_frame,
            dub_frame,
        } => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            if dub_track_index >= state.dub_tracks.len() {
                return Err(VocalAlignStateError::InvalidDubTrackIndex {
                    index: dub_track_index,
                    count: state.dub_tracks.len(),
                });
            }
            let clamped_guide = guide_frame.min(state.total_frames);
            if state.anchors.iter().any(|existing| {
                existing.dub_track_index == dub_track_index && existing.guide_frame == clamped_guide
            }) {
                return Err(VocalAlignStateError::DuplicateAnchorPosition {
                    dub_track_index,
                    guide_frame: clamped_guide,
                });
            }
            let clamped_dub = state.clamp_dub_frame_for_guide(clamped_guide, dub_frame);
            state.push_undo_snapshot();
            let id = state.next_anchor_id;
            state.next_anchor_id = state.next_anchor_id.saturating_add(1);
            state.anchors.push(TransientAnchor {
                id,
                dub_track_index,
                guide_frame: clamped_guide,
                dub_frame: clamped_dub,
                locked: false,
            });
            state
                .anchors
                .sort_by_key(|anchor| (anchor.dub_track_index, anchor.guide_frame, anchor.id));
            state.selected_anchor_id = Some(id);
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::RemoveTransientAnchor { anchor_id } => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            let Some(pos) = state
                .anchors
                .iter()
                .position(|anchor| anchor.id == anchor_id)
            else {
                return Err(VocalAlignStateError::AnchorNotFound { anchor_id });
            };
            if state.anchors[pos].locked {
                return Err(VocalAlignStateError::AnchorLocked { anchor_id });
            }
            state.push_undo_snapshot();
            state.anchors.remove(pos);
            if state.selected_anchor_id == Some(anchor_id) {
                state.selected_anchor_id = None;
            }
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::SelectTransientAnchor(anchor_id) => {
            if let Some(id) = anchor_id
                && !state.anchors.iter().any(|anchor| anchor.id == id)
            {
                return Err(VocalAlignStateError::AnchorNotFound { anchor_id: id });
            }
            state.selected_anchor_id = anchor_id;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::DragTransientAnchor {
            anchor_id,
            new_dub_frame,
        } => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            let Some(pos) = state
                .anchors
                .iter()
                .position(|anchor| anchor.id == anchor_id)
            else {
                return Err(VocalAlignStateError::AnchorNotFound { anchor_id });
            };
            if state.anchors[pos].locked {
                return Err(VocalAlignStateError::AnchorLocked { anchor_id });
            }
            let guide_frame = state.anchors[pos].guide_frame;
            let clamped_dub = state.clamp_dub_frame_for_guide(guide_frame, new_dub_frame);
            if state.anchors[pos].dub_frame != clamped_dub {
                state.push_undo_snapshot();
                state.anchors[pos].dub_frame = clamped_dub;
            }
            state.selected_anchor_id = Some(anchor_id);
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::ToggleAnchorLock { anchor_id } => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            let Some(pos) = state
                .anchors
                .iter()
                .position(|anchor| anchor.id == anchor_id)
            else {
                return Err(VocalAlignStateError::AnchorNotFound { anchor_id });
            };
            state.push_undo_snapshot();
            state.anchors[pos].locked = !state.anchors[pos].locked;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::SetViewportRange {
            start_frame,
            end_frame,
        } => {
            let (start, end) = clamp_viewport_range(start_frame, end_frame, state.total_frames);
            state.visible_start_frame = start;
            state.visible_end_frame = end;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::ZoomViewport {
            factor,
            anchor_ratio,
        } => {
            if state.total_frames == 0 {
                return Ok(VocalAlignActionEffect::StateUpdated);
            }
            let safe_factor = if factor.is_finite() && factor > 0.0 {
                factor.clamp(0.1, 10.0)
            } else {
                1.0
            };
            let safe_anchor = if anchor_ratio.is_finite() {
                anchor_ratio.clamp(0.0, 1.0)
            } else {
                0.5
            };
            let current_span = state.visible_span_frames().max(1) as f64;
            let anchor_frame =
                state.visible_start_frame as f64 + current_span * f64::from(safe_anchor);
            let min_span = MIN_VISIBLE_FRAMES.min(state.total_frames).max(1) as f64;
            let target_span = (current_span / f64::from(safe_factor))
                .round()
                .clamp(min_span, state.total_frames as f64);
            let raw_start = (anchor_frame - target_span * f64::from(safe_anchor))
                .round()
                .max(0.0) as u64;
            let raw_end = raw_start.saturating_add(target_span as u64);
            let (start, end) = clamp_viewport_range(raw_start, raw_end, state.total_frames);
            state.visible_start_frame = start;
            state.visible_end_frame = end;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::ScrollViewport { delta_frames } => {
            if state.total_frames == 0 {
                return Ok(VocalAlignActionEffect::StateUpdated);
            }
            let span = state.visible_span_frames();
            let max_start = state.total_frames.saturating_sub(span);
            let next_start = if delta_frames >= 0 {
                state
                    .visible_start_frame
                    .saturating_add(delta_frames as u64)
                    .min(max_start)
            } else {
                state
                    .visible_start_frame
                    .saturating_sub(delta_frames.unsigned_abs())
            };
            let (start, end) = clamp_viewport_range(
                next_start,
                next_start.saturating_add(span),
                state.total_frames,
            );
            state.visible_start_frame = start;
            state.visible_end_frame = end;
            Ok(VocalAlignActionEffect::StateUpdated)
        }
        VocalAlignAction::TriggerAutoAlign => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            if state.dub_tracks.is_empty() {
                return Err(VocalAlignStateError::NoDubTracksLoaded);
            }
            Ok(VocalAlignActionEffect::AutoAlignRequested {
                time_tightness: state.time_tightness,
                pitch_tightness: state.pitch_tightness,
                formant_preserve: state.formant_preserve,
                max_offset_ms: state.max_offset_ms,
            })
        }
        VocalAlignAction::RequestApply => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            if state.dub_tracks.is_empty() {
                return Err(VocalAlignStateError::NoDubTracksLoaded);
            }
            Ok(VocalAlignActionEffect::ApplyCommitted(
                VocalAlignCommitPayload {
                    revision: state.revision,
                    time_tightness: state.time_tightness,
                    pitch_tightness: state.pitch_tightness,
                    formant_preserve: state.formant_preserve,
                    max_offset_ms: state.max_offset_ms,
                    anchors: state.anchors.clone(),
                },
            ))
        }
        VocalAlignAction::RequestUndo => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            let Some(prev) = state.undo_stack.pop() else {
                return Err(VocalAlignStateError::NoUndoAvailable);
            };
            let current = state.snapshot();
            state.redo_stack.push(current);
            state.apply_snapshot(prev);
            Ok(VocalAlignActionEffect::HistoryRestored(
                VocalAlignUndoPayload {
                    restored_revision: state.revision,
                    is_redo: false,
                    time_tightness: state.time_tightness,
                    pitch_tightness: state.pitch_tightness,
                    formant_preserve: state.formant_preserve,
                    max_offset_ms: state.max_offset_ms,
                    anchors: state.anchors.clone(),
                },
            ))
        }
        VocalAlignAction::RequestRedo => {
            if state.read_only {
                return Err(VocalAlignStateError::ReadOnlyMode);
            }
            let Some(next) = state.redo_stack.pop() else {
                return Err(VocalAlignStateError::NoRedoAvailable);
            };
            let current = state.snapshot();
            state.undo_stack.push(current);
            state.apply_snapshot(next);
            Ok(VocalAlignActionEffect::HistoryRestored(
                VocalAlignUndoPayload {
                    restored_revision: state.revision,
                    is_redo: true,
                    time_tightness: state.time_tightness,
                    pitch_tightness: state.pitch_tightness,
                    formant_preserve: state.formant_preserve,
                    max_offset_ms: state.max_offset_ms,
                    anchors: state.anchors.clone(),
                },
            ))
        }
    }
}

impl VocalAlignLayout {
    #[must_use]
    pub fn compute(viewport: Rect, dub_track_count: usize) -> Self {
        let width = viewport.size.x.max(360.0);
        let height = viewport.size.y.max(280.0);
        let root_rect = Rect::new(viewport.origin.x, viewport.origin.y, width, height);
        let pad = 12.0;
        let inner_x = root_rect.origin.x + pad;
        let inner_w = (width - pad * 2.0).max(320.0);

        let header_h = 36.0;
        let toolbar_h = 32.0;
        let controls_h = 44.0;
        let footer_h = 26.0;
        let gap = 8.0;

        let header_rect = Rect::new(inner_x, root_rect.origin.y + pad, inner_w, header_h);
        let toolbar_y = header_rect.origin.y + header_rect.size.y + 6.0;
        let toolbar_rect = Rect::new(inner_x, toolbar_y, inner_w, toolbar_h);

        let controls_y = toolbar_rect.origin.y + toolbar_rect.size.y + gap;
        let controls_rect = Rect::new(inner_x, controls_y, inner_w, controls_h);

        let footer_y = root_rect.origin.y + height - pad - footer_h;
        let footer_rect = Rect::new(inner_x, footer_y, inner_w, footer_h);

        let body_y = controls_rect.origin.y + controls_rect.size.y + gap;
        let body_h = (footer_rect.origin.y - body_y - gap).max(96.0);

        let guide_h = (body_h * 0.24).clamp(44.0, 84.0);
        let guide_lane_rect = Rect::new(inner_x, body_y, inner_w, guide_h);
        let guide_waveform_rect = Rect::new(
            guide_lane_rect.origin.x + 8.0,
            guide_lane_rect.origin.y + 20.0,
            (guide_lane_rect.size.x - 16.0).max(40.0),
            (guide_lane_rect.size.y - 24.0).max(18.0),
        );

        let dub_y = guide_lane_rect.origin.y + guide_lane_rect.size.y + gap;
        let dub_h = (footer_rect.origin.y - dub_y - gap).max(48.0);
        let dub_lanes_rect = Rect::new(inner_x, dub_y, inner_w, dub_h);

        let mut dub_strips = Vec::with_capacity(dub_track_count);
        if dub_track_count > 0 {
            let strip_gap = 6.0;
            let total_gaps = strip_gap * (dub_track_count.saturating_sub(1) as f32);
            let strip_h = ((dub_h - total_gaps) / dub_track_count as f32).max(38.0);
            for idx in 0..dub_track_count {
                let sy = dub_y + (strip_h + strip_gap) * idx as f32;
                let strip_rect = Rect::new(inner_x, sy, inner_w, strip_h);
                let strip_header_h = 18.0;
                let heatmap_h = 8.0;
                let header = Rect::new(
                    inner_x + 8.0,
                    sy + 2.0,
                    (inner_w - 16.0).max(40.0),
                    strip_header_h,
                );
                let wf_y = sy + strip_header_h + 2.0;
                let wf_h = (strip_h - strip_header_h - heatmap_h - 8.0).max(12.0);
                let waveform_rect =
                    Rect::new(inner_x + 8.0, wf_y, (inner_w - 16.0).max(40.0), wf_h);
                let heatmap_rect = Rect::new(
                    inner_x + 8.0,
                    wf_y + wf_h + 2.0,
                    (inner_w - 16.0).max(40.0),
                    heatmap_h,
                );
                dub_strips.push(DubStripLayout {
                    strip_rect,
                    header_rect: header,
                    waveform_rect,
                    heatmap_rect,
                });
            }
        }

        let btn_h = 26.0;
        let btn_y = toolbar_rect.origin.y + 3.0;
        let btn_gap = 6.0;
        let mut cursor = toolbar_rect.origin.x + 6.0;

        let btn_auto_align = Rect::new(cursor, btn_y, 76.0, btn_h);
        cursor += 76.0 + btn_gap;
        let btn_ab_toggle = Rect::new(cursor, btn_y, 96.0, btn_h);
        cursor += 96.0 + btn_gap;
        let btn_raw_overlay = Rect::new(cursor, btn_y, 74.0, btn_h);
        cursor += 74.0 + btn_gap;
        let btn_stretch_curve = Rect::new(cursor, btn_y, 74.0, btn_h);
        cursor += 74.0 + btn_gap;
        let btn_pitch_curve = Rect::new(cursor, btn_y, 74.0, btn_h);

        let right_edge = toolbar_rect.origin.x + toolbar_rect.size.x - 6.0;
        let btn_apply = Rect::new(right_edge - 76.0, btn_y, 76.0, btn_h);
        let btn_redo = Rect::new(btn_apply.origin.x - btn_gap - 54.0, btn_y, 54.0, btn_h);
        let btn_undo = Rect::new(btn_redo.origin.x - btn_gap - 54.0, btn_y, 54.0, btn_h);

        let slider_gap = 12.0;
        let slider_w = ((inner_w - slider_gap * 3.0 - 16.0) / 4.0).max(60.0);
        let slider_y = controls_rect.origin.y + 4.0;
        let slider_h = controls_rect.size.y - 8.0;
        let sx0 = controls_rect.origin.x + 8.0;
        let slider_time_tightness = Rect::new(sx0, slider_y, slider_w, slider_h);
        let slider_pitch_tightness =
            Rect::new(sx0 + (slider_w + slider_gap), slider_y, slider_w, slider_h);
        let slider_formant_preserve = Rect::new(
            sx0 + (slider_w + slider_gap) * 2.0,
            slider_y,
            slider_w,
            slider_h,
        );
        let slider_max_offset = Rect::new(
            sx0 + (slider_w + slider_gap) * 3.0,
            slider_y,
            slider_w,
            slider_h,
        );

        Self {
            root_rect,
            header_rect,
            toolbar_rect,
            controls_rect,
            guide_lane_rect,
            guide_waveform_rect,
            dub_lanes_rect,
            dub_strips,
            footer_rect,
            btn_auto_align,
            btn_ab_toggle,
            btn_raw_overlay,
            btn_stretch_curve,
            btn_pitch_curve,
            btn_apply,
            btn_undo,
            btn_redo,
            slider_time_tightness,
            slider_pitch_tightness,
            slider_formant_preserve,
            slider_max_offset,
        }
    }
}

#[must_use]
fn rect_contains(rect: Rect, point: Vec2) -> bool {
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
fn slider_ratio(rect: Rect, pointer_x: f32) -> f32 {
    if rect.size.x <= f32::EPSILON {
        return 0.0;
    }
    ((pointer_x - rect.origin.x) / rect.size.x).clamp(0.0, 1.0)
}

#[must_use]
pub fn hit_test_vocal_align(
    state: &VocalAlignUiState,
    viewport: Rect,
    pointer: Vec2,
) -> Option<VocalAlignAction> {
    let layout = VocalAlignLayout::compute(viewport, state.dub_tracks.len());

    if rect_contains(layout.btn_auto_align, pointer) {
        return Some(VocalAlignAction::TriggerAutoAlign);
    }
    if rect_contains(layout.btn_ab_toggle, pointer) {
        return Some(VocalAlignAction::ToggleAbCompare);
    }
    if rect_contains(layout.btn_raw_overlay, pointer) {
        return Some(VocalAlignAction::ToggleRawOverlay(!state.show_raw_overlay));
    }
    if rect_contains(layout.btn_stretch_curve, pointer) {
        return Some(VocalAlignAction::ToggleStretchCurve(
            !state.show_stretch_curve,
        ));
    }
    if rect_contains(layout.btn_pitch_curve, pointer) {
        return Some(VocalAlignAction::TogglePitchCurve(!state.show_pitch_curve));
    }
    if rect_contains(layout.btn_apply, pointer) {
        return Some(VocalAlignAction::RequestApply);
    }
    if rect_contains(layout.btn_undo, pointer) {
        return Some(VocalAlignAction::RequestUndo);
    }
    if rect_contains(layout.btn_redo, pointer) {
        return Some(VocalAlignAction::RequestRedo);
    }

    if rect_contains(layout.slider_time_tightness, pointer) {
        return Some(VocalAlignAction::UpdateTimeTightness(slider_ratio(
            layout.slider_time_tightness,
            pointer.x,
        )));
    }
    if rect_contains(layout.slider_pitch_tightness, pointer) {
        return Some(VocalAlignAction::UpdatePitchTightness(slider_ratio(
            layout.slider_pitch_tightness,
            pointer.x,
        )));
    }
    if rect_contains(layout.slider_formant_preserve, pointer) {
        return Some(VocalAlignAction::UpdateFormantPreserve(slider_ratio(
            layout.slider_formant_preserve,
            pointer.x,
        )));
    }
    if rect_contains(layout.slider_max_offset, pointer) {
        let ratio = slider_ratio(layout.slider_max_offset, pointer.x);
        let value_ms = MAX_OFFSET_MS_MIN + ratio * (MAX_OFFSET_MS_MAX - MAX_OFFSET_MS_MIN);
        return Some(VocalAlignAction::UpdateMaxOffsetMs(value_ms));
    }

    for (strip_idx, strip) in layout.dub_strips.iter().enumerate() {
        if !rect_contains(strip.strip_rect, pointer) {
            continue;
        }
        let wf = strip.waveform_rect;
        for anchor in state
            .anchors
            .iter()
            .filter(|anchor| anchor.dub_track_index == strip_idx)
        {
            if let Some(ratio) = state.frame_to_ratio(anchor.dub_frame) {
                let ax = wf.origin.x + wf.size.x * ratio;
                let ay = wf.origin.y + wf.size.y * 0.5;
                let dx = pointer.x - ax;
                let dy = pointer.y - ay;
                if dx * dx + dy * dy <= ANCHOR_HIT_RADIUS_PX * ANCHOR_HIT_RADIUS_PX {
                    return Some(VocalAlignAction::SelectTransientAnchor(Some(anchor.id)));
                }
            }
        }
        if rect_contains(wf, pointer) {
            return Some(VocalAlignAction::SelectDubTrack(strip_idx));
        }
    }

    None
}
