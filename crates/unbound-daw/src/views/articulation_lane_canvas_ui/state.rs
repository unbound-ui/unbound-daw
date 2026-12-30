use std::collections::BTreeSet;

use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::articulation_lane_canvas_ui::copy::{
    COPY_ARTIC_LEGATO, COPY_ARTIC_MARCATO, COPY_ARTIC_PIZZICATO, COPY_ARTIC_SORDINO,
    COPY_ARTIC_SPICCATO, COPY_ARTIC_STACCATO, COPY_ARTIC_SUSTAIN, COPY_ARTIC_TREMOLO,
    COPY_GROUP_BOWING, COPY_GROUP_MUTE, COPY_GROUP_ORNAMENT, COPY_PRESET_STRINGS_ENSEMBLE,
};

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const ARTICULATION_LANE_MAX_PRIMITIVES: usize = 1300;
pub const MAX_TOOLBAR_PRIMITIVES: usize = 140;
pub const MAX_SWIMLANES_PRIMITIVES: usize = 660;
pub const MAX_DYNAMIC_CURVE_PRIMITIVES: usize = 460;
pub const MAX_MUTUAL_EXCLUSION_GROUPS: usize = 8;
pub const DEFAULT_TICKS_PER_BEAT: u64 = 960;
pub const DEFAULT_BEATS_PER_BAR: u64 = 4;
pub const DEFAULT_TICKS_PER_BAR: u64 = DEFAULT_TICKS_PER_BEAT * DEFAULT_BEATS_PER_BAR;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum ArticulationLaneMode {
    ArticulationOnly,
    DynamicsOnly,
    #[default]
    LinkedOverlay,
}

