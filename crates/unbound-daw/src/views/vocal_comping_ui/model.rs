use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::Draw2dCommand;

pub const VOCAL_COMPING_MAX_PRIMITIVES: usize = 950;
pub const BOUNDARY_HIT_TOLERANCE_PX: f32 = 12.0;
pub const MAX_VISIBLE_TAKE_LANES: usize = 6;
pub const MAX_VISIBLE_CROSSFADES: usize = 16;
pub const MAX_VISIBLE_CLEAN_MARKERS: usize = 32;
pub const AUDITION_MODE_COUNT: usize = 5;
pub const MIN_CLEAN_GAIN_DB: f32 = -48.0;
pub const MAX_CLEAN_GAIN_DB: f32 = 6.0;
pub const MIN_VIEWPORT_W: f32 = 360.0;
pub const MIN_VIEWPORT_H: f32 = 240.0;
pub const MAX_VIEWPORT_W: f32 = 7680.0;
pub const MAX_VIEWPORT_H: f32 = 4320.0;

#[derive(Debug, Clone, PartialEq)]
pub struct VocalTakeLaneVm {
    pub lane_index: usize,
    pub label: String,
    pub peaks: Vec<(f32, f32)>,
    pub muted: bool,
    pub selected: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalSwipeRegionVm {
    pub region_id: u64,
    pub take_lane_index: usize,
    pub start_ratio: f32,
    pub end_ratio: f32,
    pub left_fade_ratio: f32,
    pub right_fade_ratio: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalCleanMarkerVm {
    pub segment_id: u64,
    pub is_sibilance: bool,
    pub start_ratio: f32,
    pub end_ratio: f32,
    pub gain_db: f32,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct VocalCompingCanvasInput {
    pub group_name: String,
    pub linked_tracks_count: usize,
    pub audition_mode_index: usize,
    pub take_lanes: Vec<VocalTakeLaneVm>,
    pub active_regions: Vec<VocalSwipeRegionVm>,
    pub clean_markers: Vec<VocalCleanMarkerVm>,
    pub visible_start_frame: u64,
    pub visible_end_frame: u64,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum VocalCompingUiAction {
    SwipeRange {
        take_lane_index: usize,
        start_ratio: f32,
        end_ratio: f32,
    },
    DragBoundary {
        region_id: u64,
        is_right_edge: bool,
        new_ratio: f32,
    },
    AdjustSegmentGain {
        segment_id: u64,
        new_gain_db: f32,
    },
    ToggleSegmentBypass {
        segment_id: u64,
    },
    SwitchAuditionMode(usize),
    Undo,
    Redo,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Draw2dList {
    pub commands: Vec<Draw2dCommand>,
}

impl Draw2dList {
    #[must_use]
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            commands: Vec::with_capacity(cap.min(VOCAL_COMPING_MAX_PRIMITIVES)),
        }
    }

    pub fn push_checked(&mut self, cmd: Draw2dCommand) -> bool {
        if self.commands.len() >= VOCAL_COMPING_MAX_PRIMITIVES {
            return false;
        }
        self.commands.push(cmd);
        true
    }

    #[must_use]
    pub fn primitive_count(&self) -> usize {
        self.commands.len()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VocalCompingRenderStats {
    pub total_primitives: usize,
    pub rendered_lanes: usize,
    pub rendered_regions: usize,
    pub rendered_crossfades: usize,
    pub rendered_markers: usize,
    pub truncated_by_budget: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VocalCompingLayout {
    pub viewport: Rect,
    pub header_rect: Rect,
    pub comp_track_rect: Rect,
    pub lanes_area_rect: Rect,
    pub clean_lane_rect: Rect,
    pub footer_rect: Rect,
    pub track_header_width: f32,
    pub timeline_x: f32,
    pub timeline_width: f32,
    pub lane_height: f32,
    pub visible_lane_count: usize,
    pub undo_btn_rect: Rect,
    pub redo_btn_rect: Rect,
    pub audition_btn_rects: [Rect; AUDITION_MODE_COUNT],
}

impl VocalCompingLayout {
    #[must_use]
    pub fn from_viewport(raw_viewport: Rect, lane_count: usize) -> Self {
        let x = sanitize_coord(raw_viewport.origin.x);
        let y = sanitize_coord(raw_viewport.origin.y);
        let w = sanitize_size(raw_viewport.size.x, MIN_VIEWPORT_W, MAX_VIEWPORT_W);
        let h = sanitize_size(raw_viewport.size.y, MIN_VIEWPORT_H, MAX_VIEWPORT_H);
        let viewport = Rect::new(x, y, w, h);

        let pad = 8.0_f32;
        let inner_x = x + pad;
        let inner_w = (w - pad * 2.0).max(200.0);
        let header_h = 38.0_f32;
        let footer_h = 22.0_f32;
        let gap = 5.0_f32;

        let header_rect = Rect::new(inner_x, y + pad, inner_w, header_h);
        let footer_rect = Rect::new(inner_x, y + h - pad - footer_h, inner_w, footer_h);

        let body_top = header_rect.origin.y + header_rect.size.y + gap;
        let body_bottom = (footer_rect.origin.y - gap).max(body_top + 120.0);
        let body_h = (body_bottom - body_top).max(120.0);

        let comp_h = (body_h * 0.16).clamp(30.0, 48.0);
        let clean_h = (body_h * 0.16).clamp(30.0, 50.0);
        let lanes_h = (body_h - comp_h - clean_h - gap * 2.0).max(60.0);

        let comp_track_rect = Rect::new(inner_x, body_top, inner_w, comp_h);
        let lanes_area_rect = Rect::new(inner_x, body_top + comp_h + gap, inner_w, lanes_h);
        let clean_lane_rect = Rect::new(
            inner_x,
            lanes_area_rect.origin.y + lanes_area_rect.size.y + gap,
            inner_w,
            clean_h,
        );

        let track_header_width = (inner_w * 0.16).clamp(76.0, 132.0);
        let timeline_x = inner_x + track_header_width + 6.0;
        let timeline_width = (inner_w - track_header_width - 12.0).max(120.0);

        let visible_lane_count = lane_count.clamp(1, MAX_VISIBLE_TAKE_LANES);
        let lane_height = (lanes_h / visible_lane_count as f32).max(16.0);

        let btn_h = 24.0_f32;
        let btn_y = header_rect.origin.y + (header_h - btn_h) * 0.5;
        let action_btn_w = if inner_w < 680.0 { 42.0 } else { 50.0 };
        let redo_btn_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - action_btn_w - 6.0,
            btn_y,
            action_btn_w,
            btn_h,
        );
        let undo_btn_rect = Rect::new(
            redo_btn_rect.origin.x - action_btn_w - 4.0,
            btn_y,
            action_btn_w,
            btn_h,
        );

        let mode_btn_w = if inner_w < 780.0 { 52.0 } else { 64.0 };
        let mode_gap = 4.0_f32;
        let total_mode_w =
            mode_btn_w * AUDITION_MODE_COUNT as f32 + mode_gap * (AUDITION_MODE_COUNT - 1) as f32;
        let modes_start_x =
            (undo_btn_rect.origin.x - 10.0 - total_mode_w).max(header_rect.origin.x + 150.0);

        let mut audition_btn_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); AUDITION_MODE_COUNT];
        for (idx, slot) in audition_btn_rects.iter_mut().enumerate() {
            let bx = modes_start_x + idx as f32 * (mode_btn_w + mode_gap);
            *slot = Rect::new(bx, btn_y, mode_btn_w, btn_h);
        }

        Self {
            viewport,
            header_rect,
            comp_track_rect,
            lanes_area_rect,
            clean_lane_rect,
            footer_rect,
            track_header_width,
            timeline_x,
            timeline_width,
            lane_height,
            visible_lane_count,
            undo_btn_rect,
            redo_btn_rect,
            audition_btn_rects,
        }
    }

    #[must_use]
    pub fn lane_rect(&self, visible_idx: usize) -> Rect {
        let clamped = visible_idx.min(self.visible_lane_count.saturating_sub(1));
        Rect::new(
            self.lanes_area_rect.origin.x,
            self.lanes_area_rect.origin.y + clamped as f32 * self.lane_height,
            self.lanes_area_rect.size.x,
            self.lane_height,
        )
    }

    #[must_use]
    pub fn ratio_to_x(&self, ratio: f32) -> f32 {
        self.timeline_x + sanitize_ratio(ratio) * self.timeline_width
    }

    #[must_use]
    pub fn x_to_ratio(&self, x: f32) -> f32 {
        if !x.is_finite() || self.timeline_width <= 0.0 {
            return 0.0;
        }
        ((x - self.timeline_x) / self.timeline_width).clamp(0.0, 1.0)
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, point: Vec2) -> bool {
    if !point.x.is_finite() || !point.y.is_finite() {
        return false;
    }
    point.x >= rect.origin.x
        && point.x <= rect.origin.x + rect.size.x
        && point.y >= rect.origin.y
        && point.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn sanitize_ratio(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

#[must_use]
pub fn sanitize_gain_db(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(MIN_CLEAN_GAIN_DB, MAX_CLEAN_GAIN_DB)
    } else {
        0.0
    }
}

fn sanitize_coord(value: f32) -> f32 {
    if value.is_finite() {
        value.clamp(-4096.0, 4096.0)
    } else {
        0.0
    }
}

fn sanitize_size(value: f32, min_v: f32, max_v: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min_v, max_v)
    } else {
        min_v
    }
}

#[must_use]
pub fn demo_full_load_input() -> VocalCompingCanvasInput {
    let mut take_lanes = Vec::with_capacity(MAX_VISIBLE_TAKE_LANES);
    for lane_idx in 0..MAX_VISIBLE_TAKE_LANES {
        let mut peaks = Vec::with_capacity(24);
        for bin in 0..24_usize {
            let phase = (lane_idx * 7 + bin * 3) as f32 * 0.41;
            let amp = (phase.sin().abs() * 0.65 + 0.2).clamp(0.1, 0.92);
            peaks.push((-amp * 0.92, amp));
        }
        take_lanes.push(VocalTakeLaneVm {
            lane_index: lane_idx,
            label: format!("主唱录音 {}", lane_idx + 1),
            peaks,
            muted: lane_idx == 5,
            selected: lane_idx == 0,
        });
    }

    let mut active_regions = Vec::with_capacity(MAX_VISIBLE_CROSSFADES);
    let step = 1.0_f32 / MAX_VISIBLE_CROSSFADES as f32;
    for idx in 0..MAX_VISIBLE_CROSSFADES {
        let start = idx as f32 * step;
        let end = ((idx + 1) as f32 * step).min(1.0);
        let fade = (step * 0.18).min(0.03);
        active_regions.push(VocalSwipeRegionVm {
            region_id: (idx + 1) as u64,
            take_lane_index: idx % MAX_VISIBLE_TAKE_LANES,
            start_ratio: start,
            end_ratio: end,
            left_fade_ratio: if idx == 0 { 0.0 } else { fade },
            right_fade_ratio: if idx + 1 == MAX_VISIBLE_CROSSFADES {
                0.0
            } else {
                fade
            },
        });
    }

    let mut clean_markers = Vec::with_capacity(MAX_VISIBLE_CLEAN_MARKERS);
    let marker_step = 1.0_f32 / MAX_VISIBLE_CLEAN_MARKERS as f32;
    for idx in 0..MAX_VISIBLE_CLEAN_MARKERS {
        let is_sibilance = idx % 2 == 1;
        let start = idx as f32 * marker_step + 0.004;
        let end = (start + marker_step * 0.58).min(1.0);
        clean_markers.push(VocalCleanMarkerVm {
            segment_id: 100 + idx as u64,
            is_sibilance,
            start_ratio: start,
            end_ratio: end,
            gain_db: if is_sibilance { -6.0 } else { -12.0 },
            bypassed: idx % 9 == 0,
        });
    }

    VocalCompingCanvasInput {
        group_name: "副歌主唱编组".to_owned(),
        linked_tracks_count: 3,
        audition_mode_index: 0,
        take_lanes,
        active_regions,
        clean_markers,
        visible_start_frame: 0,
        visible_end_frame: 48_000 * 8,
        can_undo: true,
        can_redo: true,
    }
}