impl ArticulationLaneMode {
    pub const ALL: [Self; 3] = [
        Self::ArticulationOnly,
        Self::DynamicsOnly,
        Self::LinkedOverlay,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ArticulationKind {
    Direction,
    Attribute,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum DynamicCurveLayer {
    #[default]
    Cc1Modulation,
    Cc11Expression,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SwimlaneGroupVm {
    pub group_id: u8,
    pub name: String,
    pub color_index: usize,
    pub collapsed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationSpanVm {
    pub id: u32,
    pub group_id: u8,
    pub kind: ArticulationKind,
    pub label: String,
    pub keyswitch_label: String,
    pub channel_one_based: u8,
    pub start_tick: u64,
    pub end_tick: u64,
    pub lookahead_ms: f32,
    pub lookahead_ticks: u64,
    pub is_clamped: bool,
    pub is_legato_overlap: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DynamicCurvePointVm {
    pub tick: u64,
    pub value: u8,
    pub slope: f32,
}

impl DynamicCurvePointVm {
    #[must_use]
    pub const fn new(tick: u64, value: u8, slope: f32) -> Self {
        let clamped_val = if value > 127 { 127 } else { value };
        Self {
            tick,
            value: clamped_val,
            slope,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DragTarget {
    ArticulationStart(u32),
    ArticulationEnd(u32),
    DynamicNode {
        layer: DynamicCurveLayer,
        index: usize,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum ArticulationLaneEvent {
    SelectLaneMode(ArticulationLaneMode),
    SetGroupFilter(Option<u8>),
    ToggleGroupCollapse(u8),
    ToggleLookaheadMarkers(bool),
    CycleQuantizeGrid,
    SetZoom(f32),
    SelectArticulation(Option<u32>),
    DragArticulationBoundary {
        span_id: u32,
        is_end: bool,
        tick: u64,
    },
    SelectDynamicLayer(DynamicCurveLayer),
    DragDynamicNode {
        layer: DynamicCurveLayer,
        index: usize,
        tick: u64,
        value: u8,
    },
    AddDynamicNode {
        layer: DynamicCurveLayer,
        tick: u64,
        value: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ArticulationLaneRenderStats {
    pub total_primitives: usize,
    pub toolbar_primitives: usize,
    pub swimlanes_primitives: usize,
    pub dynamic_curve_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ArticulationLaneCanvasState {
    pub map_name: String,
    pub mode: ArticulationLaneMode,
    pub group_filter: Option<u8>,
    pub show_lookahead_markers: bool,
    pub quantize_divisor: u16,
    pub zoom: f32,
    pub visible_start_tick: u64,
    pub visible_end_tick: u64,
    pub playhead_tick: u64,
    pub active_dynamic_layer: DynamicCurveLayer,
    pub selected_span_ids: BTreeSet<u32>,
    pub hovered_span_id: Option<u32>,
    pub selected_dynamic_node: Option<(DynamicCurveLayer, usize)>,
    pub dragging: Option<DragTarget>,
    pub groups: Vec<SwimlaneGroupVm>,
    pub spans: Vec<ArticulationSpanVm>,
    pub cc1_points: Vec<DynamicCurvePointVm>,
    pub cc11_points: Vec<DynamicCurvePointVm>,
}

impl ArticulationLaneCanvasState {
    #[must_use]
    pub fn orchestral_strings_demo(mode: ArticulationLaneMode) -> Self {
        let mut selected = BTreeSet::new();
        selected.insert(2);
        Self {
            map_name: COPY_PRESET_STRINGS_ENSEMBLE.to_string(),
            mode,
            group_filter: None,
            show_lookahead_markers: true,
            quantize_divisor: 16,
            zoom: 1.0,
            visible_start_tick: 0,
            visible_end_tick: DEFAULT_TICKS_PER_BAR * 8,
            playhead_tick: DEFAULT_TICKS_PER_BAR * 3 + DEFAULT_TICKS_PER_BEAT * 2,
            active_dynamic_layer: DynamicCurveLayer::Cc1Modulation,
            selected_span_ids: selected,
            hovered_span_id: Some(2),
            selected_dynamic_node: Some((DynamicCurveLayer::Cc1Modulation, 3)),
            dragging: None,
            groups: vec![
                SwimlaneGroupVm {
                    group_id: 0,
                    name: COPY_GROUP_BOWING.to_string(),
                    color_index: 0,
                    collapsed: false,
                },
                SwimlaneGroupVm {
                    group_id: 1,
                    name: COPY_GROUP_ORNAMENT.to_string(),
                    color_index: 2,
                    collapsed: false,
                },
                SwimlaneGroupVm {
                    group_id: 2,
                    name: COPY_GROUP_MUTE.to_string(),
                    color_index: 3,
                    collapsed: false,
                },
            ],
            spans: vec![
                ArticulationSpanVm {
                    id: 1,
                    group_id: 0,
                    kind: ArticulationKind::Direction,
                    label: COPY_ARTIC_SUSTAIN.to_string(),
                    keyswitch_label: "C0".to_string(),
                    channel_one_based: 1,
                    start_tick: 120,
                    end_tick: DEFAULT_TICKS_PER_BAR * 2,
                    lookahead_ms: 90.0,
                    lookahead_ticks: 240,
                    is_clamped: true,
                    is_legato_overlap: false,
                },
                ArticulationSpanVm {
                    id: 2,
                    group_id: 0,
                    kind: ArticulationKind::Direction,
                    label: COPY_ARTIC_LEGATO.to_string(),
                    keyswitch_label: "C#0".to_string(),
                    channel_one_based: 1,
                    start_tick: DEFAULT_TICKS_PER_BAR * 2,
                    end_tick: DEFAULT_TICKS_PER_BAR * 5,
                    lookahead_ms: 85.0,
                    lookahead_ticks: 360,
                    is_clamped: false,
                    is_legato_overlap: true,
                },
                ArticulationSpanVm {
                    id: 3,
                    group_id: 0,
                    kind: ArticulationKind::Direction,
                    label: COPY_ARTIC_TREMOLO.to_string(),
                    keyswitch_label: "D#0".to_string(),
                    channel_one_based: 1,
                    start_tick: DEFAULT_TICKS_PER_BAR * 5,
                    end_tick: DEFAULT_TICKS_PER_BAR * 7 + DEFAULT_TICKS_PER_BEAT * 2,
                    lookahead_ms: 45.0,
                    lookahead_ticks: 190,
                    is_clamped: false,
                    is_legato_overlap: false,
                },
                ArticulationSpanVm {
                    id: 4,
                    group_id: 1,
                    kind: ArticulationKind::Attribute,
                    label: COPY_ARTIC_SPICCATO.to_string(),
                    keyswitch_label: "D0".to_string(),
                    channel_one_based: 1,
                    start_tick: DEFAULT_TICKS_PER_BAR + DEFAULT_TICKS_PER_BEAT * 2,
                    end_tick: DEFAULT_TICKS_PER_BAR + DEFAULT_TICKS_PER_BEAT * 3,
                    lookahead_ms: 20.0,
                    lookahead_ticks: 96,
                    is_clamped: false,
                    is_legato_overlap: false,
                },
                ArticulationSpanVm {
                    id: 5,
                    group_id: 1,
                    kind: ArticulationKind::Attribute,
                    label: COPY_ARTIC_STACCATO.to_string(),
                    keyswitch_label: "E0".to_string(),
                    channel_one_based: 1,
                    start_tick: DEFAULT_TICKS_PER_BAR * 3 + DEFAULT_TICKS_PER_BEAT,
                    end_tick: DEFAULT_TICKS_PER_BAR * 3 + DEFAULT_TICKS_PER_BEAT * 2,
                    lookahead_ms: 18.0,
                    lookahead_ticks: 84,
                    is_clamped: false,
                    is_legato_overlap: false,
                },
                ArticulationSpanVm {
                    id: 6,
                    group_id: 1,
                    kind: ArticulationKind::Attribute,
                    label: COPY_ARTIC_PIZZICATO.to_string(),
                    keyswitch_label: "F0".to_string(),
                    channel_one_based: 2,
                    start_tick: DEFAULT_TICKS_PER_BAR * 4 + DEFAULT_TICKS_PER_BEAT * 2,
                    end_tick: DEFAULT_TICKS_PER_BAR * 4 + DEFAULT_TICKS_PER_BEAT * 3,
                    lookahead_ms: 24.0,
                    lookahead_ticks: 110,
                    is_clamped: false,
                    is_legato_overlap: false,
                },
                ArticulationSpanVm {
                    id: 7,
                    group_id: 1,
                    kind: ArticulationKind::Attribute,
                    label: COPY_ARTIC_MARCATO.to_string(),
                    keyswitch_label: "F#0".to_string(),
                    channel_one_based: 1,
                    start_tick: DEFAULT_TICKS_PER_BAR * 6 + DEFAULT_TICKS_PER_BEAT,
                    end_tick: DEFAULT_TICKS_PER_BAR * 6 + DEFAULT_TICKS_PER_BEAT * 2,
                    lookahead_ms: 30.0,
                    lookahead_ticks: 130,
                    is_clamped: false,
                    is_legato_overlap: false,
                },
                ArticulationSpanVm {
                    id: 8,
                    group_id: 2,
                    kind: ArticulationKind::Direction,
                    label: COPY_ARTIC_SORDINO.to_string(),
                    keyswitch_label: "G0".to_string(),
                    channel_one_based: 1,
                    start_tick: DEFAULT_TICKS_PER_BAR * 2 + DEFAULT_TICKS_PER_BEAT * 2,
                    end_tick: DEFAULT_TICKS_PER_BAR * 6,
                    lookahead_ms: 35.0,
                    lookahead_ticks: 150,
                    is_clamped: false,
                    is_legato_overlap: false,
                },
            ],
            cc1_points: vec![
                DynamicCurvePointVm::new(0, 34, 0.0),
                DynamicCurvePointVm::new(DEFAULT_TICKS_PER_BAR, 58, 0.15),
                DynamicCurvePointVm::new(DEFAULT_TICKS_PER_BAR * 2, 74, 0.2),
                DynamicCurvePointVm::new(
                    DEFAULT_TICKS_PER_BAR * 3 + DEFAULT_TICKS_PER_BEAT * 2,
                    96,
                    0.0,
                ),
                DynamicCurvePointVm::new(DEFAULT_TICKS_PER_BAR * 5, 114, -0.1),
                DynamicCurvePointVm::new(
                    DEFAULT_TICKS_PER_BAR * 6 + DEFAULT_TICKS_PER_BEAT * 2,
                    82,
                    -0.2,
                ),
                DynamicCurvePointVm::new(DEFAULT_TICKS_PER_BAR * 8, 46, 0.0),
            ],
            cc11_points: vec![
                DynamicCurvePointVm::new(0, 48, 0.0),
                DynamicCurvePointVm::new(
                    DEFAULT_TICKS_PER_BAR + DEFAULT_TICKS_PER_BEAT * 2,
                    68,
                    0.0,
                ),
                DynamicCurvePointVm::new(
                    DEFAULT_TICKS_PER_BAR * 2 + DEFAULT_TICKS_PER_BEAT * 2,
                    60,
                    0.0,
                ),
                DynamicCurvePointVm::new(DEFAULT_TICKS_PER_BAR * 4, 88, 0.0),
                DynamicCurvePointVm::new(
                    DEFAULT_TICKS_PER_BAR * 5 + DEFAULT_TICKS_PER_BEAT * 2,
                    102,
                    0.0,
                ),
                DynamicCurvePointVm::new(DEFAULT_TICKS_PER_BAR * 7, 72, 0.0),
                DynamicCurvePointVm::new(DEFAULT_TICKS_PER_BAR * 8, 54, 0.0),
            ],
        }
    }

    #[must_use]
    pub fn visible_groups(&self) -> Vec<&SwimlaneGroupVm> {
        self.groups
            .iter()
            .filter(|g| self.group_filter.is_none_or(|fid| fid == g.group_id))
            .collect()
    }

    #[must_use]
    pub fn clamped_warning_count(&self) -> usize {
        self.spans.iter().filter(|s| s.is_clamped).count()
    }

    #[must_use]
    pub fn sample_curve_at_tick(&self, layer: DynamicCurveLayer, tick: u64) -> u8 {
        let pts = match layer {
            DynamicCurveLayer::Cc1Modulation => &self.cc1_points,
            DynamicCurveLayer::Cc11Expression => &self.cc11_points,
        };
        sample_dynamic_points(pts, tick)
    }
}

#[must_use]
pub fn sample_dynamic_points(points: &[DynamicCurvePointVm], tick: u64) -> u8 {
    let Some(first) = points.first() else {
        return 64;
    };
    if tick <= first.tick || points.len() == 1 {
        return first.value;
    }
    for pair in points.windows(2) {
        let a = pair[0];
        let b = pair[1];
        if tick <= b.tick {
            let span = b.tick.saturating_sub(a.tick);
            if span == 0 {
                return b.value;
            }
            let t = (tick.saturating_sub(a.tick) as f64) / (span as f64);
            let v = f64::from(a.value) + (f64::from(b.value) - f64::from(a.value)) * t;
            return v.round().clamp(0.0, 127.0) as u8;
        }
    }
    points.last().map_or(64, |p| p.value)
}

pub fn apply_articulation_lane_event(
    state: &mut ArticulationLaneCanvasState,
    event: &ArticulationLaneEvent,
) {
    match event {
        ArticulationLaneEvent::SelectLaneMode(mode) => {
            state.mode = *mode;
            state.dragging = None;
        }
        ArticulationLaneEvent::SetGroupFilter(filter) => {
            state.group_filter = *filter;
        }
        ArticulationLaneEvent::ToggleGroupCollapse(group_id) => {
            if let Some(group) = state.groups.iter_mut().find(|g| g.group_id == *group_id) {
                group.collapsed = !group.collapsed;
            }
        }
        ArticulationLaneEvent::ToggleLookaheadMarkers(enabled) => {
            state.show_lookahead_markers = *enabled;
        }
        ArticulationLaneEvent::CycleQuantizeGrid => {
            state.quantize_divisor = match state.quantize_divisor {
                4 => 8,
                8 => 16,
                16 => 32,
                _ => 4,
            };
        }
        ArticulationLaneEvent::SetZoom(zoom) => {
            if zoom.is_finite() {
                state.zoom = zoom.clamp(0.25, 4.0);
            }
        }
        ArticulationLaneEvent::SelectArticulation(span_id) => {
            state.selected_span_ids.clear();
            if let Some(id) = span_id {
                state.selected_span_ids.insert(*id);
                state.hovered_span_id = Some(*id);
            } else {
                state.hovered_span_id = None;
            }
        }
        ArticulationLaneEvent::DragArticulationBoundary {
            span_id,
            is_end,
            tick,
        } => {
            let min_len = (DEFAULT_TICKS_PER_BEAT / 4).max(120);
            if let Some(span) = state.spans.iter_mut().find(|s| s.id == *span_id) {
                if *is_end {
                    let min_end = span.start_tick.saturating_add(min_len);
                    span.end_tick = (*tick).max(min_end).min(state.visible_end_tick);
                } else {
                    let max_start = span.end_tick.saturating_sub(min_len);
                    span.start_tick = (*tick).min(max_start);
                    span.is_clamped = span.start_tick < span.lookahead_ticks;
                }
            }
        }
        ArticulationLaneEvent::SelectDynamicLayer(layer) => {
            state.active_dynamic_layer = *layer;
        }
        ArticulationLaneEvent::DragDynamicNode {
            layer,
            index,
            tick,
            value,
        } => {
            let points = match layer {
                DynamicCurveLayer::Cc1Modulation => &mut state.cc1_points,
                DynamicCurveLayer::Cc11Expression => &mut state.cc11_points,
            };
            if let Some(pt) = points.get_mut(*index) {
                pt.tick = (*tick).clamp(state.visible_start_tick, state.visible_end_tick);
                pt.value = (*value).min(127);
            }
            points.sort_by_key(|p| p.tick);
        }
        ArticulationLaneEvent::AddDynamicNode { layer, tick, value } => {
            let points = match layer {
                DynamicCurveLayer::Cc1Modulation => &mut state.cc1_points,
                DynamicCurveLayer::Cc11Expression => &mut state.cc11_points,
            };
            if points.len() < 48 {
                let clamped_tick = (*tick).clamp(state.visible_start_tick, state.visible_end_tick);
                points.push(DynamicCurvePointVm::new(
                    clamped_tick,
                    (*value).min(127),
                    0.0,
                ));
                points.sort_by_key(|p| p.tick);
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct ArticulationLaneLayoutMetrics {
    pub root_rect: Rect,
    pub toolbar_rect: Rect,
    pub mode_pill_rects: [Rect; 3],
    pub filter_all_rect: Rect,
    pub filter_group_rects: Vec<(u8, Rect)>,
    pub lookahead_toggle_rect: Rect,
    pub quantize_badge_rect: Rect,
    pub zoom_badge_rect: Rect,
    pub map_badge_rect: Rect,
    pub swimlanes_outer_rect: Option<Rect>,
    pub swimlanes_header_rect: Option<Rect>,
    pub swimlanes_plot_rect: Option<Rect>,
    pub group_row_rects: Vec<(u8, Rect, Rect)>,
    pub dynamics_outer_rect: Option<Rect>,
    pub dynamics_header_rect: Option<Rect>,
    pub dynamics_plot_rect: Option<Rect>,
    pub cc1_toggle_rect: Option<Rect>,
    pub cc11_toggle_rect: Option<Rect>,
    pub footer_rect: Rect,
}

impl ArticulationLaneLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect, state: &ArticulationLaneCanvasState) -> Self {
        let pad = 8.0;
        let inner_x = rect.origin.x + pad;
        let inner_y = rect.origin.y + pad;
        let inner_w = (rect.size.x - pad * 2.0).max(460.0);
        let inner_h = (rect.size.y - pad * 2.0).max(260.0);

        let toolbar_h = 46.0;
        let footer_h = 26.0;
        let gap = 6.0;
        let toolbar_rect = Rect::new(inner_x, inner_y, inner_w, toolbar_h);
        let footer_rect = Rect::new(inner_x, inner_y + inner_h - footer_h, inner_w, footer_h);

        let map_badge_w = if inner_w >= 1120.0 { 164.0 } else { 132.0 };
        let map_badge_rect = Rect::new(inner_x + 12.0, inner_y + 9.0, map_badge_w, 28.0);

        let pill_w = if inner_w >= 1120.0 { 84.0 } else { 72.0 };
        let pill_gap = 6.0;
        let mode_start_x = map_badge_rect.origin.x + map_badge_rect.size.x + 10.0;
        let mode_pill_rects = [
            Rect::new(mode_start_x, inner_y + 9.0, pill_w, 28.0),
            Rect::new(
                mode_start_x + pill_w + pill_gap,
                inner_y + 9.0,
                pill_w,
                28.0,
            ),
            Rect::new(
                mode_start_x + (pill_w + pill_gap) * 2.0,
                inner_y + 9.0,
                pill_w,
                28.0,
            ),
        ];

        let filter_start_x = mode_pill_rects[2].origin.x + mode_pill_rects[2].size.x + 12.0;
        let all_w = if inner_w >= 1120.0 { 76.0 } else { 64.0 };
        let filter_all_rect = Rect::new(filter_start_x, inner_y + 9.0, all_w, 28.0);

        let right_edge = inner_x + inner_w - 10.0;
        let zoom_w = 74.0;
        let quant_w = 76.0;
        let lookahead_w = if inner_w >= 1120.0 { 94.0 } else { 82.0 };
        let zoom_badge_rect = Rect::new(right_edge - zoom_w, inner_y + 9.0, zoom_w, 28.0);
        let quantize_badge_rect = Rect::new(
            zoom_badge_rect.origin.x - quant_w - 6.0,
            inner_y + 9.0,
            quant_w,
            28.0,
        );
        let lookahead_toggle_rect = Rect::new(
            quantize_badge_rect.origin.x - lookahead_w - 6.0,
            inner_y + 9.0,
            lookahead_w,
            28.0,
        );

        let mut filter_group_rects = Vec::new();
        let mut cursor_x = filter_all_rect.origin.x + filter_all_rect.size.x + 5.0;
        let chip_w = if inner_w >= 1120.0 { 54.0 } else { 44.0 };
        for group in state.groups.iter().take(4) {
            if cursor_x + chip_w + 8.0 <= lookahead_toggle_rect.origin.x {
                filter_group_rects.push((
                    group.group_id,
                    Rect::new(cursor_x, inner_y + 9.0, chip_w, 28.0),
                ));
                cursor_x += chip_w + 5.0;
            }
        }

        let body_y = toolbar_rect.origin.y + toolbar_rect.size.y + gap;
        let body_h = (footer_rect.origin.y - body_y - gap).max(160.0);
        let rail_w = if inner_w >= 1120.0 { 156.0 } else { 134.0 };

        let (swimlanes_outer_rect, dynamics_outer_rect) = match state.mode {
            ArticulationLaneMode::ArticulationOnly => {
                (Some(Rect::new(inner_x, body_y, inner_w, body_h)), None)
            }
            ArticulationLaneMode::DynamicsOnly => {
                (None, Some(Rect::new(inner_x, body_y, inner_w, body_h)))
            }
            ArticulationLaneMode::LinkedOverlay => {
                let top_h = ((body_h - gap) * 0.54).floor().max(110.0);
                let bot_h = (body_h - gap - top_h).max(100.0);
                (
                    Some(Rect::new(inner_x, body_y, inner_w, top_h)),
                    Some(Rect::new(inner_x, body_y + top_h + gap, inner_w, bot_h)),
                )
            }
        };

        let mut swimlanes_header_rect = None;
        let mut swimlanes_plot_rect = None;
        let mut group_row_rects = Vec::new();
        if let Some(outer) = swimlanes_outer_rect {
            let ruler_h = 24.0;
            let header = Rect::new(outer.origin.x, outer.origin.y, rail_w, outer.size.y);
            let plot = Rect::new(
                outer.origin.x + rail_w,
                outer.origin.y + ruler_h,
                (outer.size.x - rail_w).max(200.0),
                (outer.size.y - ruler_h).max(60.0),
            );
            swimlanes_header_rect = Some(header);
            swimlanes_plot_rect = Some(plot);

            let visible_groups = state.visible_groups();
            let count = visible_groups.len().max(1);
            let mut row_y = plot.origin.y;
            let available_h = plot.size.y;
            let mut total_weight = 0.0_f32;
            for g in &visible_groups {
                total_weight += if g.collapsed { 0.42 } else { 1.0 };
            }
            let safe_weight = total_weight.max(1.0);
            for (idx, group) in visible_groups.iter().enumerate() {
                let w = if group.collapsed { 0.42 } else { 1.0 };
                let row_h = if idx + 1 == count {
                    (plot.origin.y + available_h - row_y).max(24.0)
                } else {
                    ((available_h * (w / safe_weight)).floor()).max(24.0)
                };
                let hdr_row = Rect::new(header.origin.x, row_y, header.size.x, row_h);
                let plot_row = Rect::new(plot.origin.x, row_y, plot.size.x, row_h);
                group_row_rects.push((group.group_id, hdr_row, plot_row));
                row_y += row_h;
            }
        }

        let mut dynamics_header_rect = None;
        let mut dynamics_plot_rect = None;
        let mut cc1_toggle_rect = None;
        let mut cc11_toggle_rect = None;
        if let Some(outer) = dynamics_outer_rect {
            let header = Rect::new(outer.origin.x, outer.origin.y, rail_w, outer.size.y);
            let plot = Rect::new(
                outer.origin.x + rail_w,
                outer.origin.y + 8.0,
                (outer.size.x - rail_w - 38.0).max(180.0),
                (outer.size.y - 16.0).max(60.0),
            );
            dynamics_header_rect = Some(header);
            dynamics_plot_rect = Some(plot);
            cc1_toggle_rect = Some(Rect::new(
                header.origin.x + 10.0,
                header.origin.y + 34.0,
                (header.size.x - 20.0).max(80.0),
                24.0,
            ));
            cc11_toggle_rect = Some(Rect::new(
                header.origin.x + 10.0,
                header.origin.y + 64.0,
                (header.size.x - 20.0).max(80.0),
                24.0,
            ));
        }

        Self {
            root_rect: rect,
            toolbar_rect,
            mode_pill_rects,
            filter_all_rect,
            filter_group_rects,
            lookahead_toggle_rect,
            quantize_badge_rect,
            zoom_badge_rect,
            map_badge_rect,
            swimlanes_outer_rect,
            swimlanes_header_rect,
            swimlanes_plot_rect,
            group_row_rects,
            dynamics_outer_rect,
            dynamics_header_rect,
            dynamics_plot_rect,
            cc1_toggle_rect,
            cc11_toggle_rect,
            footer_rect,
        }
    }

    #[must_use]
    pub fn tick_to_x(plot: Rect, tick: u64, visible_start_tick: u64, visible_end_tick: u64) -> f32 {
        let span = visible_end_tick.saturating_sub(visible_start_tick).max(1);
        let rel = (tick.saturating_sub(visible_start_tick) as f64) / (span as f64);
        plot.origin.x + (rel.clamp(0.0, 1.0) as f32) * plot.size.x
    }

    #[must_use]
    pub fn x_to_tick(plot: Rect, x: f32, visible_start_tick: u64, visible_end_tick: u64) -> u64 {
        let w = plot.size.x.max(1.0);
        let frac = ((x - plot.origin.x) / w).clamp(0.0, 1.0) as f64;
        let span = visible_end_tick.saturating_sub(visible_start_tick);
        visible_start_tick.saturating_add((frac * (span as f64)).round() as u64)
    }

    #[must_use]
    pub fn cc_value_to_y(plot: Rect, value: u8) -> f32 {
        let norm = f32::from(value.min(127)) / 127.0;
        plot.origin.y + plot.size.y * (1.0 - norm)
    }

    #[must_use]
    pub fn y_to_cc_value(plot: Rect, y: f32) -> u8 {
        let h = plot.size.y.max(1.0);
        let norm = (1.0 - ((y - plot.origin.y) / h)).clamp(0.0, 1.0);
        (norm * 127.0).round().clamp(0.0, 127.0) as u8
    }
}
